//! Cross-platform OS desktop notifications for background tasks (exports, renders, syncs).
//!
//! Notifications run on a short-lived worker thread so OS IPC never stalls the UI thread, and
//! delivery is suppressed under `cfg(test)` so automated tests never pop real OS banners.

/// A desktop notification ready to be delivered to the operating system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopNotification {
    /// Short heading describing what finished.
    pub title: String,
    /// Detail line (file path, summary, or error message).
    pub body: String,
    /// Platform application identifier (Windows AUMID).
    pub app_id: Option<String>,
    /// Human-readable application name.
    pub app_name: Option<String>,
}

impl DesktopNotification {
    /// Creates a notification with `title` and `body`.
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            app_id: None,
            app_name: None,
        }
    }

    /// Sets the application identifier (used as Windows AppUserModelID).
    pub fn app_id(mut self, id: impl Into<String>) -> Self {
        self.app_id = Some(id.into());
        self
    }

    /// Sets the human-readable application name.
    pub fn app_name(mut self, name: impl Into<String>) -> Self {
        self.app_name = Some(name.into());
        self
    }
}

/// Dispatches an OS desktop notification asynchronously on a worker thread.
///
/// Suppressed under `cfg(test)` and ignored when both `title` and `body` are blank.
pub fn send_notification(notification: DesktopNotification) {
    if cfg!(test) {
        return;
    }
    let title = notification.title.trim().to_owned();
    let body = notification.body.trim().to_owned();
    if title.is_empty() && body.is_empty() {
        return;
    }
    let app_id = notification
        .app_id
        .unwrap_or_else(|| "Atelier.App".to_string());
    let app_name = notification
        .app_name
        .unwrap_or_else(|| "Atelier".to_string());

    let _ = std::thread::Builder::new()
        .name("atelier-notify".into())
        .spawn(move || {
            let _ = send_blocking(&title, &body, &app_id, &app_name);
        });
}

/// Escapes text for inclusion in a Windows Toast XML `<text>` element and strips disallowed XML
/// control characters.
pub fn xml_escape(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '\t' | '\n' | '\r' => escaped.push(' '),
            c if c.is_control() => {}
            c => escaped.push(c),
        }
    }
    escaped
}

/// Builds the WinRT Toast XML payload for `title` and `body`.
pub fn build_toast_xml(title: &str, body: &str) -> String {
    let title = xml_escape(title);
    let body = xml_escape(body);
    if body.is_empty() {
        format!(
            r#"<toast><visual><binding template="ToastGeneric"><text>{title}</text></binding></visual></toast>"#
        )
    } else {
        format!(
            r#"<toast><visual><binding template="ToastGeneric"><text>{title}</text><text>{body}</text></binding></visual></toast>"#
        )
    }
}

#[cfg(target_os = "windows")]
fn send_blocking(title: &str, body: &str, app_id: &str, app_name: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let xml = build_toast_xml(title, body).replace('\'', "''");
    let aumid = app_id.replace('\'', "''");
    let display = app_name.replace('\'', "''");

    let script = format!(
        "$reg = 'HKCU:\\Software\\Classes\\AppUserModelId\\{aumid}'; \
         if (!(Test-Path $reg)) {{ New-Item -Path $reg -Force | Out-Null }}; \
         Set-ItemProperty -Path $reg -Name DisplayName -Value '{display}' -ErrorAction SilentlyContinue; \
         [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
         [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null; \
         $doc = New-Object Windows.Data.Xml.Dom.XmlDocument; \
         $doc.LoadXml('{xml}'); \
         $toast = New-Object Windows.UI.Notifications.ToastNotification $doc; \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{aumid}').Show($toast)"
    );

    let status = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("powershell exited with {status}"))
    }
}

#[cfg(target_os = "macos")]
fn send_blocking(title: &str, body: &str, _app_id: &str, _app_name: &str) -> Result<(), String> {
    use std::process::Command;

    let status = Command::new("osascript")
        .args([
            "-e",
            "on run argv\ndisplay notification (item 2 of argv) with title (item 1 of argv)\nend run",
            "--",
            title,
            body,
        ])
        .status()
        .map_err(|e| e.to_string())?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("osascript exited with {status}"))
    }
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn send_blocking(title: &str, body: &str, _app_id: &str, app_name: &str) -> Result<(), String> {
    use std::process::Command;

    let mut cmd = Command::new("notify-send");
    cmd.args(["-a", app_name, "--", title]);
    if !body.is_empty() {
        cmd.arg(body);
    }
    let status = cmd.status().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("notify-send exited with {status}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_handles_special_and_control_chars() {
        assert_eq!(
            xml_escape("A & B <C> \"D\" 'E'\n\x07"),
            "A &amp; B &lt;C&gt; &quot;D&quot; &apos;E&apos; "
        );
    }

    #[test]
    fn build_toast_xml_omits_empty_body() {
        let single = build_toast_xml("Export complete", "");
        assert!(single.contains("<text>Export complete</text></binding>"));

        let both = build_toast_xml("Export complete", "clip.mp4");
        assert!(both.contains("<text>Export complete</text><text>clip.mp4</text>"));
    }

    #[test]
    fn send_is_suppressed_under_test() {
        send_notification(DesktopNotification::new("Test", "Body"));
    }
}
