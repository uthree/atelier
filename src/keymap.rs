//! Portable keymap engine: override-only persistence, normalization, conflict detection, and
//! live keystroke dispatch.
//!
//! Applications ship a static table of [`CommandSpec`] defaults using the portable `secondary-`
//! modifier (`cmd-` on macOS, `ctrl-` elsewhere). [`Keymap`] stores only the commands the user
//! has changed: an absent entry keeps the shipped default, while an entry mapped to an empty
//! `Vec` marks the command as *deliberately unbound*.

use std::collections::BTreeMap;

use gpui::{Keystroke, Modifiers};

use crate::preferences::keystroke_label;

/// Static descriptor for one user-bindable command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    /// Stable serialized command identifier (for example `"edit.undo"`).
    pub id: &'static str,
    /// Shipped default keystrokes in portable syntax (`secondary-` maps to `cmd-` on macOS and
    /// `ctrl-` on Windows/Linux).
    pub defaults: &'static [&'static str],
}

impl CommandSpec {
    /// Create a command specification with `id` and shipped `defaults`.
    pub const fn new(id: &'static str, defaults: &'static [&'static str]) -> Self {
        Self { id, defaults }
    }
}

/// Canonicalizes a portable keystroke string (canonical modifier order, lowercase key).
///
/// Handles the trailing `-` key (such as `"secondary--"` or `"-"`). Returns `None` if the input
/// is empty or names no non-modifier key.
pub fn normalize_portable(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() {
        return None;
    }

    let mut secondary = false;
    let mut ctrl = false;
    let mut cmd = false;
    let mut alt = false;
    let mut shift = false;
    let mut key: Option<String> = None;

    // Handle trailing `-` key (e.g. `secondary--` or `-`).
    let (prefix, trailing_dash) = if let Some(prefix) = trimmed.strip_suffix("--") {
        (prefix, true)
    } else if trimmed == "-" {
        ("", true)
    } else {
        (trimmed.as_str(), false)
    };

    if trailing_dash {
        key = Some("-".to_string());
    }

    for part in prefix.split('-').filter(|part| !part.is_empty()) {
        match part {
            "secondary" => secondary = true,
            "ctrl" | "control" => {
                if cfg!(target_os = "macos") {
                    ctrl = true;
                } else {
                    secondary = true;
                }
            }
            "cmd" | "super" | "platform" | "meta" => {
                if cfg!(target_os = "macos") {
                    secondary = true;
                } else {
                    cmd = true;
                }
            }
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            other => {
                key = Some(other.to_string());
            }
        }
    }

    let key = key?;
    if is_modifier_only_key(&key) {
        return None;
    }

    let mut parts = Vec::with_capacity(6);
    if secondary {
        parts.push("secondary");
    }
    if ctrl {
        parts.push("ctrl");
    }
    if cmd {
        parts.push("cmd");
    }
    if alt {
        parts.push("alt");
    }
    if shift {
        parts.push("shift");
    }
    parts.push(&key);
    Some(parts.join("-"))
}

fn is_modifier_only_key(key: &str) -> bool {
    matches!(
        key,
        "shift" | "control" | "ctrl" | "alt" | "option" | "cmd" | "super" | "platform" | "meta"
    )
}

/// Expands portable `secondary-` syntax into a gpui-parseable keystroke for the current platform
/// (`cmd-` on macOS, `ctrl-` elsewhere).
pub fn expand_portable(raw: &str) -> String {
    let normalized = normalize_portable(raw).unwrap_or_else(|| raw.trim().to_lowercase());
    let platform_mod = if cfg!(target_os = "macos") {
        "cmd-"
    } else {
        "ctrl-"
    };
    if let Some(rest) = normalized.strip_prefix("secondary-") {
        format!("{platform_mod}{rest}")
    } else {
        normalized
    }
}

/// Parses a portable keystroke string (such as `"secondary-shift-z"` or `"secondary--"`) into a
/// [`gpui::Keystroke`] for the current platform without requiring a `'static` string.
pub fn parse_portable_keystroke(raw: &str) -> Option<Keystroke> {
    let normalized = normalize_portable(raw)?;
    let (prefix, trailing_dash) = if let Some(prefix) = normalized.strip_suffix("--") {
        (prefix, true)
    } else if normalized == "-" {
        ("", true)
    } else {
        (normalized.as_str(), false)
    };

    let mut modifiers = Modifiers::default();
    let mut key: Option<String> = trailing_dash.then(|| "-".to_string());

    for part in prefix.split('-').filter(|p| !p.is_empty()) {
        match part {
            "secondary" => {
                if cfg!(target_os = "macos") {
                    modifiers.platform = true;
                } else {
                    modifiers.control = true;
                }
            }
            "ctrl" => modifiers.control = true,
            "cmd" => modifiers.platform = true,
            "alt" => modifiers.alt = true,
            "shift" => modifiers.shift = true,
            other => {
                if !is_valid_key_name(other) {
                    return None;
                }
                key = Some(other.to_string());
            }
        }
    }

    let key = key?;
    Some(Keystroke {
        modifiers,
        key,
        key_char: None,
    })
}

fn is_valid_key_name(key: &str) -> bool {
    if key.chars().count() == 1 {
        let ch = key.chars().next().unwrap();
        return ch.is_ascii_graphic();
    }
    matches!(
        key,
        "space"
            | "enter"
            | "escape"
            | "tab"
            | "backspace"
            | "delete"
            | "insert"
            | "home"
            | "end"
            | "pageup"
            | "pagedown"
            | "up"
            | "down"
            | "left"
            | "right"
            | "f1"
            | "f2"
            | "f3"
            | "f4"
            | "f5"
            | "f6"
            | "f7"
            | "f8"
            | "f9"
            | "f10"
            | "f11"
            | "f12"
            | "f13"
            | "f14"
            | "f15"
            | "f16"
            | "f17"
            | "f18"
            | "f19"
            | "f20"
    )
}

/// Returns `true` when `raw` normalizes and parses into a valid [`gpui::Keystroke`].
pub fn is_valid_keystroke(raw: &str) -> bool {
    parse_portable_keystroke(raw).is_some()
}

/// Converts a live [`gpui::Keystroke`] into canonical portable syntax.
///
/// Returns `None` for bare modifier presses.
pub fn keystroke_to_portable(ks: &Keystroke) -> Option<String> {
    let key = ks.key.trim().to_lowercase();
    if key.is_empty() || is_modifier_only_key(&key) {
        return None;
    }

    let mut parts: Vec<&str> = Vec::with_capacity(6);
    if cfg!(target_os = "macos") {
        if ks.modifiers.platform {
            parts.push("secondary");
        }
        if ks.modifiers.control {
            parts.push("ctrl");
        }
    } else {
        if ks.modifiers.control {
            parts.push("secondary");
        }
        if ks.modifiers.platform {
            parts.push("cmd");
        }
    }
    if ks.modifiers.alt {
        parts.push("alt");
    }
    if ks.modifiers.shift {
        parts.push("shift");
    }
    parts.push(&key);
    Some(parts.join("-"))
}

/// Formats a portable or platform keystroke string for human display using the same rules as
/// [`crate::keystroke_label`].
pub fn format_keystroke(raw: &str) -> String {
    if raw.trim().is_empty() {
        return String::new();
    }
    match parse_portable_keystroke(raw) {
        Some(ks) => keystroke_label(&ks).to_string(),
        None => expand_portable(raw),
    }
}

/// User-customizable key bindings stored as overrides on top of shipped [`CommandSpec`] defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap {
    specs: Vec<CommandSpec>,
    overrides: BTreeMap<String, Vec<String>>,
}

