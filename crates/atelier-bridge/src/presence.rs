//! External MCP client presence tracking for live status-bar indicators.
//!
//! Tracks connected MCP processes by heartbeat TTL, filters internal/background target prefixes
//! (such as headless workshop candidates), normalizes raw `clientInfo` names into compact UI
//! labels, and produces [`PresenceSnapshot`] values that map directly onto `atelier::LiveIndicator`.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::wire::PRESENCE_TTL;

/// Default brief window after any external MCP tool call during which the status bar shows an
/// active pulse.
pub const DEFAULT_ACTIVE_WINDOW: Duration = Duration::from_secs(2);

/// Presence record for one connected external MCP client process.
#[derive(Clone, Debug)]
pub struct PresenceClient {
    /// Raw `clientInfo.name` reported by the MCP client, if any.
    pub client_name: Option<String>,
    /// Client process ID, if reported.
    pub pid: Option<u32>,
    /// Optional pinned target/window identifier reported by the client.
    pub pinned_target: Option<String>,
    /// Last heartbeat timestamp.
    pub last_seen: Instant,
}

/// Deduplicated snapshot of connected external MCP clients for UI indicators.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresenceSnapshot {
    /// Deduplicated display names of connected external MCP clients.
    pub client_names: Vec<String>,
    /// Total number of connected external MCP client processes.
    pub client_count: usize,
    /// Whether an external MCP request is currently running or recently active.
    pub active: bool,
}

/// Normalizes a raw MCP `clientInfo.name` into a compact, human-readable label.
pub fn friendly_client_name(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "claude-ai" | "claude-desktop" | "claude desktop" => "Claude Desktop".to_string(),
        "claude-code" | "claude code" => "Claude Code".to_string(),
        "codex" | "codex-desktop" | "codex-cli" | "openai-codex" => "Codex".to_string(),
        "t3-code" | "t3" | "t3 code" => "T3 Code".to_string(),
        "antigravity" | "agy" | "antigravity-acp" => "Antigravity".to_string(),
        "opencode" | "open-code" => "OpenCode".to_string(),
        _ => trimmed.to_string(),
    }
}

/// Tracks connected external MCP clients and short-lived tool activity bursts.
#[derive(Clone, Debug)]
pub struct PresenceTracker {
    clients: BTreeMap<String, PresenceClient>,
    ttl: Duration,
    active_window: Duration,
    ignored_target_prefixes: Vec<String>,
    last_tool_activity: Option<Instant>,
    last_snapshot: Option<PresenceSnapshot>,
}

impl Default for PresenceTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl PresenceTracker {
    /// Creates a tracker using [`PRESENCE_TTL`] and [`DEFAULT_ACTIVE_WINDOW`].
    pub fn new() -> Self {
        Self {
            clients: BTreeMap::new(),
            ttl: PRESENCE_TTL,
            active_window: DEFAULT_ACTIVE_WINDOW,
            ignored_target_prefixes: Vec::new(),
            last_tool_activity: None,
            last_snapshot: None,
        }
    }

    /// Sets custom presence expiry TTL and active-burst hold window.
    pub fn with_timings(mut self, ttl: Duration, active_window: Duration) -> Self {
        self.ttl = ttl;
        self.active_window = active_window;
        self
    }

