//! Loopback TCP bridge discovery, bearer authentication, and newline-delimited JSON framing.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Wire protocol version for the live desktop bridge.
pub const PROTOCOL_VERSION: u32 = 1;

/// Maximum accepted wire message size in bytes (128 MiB, large enough for rendered audio/media payloads).
pub const MAX_WIRE_BYTES: usize = 128 * 1024 * 1024;

/// Default connect timeout for talking to the local desktop bridge.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Default read timeout for a single live tool request.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(900);

/// Interval at which a live MCP client refreshes its presence with the desktop bridge.
pub const PRESENCE_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(4);

/// How long the desktop bridge keeps a live MCP client marked connected without a heartbeat.
pub const PRESENCE_TTL: Duration = Duration::from_secs(12);

/// Short socket timeout used for lightweight presence notifications (`Heartbeat` / `Disconnect`).
pub const PRESENCE_TIMEOUT: Duration = Duration::from_secs(1);

/// Standard error categories returned by a loopback bridge server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgeErrorCode {
    /// Bearer token did not match the running instance.
    Unauthorized,
    /// Malformed wire envelope or invalid request payload.
    InvalidRequest,
    /// Requested window, document, or resource was not found.
    NotFound,
    /// Server is saturated or the user is mid-gesture.
    Busy,
    /// Request failed during execution or shutdown.
    Failed,
}

/// Connection record published by a running desktop instance to its discovery file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeEndpoint {
    /// Wire protocol version (must match [`PROTOCOL_VERSION`]).
    pub version: u32,
    /// Process ID of the running desktop application.
    pub pid: u32,
    /// Ephemeral loopback TCP port on `127.0.0.1`.
    pub port: u16,
    /// Random per-instance authentication token.
    pub token: String,
    /// Application version string.
    pub app_version: String,
}

impl BridgeEndpoint {
    /// Resolves a discovery file path, honoring `env_var` when set and non-empty.
    pub fn default_path_for(env_var: &str, config_dir: &Path, file_name: &str) -> PathBuf {
        if let Some(overridden) = std::env::var_os(env_var)
            && !overridden.is_empty()
        {
            return PathBuf::from(overridden);
        }
        config_dir.join(file_name)
    }

    /// Loopback socket address for this endpoint.
    pub fn addr(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }

    /// Atomically writes the endpoint discovery file with restrictive permissions (`0600`) on Unix.
    pub fn write_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
        let write_result = (|| -> std::io::Result<()> {
            let mut file = std::fs::File::create(&tmp)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            }
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            replace_file(&tmp, path)
        })();
        if write_result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        write_result
    }

    /// Reads and validates an endpoint discovery file using a generic app label.
    pub fn read_from(path: &Path) -> Result<Self, String> {
        Self::read_from_for("Desktop app", path)
    }

    /// Reads and validates an endpoint discovery file, naming `app_name` in diagnostic messages.
    pub fn read_from_for(app_name: &str, path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                format!(
                    "{app_name} is not running (no active live bridge). Launch {app_name} with a project open and retry."
                )
            } else {
                format!(
                    "Could not read {app_name} live bridge discovery file {}: {error}",
                    path.display()
                )
            }
        })?;
        let endpoint: Self = serde_json::from_str(&text)
            .map_err(|error| format!("Invalid {app_name} live bridge discovery file: {error}"))?;
        if endpoint.version != PROTOCOL_VERSION {
            return Err(format!(
                "{app_name} live bridge protocol mismatch: desktop uses v{}, client expects v{}",
                endpoint.version, PROTOCOL_VERSION
            ));
        }
        if endpoint.port == 0 || endpoint.token.is_empty() {
            return Err(format!(
                "Invalid {app_name} live bridge endpoint (missing port or token)"
            ));
        }
        Ok(endpoint)
    }

    /// Removes the discovery file only if it still points to this exact process and token.
    pub fn remove_if_owned(&self, path: &Path) {
        if let Ok(current) = Self::read_from(path)
            && current.pid == self.pid
            && constant_time_eq(current.token.as_bytes(), self.token.as_bytes())
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Authenticated wire envelope sent by a live MCP client over loopback TCP.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireEnvelope<Req> {
    /// Bearer token copied from [`BridgeEndpoint::token`].
    pub token: String,
    /// Domain-specific request payload.
    pub request: Req,
}

/// Generates a 256-bit random hex bearer token using the operating system's CSPRNG.
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    if getrandom::fill(&mut bytes).is_err() {
        // Fallback mixing high-resolution timestamps and process id if OS CSPRNG ever fails.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id() as u128;
        let mixed = nanos ^ (pid.rotate_left(41));
        for (i, slot) in bytes.iter_mut().enumerate() {
            *slot = ((mixed >> ((i % 16) * 8)) as u8) ^ (i as u8).wrapping_mul(37);
        }
    }
    let mut out = String::with_capacity(64);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Writes a single newline-terminated JSON message, enforcing [`MAX_WIRE_BYTES`].
pub fn write_json_line<W: Write, T: Serialize>(writer: &mut W, value: &T) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(value)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    if bytes.len() + 1 > MAX_WIRE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "wire message exceeds maximum size",
        ));
    }
    bytes.push(b'\n');
    writer.write_all(&bytes)?;
    writer.flush()
}