impl Keymap {
    /// Creates a keymap with no overrides on top of `specs`.
    pub fn new(specs: &[CommandSpec]) -> Self {
        Self {
            specs: specs.to_vec(),
            overrides: BTreeMap::new(),
        }
    }

    /// Creates a keymap from persisted `overrides`, discarding unknown commands, unparseable
    /// keystrokes, and redundant entries that match the shipped defaults.
    pub fn from_overrides(specs: &[CommandSpec], overrides: BTreeMap<String, Vec<String>>) -> Self {
        let mut map = Self {
            specs: specs.to_vec(),
            overrides,
        };
        map.discard_unusable();
        map
    }

    /// The shipped command specifications.
    pub fn specs(&self) -> &[CommandSpec] {
        &self.specs
    }

    /// Persisted override map (only commands that differ from shipped defaults).
    pub fn overrides(&self) -> &BTreeMap<String, Vec<String>> {
        &self.overrides
    }

    /// Consumes the keymap and returns the override map for serialization.
    pub fn into_overrides(self) -> BTreeMap<String, Vec<String>> {
        self.overrides
    }

    fn spec(&self, id: &str) -> Option<&CommandSpec> {
        self.specs.iter().find(|spec| spec.id == id)
    }

    fn matches_defaults(spec: &CommandSpec, keystrokes: &[String]) -> bool {
        let shipped: Vec<String> = spec
            .defaults
            .iter()
            .filter_map(|ks| normalize_portable(ks))
            .collect();
        let written: Vec<String> = keystrokes
            .iter()
            .filter_map(|ks| normalize_portable(ks))
            .collect();
        written == shipped
    }