    /// Excludes clients or tool activity targeting windows whose ID starts with `prefix`
    /// (for example `"workshop-"` for hidden autonomous subagent candidates).
    pub fn with_ignored_target_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.ignored_target_prefixes.push(prefix.into());
        self
    }

    /// Returns whether `target` matches any configured ignored target prefix.
    pub fn is_ignored_target(&self, target: Option<&str>) -> bool {
        let Some(trimmed) = target.map(str::trim) else {
            return false;
        };
        self.ignored_target_prefixes
            .iter()
            .any(|prefix| trimmed.starts_with(prefix.as_str()))
    }

    /// Records or refreshes a client heartbeat.
    pub fn heartbeat(
        &mut self,
        client_id: impl Into<String>,
        client_name: Option<String>,
        pid: Option<u32>,
        pinned_target: Option<String>,
        now: Instant,
    ) {
        self.clients.insert(
            client_id.into(),
            PresenceClient {
                client_name,
                pid,
                pinned_target,
                last_seen: now,
            },
        );
    }

    /// Removes a client that disconnected cleanly.
    pub fn disconnect(&mut self, client_id: &str) -> bool {
        self.clients.remove(client_id).is_some()
    }

    /// Records tool activity on `target`, ignored when `target` matches an ignored prefix.
    pub fn record_tool_activity(&mut self, target: Option<&str>, now: Instant) {
        if self.is_ignored_target(target) {
            return;
        }
        self.last_tool_activity = Some(now);
    }

    /// Drops clients whose last heartbeat is older than the configured TTL.
    pub fn prune(&mut self, now: Instant) {
        let ttl = self.ttl;
        self.clients
            .retain(|_, client| now.duration_since(client.last_seen) < ttl);
    }

    /// Clears all tracked clients and activity timestamps.
    pub fn clear(&mut self) {
        self.clients.clear();
        self.last_tool_activity = None;
        self.last_snapshot = None;
    }

    /// Computes the current indicator snapshot without mutating state.
    ///
    /// Pass `has_active_work = true` while in-flight requests or grouped edit bursts are open.
    pub fn snapshot(&self, now: Instant, has_active_work: bool) -> Option<PresenceSnapshot> {
        let mut client_count = 0usize;
        let mut client_names = Vec::new();
        for client in self.clients.values() {
            if self.is_ignored_target(client.pinned_target.as_deref()) {
                continue;
            }
            if now.duration_since(client.last_seen) >= self.ttl {
                continue;
            }
            client_count += 1;
            if let Some(raw_name) = client.client_name.as_deref() {
                let friendly = friendly_client_name(raw_name);
                if !friendly.is_empty() && !client_names.contains(&friendly) {
                    client_names.push(friendly);
                }
            }
        }
        let active = has_active_work
            || self
                .last_tool_activity
                .is_some_and(|last| now.duration_since(last) < self.active_window);
        if client_count == 0 && !active {
            return None;
        }
        Some(PresenceSnapshot {
            client_names,
            client_count,
            active,
        })
    }

    /// Prunes expired clients and returns `Some(next_snapshot)` only when the snapshot changed
    /// since the previous call — convenient for avoiding redundant UI notifications in poll loops.
    pub fn poll_change(
        &mut self,
        now: Instant,
        has_active_work: bool,
    ) -> Option<Option<PresenceSnapshot>> {
        self.prune(now);
        let next = self.snapshot(now, has_active_work);
        if self.last_snapshot != next {
            self.last_snapshot = next.clone();
            Some(next)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friendly_names_normalize_known_agents_and_preserve_custom() {
        assert_eq!(friendly_client_name("claude-desktop"), "Claude Desktop");
        assert_eq!(friendly_client_name("claude-code"), "Claude Code");
        assert_eq!(friendly_client_name("openai-codex"), "Codex");
        assert_eq!(friendly_client_name("t3-code"), "T3 Code");
        assert_eq!(friendly_client_name("agy"), "Antigravity");
        assert_eq!(friendly_client_name("open-code"), "OpenCode");
        assert_eq!(friendly_client_name("  My Custom IDE  "), "My Custom IDE");
    }

    #[test]
    fn tracker_handles_ttl_dedup_ignored_targets_and_activity_window() {
        let mut tracker = PresenceTracker::new().with_ignored_target_prefix("workshop-");
        let t0 = Instant::now();

        assert_eq!(tracker.snapshot(t0, false), None);

        // Internal workshop client is ignored.
        tracker.heartbeat(
            "ws-1",
            Some("codex".into()),
            Some(10),
            Some("workshop-c1".into()),
            t0,
        );
        assert_eq!(tracker.snapshot(t0, false), None);

        // Two external Claude Desktop processes deduplicate display name but count as 2.
        tracker.heartbeat("c1", Some("claude-ai".into()), Some(11), None, t0);
        tracker.heartbeat("c2", Some("claude-desktop".into()), Some(12), None, t0);
        let snap = tracker.poll_change(t0, false).unwrap().unwrap();
        assert_eq!(snap.client_count, 2);
        assert_eq!(snap.client_names, vec!["Claude Desktop"]);
        assert!(!snap.active);
        // No change on immediate re-poll.
        assert!(tracker.poll_change(t0, false).is_none());

        // Tool activity flips `active` for DEFAULT_ACTIVE_WINDOW.
        tracker.record_tool_activity(Some("workshop-c1"), t0);
        assert!(tracker.poll_change(t0, false).is_none());
        tracker.record_tool_activity(Some("tab-1"), t0);
        let active_snap = tracker.poll_change(t0, false).unwrap().unwrap();
        assert!(active_snap.active);

        let t_after_burst = t0 + DEFAULT_ACTIVE_WINDOW + Duration::from_millis(1);
        let idle_snap = tracker.poll_change(t_after_burst, false).unwrap().unwrap();
        assert!(!idle_snap.active);
        assert_eq!(idle_snap.client_count, 2);

        // Disconnect one, then expire the other after PRESENCE_TTL.
        assert!(tracker.disconnect("c1"));
        let one_left = tracker.poll_change(t_after_burst, false).unwrap().unwrap();
        assert_eq!(one_left.client_count, 1);

        let t_expired = t0 + PRESENCE_TTL + Duration::from_millis(1);
        assert_eq!(tracker.poll_change(t_expired, false), Some(None));
    }
}