/// Reads a single newline-terminated JSON message with a strict [`MAX_WIRE_BYTES`] cap.
pub fn read_json_line<R: std::io::Read, T: for<'de> Deserialize<'de>>(
    reader: &mut R,
) -> std::io::Result<T> {
    let mut limited = BufReader::new(std::io::Read::take(reader, MAX_WIRE_BYTES as u64 + 1));
    let mut line = Vec::new();
    let n = limited.read_until(b'\n', &mut line)?;
    if n == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "connection closed before a complete line arrived",
        ));
    }
    if line.len() > MAX_WIRE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "wire message exceeded maximum size",
        ));
    }
    serde_json::from_slice(&line)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
}

/// Constant-time byte slice comparison for bearer token verification.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Atomically writes `bytes` to `path`, creating parent directories as needed.
pub fn write_atomic_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, bytes)
        .map_err(|error| format!("Could not write {}: {error}", tmp.display()))?;
    replace_file(&tmp, path).map_err(|error| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not replace {}: {error}", path.display())
    })
}

fn replace_file(tmp: &Path, dst: &Path) -> std::io::Result<()> {
    match std::fs::rename(tmp, dst) {
        Ok(()) => Ok(()),
        Err(error) if dst.exists() => {
            // On Windows, rename fails when the destination already exists.
            let _ = std::fs::remove_file(dst);
            std::fs::rename(tmp, dst).map_err(|_| error)
        }
        Err(error) => Err(error),
    }
}

/// One authenticated request received by [`LoopbackServer`], paired with a one-shot reply channel.
pub struct IncomingCall<Req, Resp> {
    /// Decoded request payload from the client.
    pub request: Req,
    /// One-shot reply sender written back to the client socket.
    pub reply: SyncSender<Resp>,
}

/// Configuration for [`LoopbackServer::start`].
#[derive(Clone, Debug)]
pub struct LoopbackServerConfig {
    /// Application version stored in [`BridgeEndpoint::app_version`].
    pub app_version: String,
    /// Maximum concurrent client socket handlers accepted at once.
    pub max_concurrent_clients: usize,
    /// Read timeout for receiving one client request envelope.
    pub client_read_timeout: Duration,
    /// Timeout waiting for the application thread to send a reply before failing the client.
    pub reply_timeout: Duration,
    /// OS thread name for the accept loop.
    pub thread_name: String,
}

impl Default for LoopbackServerConfig {
    fn default() -> Self {
        Self {
            app_version: "0.0.0".into(),
            max_concurrent_clients: 8,
            client_read_timeout: Duration::from_secs(10),
            reply_timeout: REQUEST_TIMEOUT,
            thread_name: "atelier-live-bridge".into(),
        }
    }
}