    /// Drops overrides naming unknown commands or invalid keystrokes, and removes entries that
    /// collapsed back to the shipped defaults. An entry whose keystrokes were all invalid is kept
    /// as an empty list so an intentionally unbound command does not snap back to its default.
    pub fn discard_unusable(&mut self) {
        let specs = &self.specs;
        self.overrides.retain(|id, keystrokes| {
            let Some(spec) = specs.iter().find(|spec| spec.id == id) else {
                return false;
            };
            let mut cleaned = Vec::with_capacity(keystrokes.len());
            for ks in keystrokes.iter() {
                if let Some(norm) = normalize_portable(ks)
                    && is_valid_keystroke(&norm)
                    && !cleaned.contains(&norm)
                {
                    cleaned.push(norm);
                }
            }
            *keystrokes = cleaned;
            !Self::matches_defaults(spec, keystrokes)
        });
    }

    /// Every portable keystroke bound to `id`, whether default or overridden.
    pub fn keystrokes(&self, id: &str) -> Vec<&str> {
        if let Some(custom) = self.overrides.get(id) {
            return custom.iter().map(String::as_str).collect();
        }
        self.spec(id)
            .map(|spec| spec.defaults.to_vec())
            .unwrap_or_default()
    }

    /// The primary portable keystroke for `id`, or `None` when unbound.
    pub fn primary(&self, id: &str) -> Option<&str> {
        self.keystrokes(id).first().copied()
    }

    /// All bound keystrokes formatted for display on the current platform.
    pub fn displays(&self, id: &str) -> Vec<String> {
        self.keystrokes(id)
            .into_iter()
            .map(format_keystroke)
            .collect()
    }

    /// The primary keystroke formatted for display on the current platform, or empty when unbound.
    pub fn primary_display(&self, id: &str) -> String {
        self.primary(id).map(format_keystroke).unwrap_or_default()
    }

    /// Returns `true` when `id` has a user override differing from its shipped default.
    pub fn is_overridden(&self, id: &str) -> bool {
        self.overrides.contains_key(id)
    }

    /// Returns `true` when `id` currently has no keystrokes bound.
    pub fn is_unbound(&self, id: &str) -> bool {
        self.keystrokes(id).is_empty()
    }

    fn owned_keystrokes(&self, id: &str) -> Vec<String> {
        self.keystrokes(id)
            .into_iter()
            .filter_map(normalize_portable)
            .collect()
    }

    fn store(&mut self, id: &str, keystrokes: Vec<String>) {
        let Some(spec) = self.spec(id).copied() else {
            return;
        };
        if Self::matches_defaults(&spec, &keystrokes) {
            self.overrides.remove(id);
        } else {
            self.overrides.insert(id.to_string(), keystrokes);
        }
    }

    /// Replaces the keystroke at `index` (or appends when `index` is past the end).
    ///
    /// Returns `false` if `id` is unknown, `keystroke` is invalid, or the command already holds
    /// the same keystroke in a different slot.
    pub fn set_at(&mut self, id: &str, index: usize, keystroke: &str) -> bool {
        if self.spec(id).is_none() {
            return false;
        }
        let Some(normalized) = normalize_portable(keystroke) else {
            return false;
        };
        if !is_valid_keystroke(&normalized) {
            return false;
        }
        let mut current = self.owned_keystrokes(id);
        let duplicate_elsewhere = current
            .iter()
            .enumerate()
            .any(|(slot, held)| slot != index && *held == normalized);
        if duplicate_elsewhere {
            return false;
        }
        match current.get_mut(index) {
            Some(slot) => *slot = normalized,
            None => current.push(normalized),
        }
        self.store(id, current);
        true
    }

    /// Appends an alternate `keystroke` to `id`.
    pub fn add(&mut self, id: &str, keystroke: &str) -> bool {
        let len = self.keystrokes(id).len();
        self.set_at(id, len, keystroke)
    }

    /// Removes the keystroke at `index`, returning `true` if a slot was removed.
    pub fn remove_at(&mut self, id: &str, index: usize) -> bool {
        if self.spec(id).is_none() {
            return false;
        }
        let mut current = self.owned_keystrokes(id);
        if index >= current.len() {
            return false;
        }
        current.remove(index);
        self.store(id, current);
        true
    }

    /// Deliberately unbinds all keystrokes for `id`.
    pub fn unbind(&mut self, id: &str) {
        self.store(id, Vec::new());
    }