/// Loopback TCP server that publishes a [`BridgeEndpoint`] discovery file, authenticates incoming
/// clients with constant-time bearer comparison, and forwards valid requests over an `mpsc` channel.
pub struct LoopbackServer<Req, Resp> {
    incoming: Receiver<IncomingCall<Req, Resp>>,
    shutdown: Arc<AtomicBool>,
    endpoint: BridgeEndpoint,
    endpoint_path: PathBuf,
    listener_addr: SocketAddr,
    listener_thread: Option<std::thread::JoinHandle<()>>,
}

impl<Req, Resp> LoopbackServer<Req, Resp>
where
    Req: for<'de> Deserialize<'de> + Send + 'static,
    Resp: Serialize + Send + 'static,
{
    /// Binds `127.0.0.1:0`, writes the discovery file at `endpoint_path`, and starts accepting
    /// authenticated loopback requests.
    ///
    /// `make_error` builds a domain `Resp` when the bridge rejects a connection before handing it
    /// to the application (bad token, invalid JSON, saturated client limit, or reply timeout).
    pub fn start<F>(
        endpoint_path: PathBuf,
        config: LoopbackServerConfig,
        make_error: F,
    ) -> Result<Self, String>
    where
        F: Fn(BridgeErrorCode, String) -> Resp + Send + Sync + 'static,
    {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .map_err(|error| format!("bind 127.0.0.1:0 failed: {error}"))?;
        let listener_addr = listener
            .local_addr()
            .map_err(|error| format!("local_addr failed: {error}"))?;
        let token = generate_token();
        let endpoint = BridgeEndpoint {
            version: PROTOCOL_VERSION,
            pid: std::process::id(),
            port: listener_addr.port(),
            token: token.clone(),
            app_version: config.app_version.clone(),
        };
        endpoint
            .write_to(&endpoint_path)
            .map_err(|error| format!("write {}: {error}", endpoint_path.display()))?;

        let shutdown = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<IncomingCall<Req, Resp>>();
        let thread_shutdown = shutdown.clone();
        let make_error = Arc::new(make_error);
        let listener_thread = std::thread::Builder::new()
            .name(config.thread_name.clone())
            .spawn(move || {
                accept_loop(listener, token, tx, thread_shutdown, config, make_error);
            })
            .map_err(|error| format!("spawn bridge thread failed: {error}"))?;

        Ok(Self {
            incoming: rx,
            shutdown,
            endpoint,
            endpoint_path,
            listener_addr,
            listener_thread: Some(listener_thread),
        })
    }

    /// Published discovery record (port, PID, bearer token).
    pub fn endpoint(&self) -> &BridgeEndpoint {
        &self.endpoint
    }

    /// Path where [`BridgeEndpoint`] was written.
    pub fn endpoint_path(&self) -> &Path {
        &self.endpoint_path
    }

    /// Non-blocking drain of the next authenticated request, suitable for UI foreground poll loops.
    pub fn try_recv(&self) -> Result<IncomingCall<Req, Resp>, mpsc::TryRecvError> {
        self.incoming.try_recv()
    }

    /// Whether [`Self::stop`] has been called.
    pub fn is_stopped(&self) -> bool {
        self.shutdown.load(Ordering::Acquire)
    }

    /// Shuts down the accept thread cleanly and removes the discovery file if still owned.
    pub fn stop(&mut self) {
        if !self.shutdown.swap(true, Ordering::AcqRel) {
            let _ = TcpStream::connect_timeout(&self.listener_addr, Duration::from_millis(200));
        }
        if let Some(handle) = self.listener_thread.take() {
            let _ = handle.join();
        }
        self.endpoint.remove_if_owned(&self.endpoint_path);
    }
}

impl<Req, Resp> Drop for LoopbackServer<Req, Resp> {
    fn drop(&mut self) {
        if !self.shutdown.swap(true, Ordering::AcqRel) {
            let _ = TcpStream::connect_timeout(&self.listener_addr, Duration::from_millis(200));
        }
        if let Some(handle) = self.listener_thread.take() {
            let _ = handle.join();
        }
        self.endpoint.remove_if_owned(&self.endpoint_path);
    }
}

fn accept_loop<Req, Resp, F>(
    listener: TcpListener,
    token: String,
    tx: mpsc::Sender<IncomingCall<Req, Resp>>,
    shutdown: Arc<AtomicBool>,
    config: LoopbackServerConfig,
    make_error: Arc<F>,
) where
    Req: for<'de> Deserialize<'de> + Send + 'static,
    Resp: Serialize + Send + 'static,
    F: Fn(BridgeErrorCode, String) -> Resp + Send + Sync + 'static,
{
    let active_clients = Arc::new(AtomicUsize::new(0));
    while !shutdown.load(Ordering::Acquire) {
        let Ok((stream, _peer)) = listener.accept() else {
            if shutdown.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        if shutdown.load(Ordering::Acquire) {
            break;
        }
        if active_clients.load(Ordering::Acquire) >= config.max_concurrent_clients {
            let mut stream = stream;
            let resp = make_error(
                BridgeErrorCode::Busy,
                "Too many concurrent live bridge requests".into(),
            );
            let _ = write_json_line(&mut stream, &resp);
            continue;
        }
        active_clients.fetch_add(1, Ordering::AcqRel);
        let token = token.clone();
        let tx = tx.clone();
        let active_clients = active_clients.clone();
        let make_error = make_error.clone();
        let read_timeout = config.client_read_timeout;
        let reply_timeout = config.reply_timeout;
        let _ = std::thread::Builder::new()
            .name("atelier-bridge-client".into())
            .spawn(move || {
                handle_client_socket(
                    stream,
                    &token,
                    &tx,
                    read_timeout,
                    reply_timeout,
                    &*make_error,
                );
                active_clients.fetch_sub(1, Ordering::AcqRel);
            });
    }
}

fn handle_client_socket<Req, Resp, F>(
    mut stream: TcpStream,
    expected_token: &str,
    tx: &mpsc::Sender<IncomingCall<Req, Resp>>,
    read_timeout: Duration,
    reply_timeout: Duration,
    make_error: &F,
) where
    Req: for<'de> Deserialize<'de>,
    Resp: Serialize,
    F: Fn(BridgeErrorCode, String) -> Resp,
{
    let _ = stream.set_read_timeout(Some(read_timeout));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let envelope: WireEnvelope<Req> = match read_json_line(&mut stream) {
        Ok(env) => env,
        Err(error) => {
            let resp = make_error(
                BridgeErrorCode::InvalidRequest,
                format!("Invalid wire request: {error}"),
            );
            let _ = write_json_line(&mut stream, &resp);
            return;
        }
    };

    if !constant_time_eq(envelope.token.as_bytes(), expected_token.as_bytes()) {
        let resp = make_error(
            BridgeErrorCode::Unauthorized,
            "Invalid live bridge authentication token".into(),
        );
        let _ = write_json_line(&mut stream, &resp);
        return;
    }

    let (reply_tx, reply_rx) = mpsc::sync_channel::<Resp>(1);
    if tx
        .send(IncomingCall {
            request: envelope.request,
            reply: reply_tx,
        })
        .is_err()
    {
        let resp = make_error(
            BridgeErrorCode::Failed,
            "Live bridge is shutting down".into(),
        );
        let _ = write_json_line(&mut stream, &resp);
        return;
    }

    let response = match reply_rx.recv_timeout(reply_timeout) {
        Ok(resp) => resp,
        Err(_) => make_error(
            BridgeErrorCode::Failed,
            "Live bridge request timed out".into(),
        ),
    };
    let _ = write_json_line(&mut stream, &response);
}

/// Sends a single authenticated request to `endpoint` and decodes the response line.
pub fn send_request<Req, Resp>(
    endpoint: &BridgeEndpoint,
    request: Req,
    connect_timeout: Duration,
    read_timeout: Duration,
) -> Result<Resp, String>
where
    Req: Serialize,
    Resp: for<'de> Deserialize<'de>,
{
    let mut stream =
        TcpStream::connect_timeout(&endpoint.addr(), connect_timeout).map_err(|error| {
            format!(
                "Could not connect to live bridge ({}): {error}",
                endpoint.addr()
            )
        })?;
    let _ = stream.set_read_timeout(Some(read_timeout));
    let _ = stream.set_write_timeout(Some(connect_timeout));
    let envelope = WireEnvelope {
        token: endpoint.token.clone(),
        request,
    };
    write_json_line(&mut stream, &envelope)
        .map_err(|error| format!("Could not send live bridge request: {error}"))?;
    read_json_line(&mut stream)
        .map_err(|error| format!("Could not read live bridge response: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    enum DummyReq {
        Ping(String),
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    enum DummyResp {
        Pong(String),
        Err { code: BridgeErrorCode, msg: String },
    }

    #[test]
    fn endpoint_roundtrip_and_owned_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("live-bridge.json");
        let ep1 = BridgeEndpoint {
            version: PROTOCOL_VERSION,
            pid: 1234,
            port: 41234,
            token: "secret-a".into(),
            app_version: "0.4.0".into(),
        };
        ep1.write_to(&path).unwrap();
        assert_eq!(BridgeEndpoint::read_from(&path).unwrap(), ep1);

        // Overwrite with a newer instance; the older instance must not delete it.
        let ep2 = BridgeEndpoint {
            version: PROTOCOL_VERSION,
            pid: 5678,
            port: 41235,
            token: "secret-b".into(),
            app_version: "0.4.0".into(),
        };
        ep2.write_to(&path).unwrap();
        ep1.remove_if_owned(&path);
        assert!(path.exists());
        assert_eq!(BridgeEndpoint::read_from(&path).unwrap(), ep2);

        ep2.remove_if_owned(&path);
        assert!(!path.exists());
    }

    #[test]
    fn constant_time_eq_and_generate_token() {
        assert!(constant_time_eq(b"abcdef", b"abcdef"));
        assert!(!constant_time_eq(b"abcdef", b"abcdeg"));
        assert!(!constant_time_eq(b"abcdef", b"abcde"));

        let t1 = generate_token();
        let t2 = generate_token();
        assert_eq!(t1.len(), 64);
        assert_ne!(t1, t2);
        assert!(t1.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn loopback_server_roundtrip_and_auth_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("live-bridge.json");
        let mut server = LoopbackServer::<DummyReq, DummyResp>::start(
            path.clone(),
            LoopbackServerConfig {
                app_version: "0.4.0".into(),
                ..Default::default()
            },
            |code, msg| DummyResp::Err { code, msg },
        )
        .unwrap();

        let endpoint = BridgeEndpoint::read_from(&path).unwrap();

        // Wrong token is rejected immediately without reaching the application channel.
        let mut bad = endpoint.clone();
        bad.token = "wrong-token".into();
        let rejected: DummyResp = send_request(
            &bad,
            DummyReq::Ping("nope".into()),
            CONNECT_TIMEOUT,
            Duration::from_secs(2),
        )
        .unwrap();
        assert!(matches!(
            rejected,
            DummyResp::Err {
                code: BridgeErrorCode::Unauthorized,
                ..
            }
        ));

        // Valid request arrives on `try_recv` and replies cleanly.
        let client_ep = endpoint.clone();
        let handle = std::thread::spawn(move || {
            send_request::<DummyReq, DummyResp>(
                &client_ep,
                DummyReq::Ping("hello".into()),
                CONNECT_TIMEOUT,
                Duration::from_secs(2),
            )
        });

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let call = loop {
            if let Ok(call) = server.try_recv() {
                break call;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "timed out waiting for call"
            );
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(call.request, DummyReq::Ping("hello".into()));
        call.reply.send(DummyResp::Pong("hello".into())).unwrap();

        let reply = handle.join().unwrap().unwrap();
        assert_eq!(reply, DummyResp::Pong("hello".into()));

        server.stop();
        assert!(!path.exists());
    }
}