    /// Restores `id` to its shipped defaults.
    pub fn reset(&mut self, id: &str) {
        self.overrides.remove(id);
    }

    /// Restores every command to its shipped defaults.
    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }

    /// Returns the IDs of all *other* commands currently bound to `keystroke`.
    pub fn conflicts(&self, id: &str, keystroke: &str) -> Vec<&'static str> {
        let Some(target) = normalize_portable(keystroke) else {
            return Vec::new();
        };
        self.specs
            .iter()
            .filter(|spec| spec.id != id)
            .filter(|spec| {
                self.keystrokes(spec.id)
                    .into_iter()
                    .filter_map(normalize_portable)
                    .any(|bound| bound == target)
            })
            .map(|spec| spec.id)
            .collect()
    }

    /// Finds the first command matching a live [`gpui::Keystroke`].
    pub fn match_keystroke(&self, ks: &Keystroke) -> Option<&'static str> {
        let portable = keystroke_to_portable(ks)?;
        self.specs.iter().find_map(|spec| {
            self.keystrokes(spec.id)
                .into_iter()
                .filter_map(normalize_portable)
                .any(|bound| bound == portable)
                .then_some(spec.id)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPECS: &[CommandSpec] = &[
        CommandSpec::new("file.save", &["secondary-s"]),
        CommandSpec::new("edit.redo", &["secondary-shift-z", "secondary-y"]),
        CommandSpec::new("timeline.zoom_out", &["secondary--"]),
        CommandSpec::new("transport.play", &["space"]),
    ];

    #[test]
    fn normalizes_modifiers_and_trailing_dash() {
        assert_eq!(
            normalize_portable("Shift-Secondary-Z"),
            Some("secondary-shift-z".to_string())
        );
        assert_eq!(
            normalize_portable("secondary--"),
            Some("secondary--".to_string())
        );
        assert_eq!(normalize_portable("-"), Some("-".to_string()));
        assert_eq!(normalize_portable("shift"), None);
        assert_eq!(normalize_portable("   "), None);
    }

    #[test]
    fn override_persistence_distinguishes_default_and_unbound() {
        let mut map = Keymap::new(SPECS);
        assert!(!map.is_overridden("file.save"));
        assert_eq!(map.keystrokes("file.save"), vec!["secondary-s"]);

        map.unbind("file.save");
        assert!(map.is_overridden("file.save"));
        assert!(map.is_unbound("file.save"));
        assert_eq!(map.overrides().get("file.save"), Some(&Vec::new()));

        assert!(map.set_at("file.save", 0, "secondary-s"));
        assert!(!map.is_overridden("file.save"));
        assert!(map.overrides().is_empty());
    }

    #[test]
    fn discards_unknown_and_invalid_entries_on_load() {
        let mut raw = BTreeMap::new();
        raw.insert("removed.cmd".to_string(), vec!["secondary-k".to_string()]);
        raw.insert(
            "file.save".to_string(),
            vec!["not-a-real-key-!!!".to_string()],
        );
        raw.insert("transport.play".to_string(), vec!["SPACE".to_string()]);

        let map = Keymap::from_overrides(SPECS, raw);
        assert!(!map.overrides().contains_key("removed.cmd"));
        // Invalid-only override stays explicitly unbound rather than snapping back to default.
        assert!(map.is_unbound("file.save"));
        // Normalized-to-default override is dropped.
        assert!(!map.is_overridden("transport.play"));
    }

    #[test]
    fn detects_conflicts_and_prevents_duplicates_in_same_command() {
        let mut map = Keymap::new(SPECS);
        assert!(!map.add("edit.redo", "secondary-y"));
        assert!(map.add("file.save", "secondary-y"));
        assert_eq!(map.conflicts("file.save", "secondary-y"), vec!["edit.redo"]);
        assert_eq!(map.conflicts("edit.redo", "secondary-y"), vec!["file.save"]);
    }

    #[test]
    fn matches_live_keystrokes() {
        let map = Keymap::new(SPECS);
        let save = parse_portable_keystroke("secondary-s").unwrap();
        assert_eq!(map.match_keystroke(&save), Some("file.save"));

        let zoom_out = parse_portable_keystroke("secondary--").unwrap();
        assert_eq!(map.match_keystroke(&zoom_out), Some("timeline.zoom_out"));
    }

    #[test]
    fn formats_keystroke_consistently() {
        let label = format_keystroke("secondary-shift-p");
        assert!(!label.is_empty());
        assert!(label.contains('P'));
        assert_eq!(format_keystroke(""), "");
    }
}
