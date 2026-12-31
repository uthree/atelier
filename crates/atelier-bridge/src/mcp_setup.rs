//! External coding-agent MCP configuration discovery, registration, repair, and permission rules.
//!
//! Keeps an application's live MCP server registered across supported desktop and CLI coding
//! agents (Codex, Claude Desktop, Claude Code CLI, Antigravity, OpenCode, and T3 Code) so both
//! desktop UI actions and CLI setup commands share one source of truth.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::wire::write_atomic_file;

/// Provider/vendor family for an external coding agent, used by UIs to choose a brand mark or
/// fallback icon without matching on individual [`ExternalAgentApp`] variants.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentVendor {
    /// OpenAI (Codex).
    OpenAi,
    /// Anthropic (Claude).
    Anthropic,
    /// Google (Antigravity).
    Google,
    /// Open-source / multi-vendor agent (OpenCode, T3 Code, etc.).
    OpenSource,
    /// Any other vendor.
    Other,
}

/// External coding-agent frontends supported for MCP configuration and launching.
///
/// Marked `#[non_exhaustive]` so adding a new agent in Atelier never breaks downstream crates.
/// Iterate [`ExternalAgentApp::ALL`], [`ExternalAgentApp::desktop_apps`],
/// [`ExternalAgentApp::cli_apps`], or [`ExternalAgentApp::subagent_apps`] instead of hardcoding
/// variant lists so updating `atelier-bridge` automatically surfaces new agents in your UI.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalAgentApp {
    /// OpenAI Codex desktop application (`codex://`).
    CodexDesktop,
    /// OpenAI Codex CLI (`codex`).
    CodexCli,
    /// Anthropic Claude Desktop (`claude://`).
    ClaudeDesktop,
    /// Anthropic Claude Code CLI (`claude`).
    ClaudeCodeCli,
    /// Google Antigravity desktop app (`antigravity://`).
    AntigravityDesktop,
    /// Google Antigravity CLI (`agy`).
    AntigravityCli,
    /// OpenCode desktop app (`opencode://`).
    OpenCodeDesktop,
    /// OpenCode CLI (`opencode`).
    OpenCodeCli,
    /// T3 Code desktop app (`t3` CLI).
    T3Code,
}

impl ExternalAgentApp {
    /// Every supported external coding agent in canonical menu display order.
    pub const ALL: &'static [Self] = &[
        Self::CodexDesktop,
        Self::CodexCli,
        Self::ClaudeDesktop,
        Self::ClaudeCodeCli,
        Self::AntigravityDesktop,
        Self::AntigravityCli,
        Self::OpenCodeDesktop,
        Self::OpenCodeCli,
        Self::T3Code,
    ];

    /// Desktop GUI external agents in canonical order.
    pub fn desktop_apps() -> impl Iterator<Item = Self> {
        Self::ALL.iter().copied().filter(|app| app.is_desktop())
    }

    /// Terminal CLI external agents in canonical order.
    pub fn cli_apps() -> impl Iterator<Item = Self> {
        Self::ALL.iter().copied().filter(|app| app.is_cli())
    }

    /// CLI agents that support autonomous non-interactive subagent execution.
    pub fn subagent_apps() -> impl Iterator<Item = Self> {
        Self::ALL
            .iter()
            .copied()
            .filter(|app| app.supports_subagent())
    }

    /// Stable snake_case identifier matching serde serialization.
    pub fn slug(self) -> &'static str {
        match self {
            Self::CodexDesktop => "codex_desktop",
            Self::CodexCli => "codex_cli",
            Self::ClaudeDesktop => "claude_desktop",
            Self::ClaudeCodeCli => "claude_code_cli",
            Self::AntigravityDesktop => "antigravity_desktop",
            Self::AntigravityCli => "antigravity_cli",
            Self::OpenCodeDesktop => "opencode_desktop",
            Self::OpenCodeCli => "opencode_cli",
            Self::T3Code => "t3_code",
        }
    }

    /// Parses a [`Self::slug`] string (case-insensitive; accepts `-` or `_`).
    pub fn parse(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase().replace('-', "_");
        Self::ALL
            .iter()
            .copied()
            .find(|app| app.slug() == normalized)
    }

    /// Human-readable display label.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::CodexDesktop => "Codex Desktop",
            Self::CodexCli => "Codex CLI",
            Self::ClaudeDesktop => "Claude Desktop",
            Self::ClaudeCodeCli => "Claude Code CLI",
            Self::AntigravityDesktop => "Antigravity Desktop",
            Self::AntigravityCli => "Antigravity CLI",
            Self::OpenCodeDesktop => "OpenCode Desktop",
            Self::OpenCodeCli => "OpenCode CLI",
            Self::T3Code => "T3 Code",
        }
    }

    /// Whether this frontend is a terminal CLI rather than a GUI desktop app.
    pub fn is_cli(self) -> bool {
        matches!(
            self,
            Self::CodexCli | Self::ClaudeCodeCli | Self::AntigravityCli | Self::OpenCodeCli
        )
    }

    /// Whether this frontend is a desktop GUI application.
    pub fn is_desktop(self) -> bool {
        !self.is_cli()
    }

    /// Whether this agent supports non-interactive subagent runs via [`crate::build_subagent_plan`].
    pub fn supports_subagent(self) -> bool {
        self.is_cli()
    }

    /// Lookup key in [`crate::CliPaths`] for agents that invoke a local CLI binary, or `None` for
    /// pure URI-scheme desktop launchers.
    pub fn cli_path_key(self) -> Option<&'static str> {
        match self {
            Self::CodexCli => Some("codex"),
            Self::ClaudeCodeCli => Some("claude"),
            Self::AntigravityCli => Some("antigravity"),
            Self::OpenCodeCli => Some("opencode"),
            Self::T3Code => Some("t3"),
            Self::CodexDesktop
            | Self::ClaudeDesktop
            | Self::AntigravityDesktop
            | Self::OpenCodeDesktop => None,
        }
    }

    /// Short executable name hint shown in settings placeholders, when [`Self::cli_path_key`] is `Some`.
    pub fn executable_hint(self) -> Option<&'static str> {
        match self {
            Self::CodexCli => Some("codex"),
            Self::ClaudeCodeCli => Some("claude"),
            Self::AntigravityCli => Some("agy"),
            Self::OpenCodeCli => Some("opencode"),
            Self::T3Code => Some("t3"),
            Self::CodexDesktop
            | Self::ClaudeDesktop
            | Self::AntigravityDesktop
            | Self::OpenCodeDesktop => None,
        }
    }

    /// Vendor grouping for UI icon/logo selection.
    pub fn vendor(self) -> AgentVendor {
        match self {
            Self::CodexDesktop | Self::CodexCli => AgentVendor::OpenAi,
            Self::ClaudeDesktop | Self::ClaudeCodeCli => AgentVendor::Anthropic,
            Self::AntigravityDesktop | Self::AntigravityCli => AgentVendor::Google,
            Self::OpenCodeDesktop | Self::OpenCodeCli | Self::T3Code => AgentVendor::OpenSource,
        }
    }

    /// Shared global [`McpSetupTarget`] corresponding to this agent, or `None` for agents that use
    /// a per-app `--mcp-config` file (such as `ClaudeCodeCli`).
    pub fn setup_target(self) -> Option<McpSetupTarget> {
        match self {
            Self::CodexDesktop | Self::CodexCli => Some(McpSetupTarget::Codex),
            Self::ClaudeDesktop => Some(McpSetupTarget::ClaudeDesktop),
            Self::AntigravityDesktop | Self::AntigravityCli => Some(McpSetupTarget::Antigravity),
            Self::OpenCodeDesktop | Self::OpenCodeCli => Some(McpSetupTarget::OpenCode),
            Self::T3Code => Some(McpSetupTarget::T3Code),
            Self::ClaudeCodeCli => None,
        }
    }
}

/// Descriptor for one configurable CLI executable path row in a Settings → Agent screen.
///
/// Iterate [`CLI_PATH_SPECS`] to build settings rows automatically without hardcoding agent fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CliPathSpec {
    /// Key stored in [`crate::CliPaths`] (matches [`ExternalAgentApp::cli_path_key`]).
    pub key: &'static str,
    /// Human-readable label for the settings row.
    pub label: &'static str,
    /// Short executable name shown in placeholder text (for example `"codex"` or `"agy"`).
    pub executable_hint: &'static str,
    /// Representative [`ExternalAgentApp`] using this CLI binary.
    pub app: ExternalAgentApp,
}

/// Every configurable external agent CLI path in display order.
pub const CLI_PATH_SPECS: &[CliPathSpec] = &[
    CliPathSpec {
        key: "codex",
        label: "Codex CLI",
        executable_hint: "codex",
        app: ExternalAgentApp::CodexCli,
    },
    CliPathSpec {
        key: "claude",
        label: "Claude Code CLI",
        executable_hint: "claude",
        app: ExternalAgentApp::ClaudeCodeCli,
    },
    CliPathSpec {
        key: "antigravity",
        label: "Antigravity CLI",
        executable_hint: "agy",
        app: ExternalAgentApp::AntigravityCli,
    },
    CliPathSpec {
        key: "opencode",
        label: "OpenCode CLI",
        executable_hint: "opencode",
        app: ExternalAgentApp::OpenCodeCli,
    },
    CliPathSpec {
        key: "t3",
        label: "T3 Code CLI",
        executable_hint: "t3",
        app: ExternalAgentApp::T3Code,
    },
];

/// Application-specific description of the stdio MCP server to register in external agents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerSpec {
    /// Primary MCP server key (for example `"auris-live"`).
    pub server_name: String,
    /// Legacy server keys recognized during inspection and repair (for example `"auris_live"`).
    pub legacy_server_names: Vec<String>,
    /// Executable path or command name to invoke (for example `"/path/to/auris-mcp"`).
    pub command: String,
    /// Arguments passed to `command` (for example `["--live"]`).
    pub args: Vec<String>,
    /// Executable file stem used to recognize older builds during auto-repair (for example `"auris-mcp"`).
    pub binary_stem: String,
}

impl McpServerSpec {
    /// Builds a server specification with no legacy aliases.
    pub fn new(
        server_name: impl Into<String>,
        command: impl Into<String>,
        args: Vec<String>,
        binary_stem: impl Into<String>,
    ) -> Self {
        Self {
            server_name: server_name.into(),
            legacy_server_names: Vec::new(),
            command: command.into(),
            args,
            binary_stem: binary_stem.into(),
        }
    }

    /// Registers an additional legacy server name recognized during inspect/update.
    pub fn with_legacy_name(mut self, name: impl Into<String>) -> Self {
        self.legacy_server_names.push(name.into());
        self
    }

    /// Iterates over the primary server name followed by any legacy aliases.
    pub fn candidate_names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.server_name.as_str())
            .chain(self.legacy_server_names.iter().map(String::as_str))
    }
}

/// Outcome of ensuring an MCP server is configured in a target app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum McpRegistration {
    /// The app already had an up-to-date (or user-customized) entry.
    AlreadyConfigured,
    /// Added a new MCP entry.
    Registered,
    /// Updated an existing MCP entry whose `command` path was broken or pointed to an older build.
    Updated,
}

/// Distinct configuration-file targets managed by bulk MCP setup commands.
///
/// Desktop and CLI frontends that share one config file appear once here.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum McpSetupTarget {
    /// OpenAI Codex (`~/.codex/config.toml`, shared by Codex Desktop and Codex CLI).
    Codex,
    /// Anthropic Claude Desktop (`claude_desktop_config.json`).
    ClaudeDesktop,
    /// Google Antigravity (`~/.gemini/config/mcp_config.json`, shared by Desktop and `agy` CLI).
    Antigravity,
    /// OpenCode (`~/.config/opencode/opencode.json`, shared by Desktop and CLI).
    OpenCode,
    /// T3 Code (`~/.t3/userdata/settings.json`).
    T3Code,
}

impl McpSetupTarget {
    /// Every supported setup target in display order.
    pub const ALL: &'static [Self] = &[
        Self::Codex,
        Self::ClaudeDesktop,
        Self::Antigravity,
        Self::OpenCode,
        Self::T3Code,
    ];

    /// Parses a CLI target selector (case-insensitive; accepts common short aliases).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "codex" | "codex-desktop" | "codex-cli" | "chatgpt" => Some(Self::Codex),
            "claude" | "claude-desktop" => Some(Self::ClaudeDesktop),
            "antigravity" | "agy" | "antigravity-desktop" | "antigravity-cli" => {
                Some(Self::Antigravity)
            }
            "opencode" | "opencode-desktop" | "opencode-cli" => Some(Self::OpenCode),
            "t3" | "t3-code" | "t3code" => Some(Self::T3Code),
            _ => None,
        }
    }

    /// Canonical CLI slug for this target.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::ClaudeDesktop => "claude",
            Self::Antigravity => "antigravity",
            Self::OpenCode => "opencode",
            Self::T3Code => "t3",
        }
    }

    /// Human-readable display label.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Codex => "Codex (Desktop & CLI)",
            Self::ClaudeDesktop => "Claude Desktop",
            Self::Antigravity => "Antigravity (Desktop & CLI)",
            Self::OpenCode => "OpenCode (Desktop & CLI)",
            Self::T3Code => "T3 Code",
        }
    }

    /// Representative [`ExternalAgentApp`] whose config file format matches this target.
    pub fn representative_app(self) -> ExternalAgentApp {
        match self {
            Self::Codex => ExternalAgentApp::CodexDesktop,
            Self::ClaudeDesktop => ExternalAgentApp::ClaudeDesktop,
            Self::Antigravity => ExternalAgentApp::AntigravityDesktop,
            Self::OpenCode => ExternalAgentApp::OpenCodeDesktop,
            Self::T3Code => ExternalAgentApp::T3Code,
        }
    }

    /// Returns whether the target appears installed on disk based on its resolved config path.
    pub fn is_installed_at(config_path: &Path) -> bool {
        config_path.is_file() || config_path.parent().is_some_and(Path::is_dir)
    }
}

/// Read-only inspection status of an MCP entry in one config file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum McpInspectStatus {
    /// Entry is present and up to date (or points to an existing user-customized wrapper).
    Configured {
        /// Command path currently stored in the config file.
        command: String,
    },
    /// Entry exists, but its command path is broken or points to an older build.
    NeedsUpdate {
        /// Existing stale or broken command path.
        existing_command: String,
    },
    /// No matching entry is present yet.
    Missing,
    /// Config file could not be read or parsed.
    Invalid {
        /// Human-readable error message.
        error: String,
    },
}

/// Action outcome recorded for one target during [`setup_external_mcp`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum McpSetupStatus {
    /// Added a fresh MCP entry.
    Registered,
    /// Repaired or updated an existing MCP entry.
    Updated,
    /// Already registered and up to date.
    AlreadyConfigured,
    /// Target was skipped because the app does not appear installed on this machine.
    SkippedNotInstalled,
    /// Check mode: entry is missing and would be registered.
    Missing,
    /// Check mode: entry exists with a broken or older command path and would be updated.
    NeedsUpdate {
        /// Existing stale or broken command path.
        existing_command: String,
    },
    /// Failed to inspect or update this target's config file.
    Failed {
        /// Human-readable error message.
        error: String,
    },
}

/// Per-target report entry returned by [`setup_external_mcp`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct McpSetupOutcome {
    /// Target agent family.
    pub target: McpSetupTarget,
    /// Resolved MCP configuration file path, if the host's home/config directories exist.
    pub config_path: Option<PathBuf>,
    /// Whether the target's config file or directory already exists on this machine.
    pub installed: bool,
    /// What happened (or would happen in check-only mode).
    pub outcome: McpSetupStatus,
}

/// Risk tier of a live MCP tool, used for pre-approving undoable edits in external CLI launchers
/// while keeping disk/external actions behind explicit user confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolSafety {
    /// Inspects the open document or references without mutating the document or disk.
    ReadOnly,
    /// Mutates only the open in-memory document (reversible via Undo) or controls playback.
    ReversibleEdit,
    /// Persists files to disk, accesses the network, launches processes, or has irreversible effects.
    ExternalOrDisk,
}

/// Application-supplied safety classification lists for its live MCP tools.
#[derive(Clone, Copy, Debug, Default)]
pub struct ToolSafetyCatalog<'a> {
    /// Tools that only inspect state.
    pub read_only: &'a [&'a str],
    /// Tools whose mutations are reversible inside the open editor.
    pub reversible: &'a [&'a str],
    /// Tools that require explicit user confirmation (disk, network, process launch).
    pub confirmation: &'a [&'a str],
}

impl<'a> ToolSafetyCatalog<'a> {
    /// Explicit safety tier for a known tool name, or `None` if unclassified.
    pub fn classify_known(&self, name: &str) -> Option<ToolSafety> {
        if self.read_only.contains(&name) {
            Some(ToolSafety::ReadOnly)
        } else if self.reversible.contains(&name) {
            Some(ToolSafety::ReversibleEdit)
        } else if self.confirmation.contains(&name) {
            Some(ToolSafety::ExternalOrDisk)
        } else {
            None
        }
    }

    /// Safety tier for `name`, failing closed to [`ToolSafety::ExternalOrDisk`] for unknown tools.
    pub fn safety(&self, name: &str) -> ToolSafety {
        self.classify_known(name)
            .unwrap_or(ToolSafety::ExternalOrDisk)
    }
}

/// Locates an MCP binary named `binary_stem` (`.exe` appended on Windows) next to the running
/// executable, then on `PATH`, falling back to `binary_stem`.
pub fn find_mcp_binary(binary_stem: &str) -> String {
    let bin_name = if cfg!(windows) {
        format!("{binary_stem}.exe")
    } else {
        binary_stem.to_string()
    };
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join(&bin_name);
        if sibling.is_file() {
            return sibling.to_string_lossy().into_owned();
        }
    }
    if let Some(candidate) = find_on_path(&bin_name) {
        return candidate.to_string_lossy().into_owned();
    }
    binary_stem.to_string()
}

/// Default MCP configuration file path for each supported external agent.
///
/// `ClaudeCodeCli` uses an app-managed MCP config path passed via `--mcp-config` (`claude_cli_config_path`)
/// instead of mutating the user's global Claude Code config.
pub fn default_mcp_config_path(
    app: ExternalAgentApp,
    claude_cli_config_path: Option<&Path>,
) -> Option<PathBuf> {
    if app == ExternalAgentApp::ClaudeCodeCli {
        return claude_cli_config_path.map(Path::to_path_buf);
    }
    let home = user_home_dir()?;
    match app {
        ExternalAgentApp::CodexDesktop | ExternalAgentApp::CodexCli => {
            Some(home.join(".codex").join("config.toml"))
        }
        ExternalAgentApp::ClaudeDesktop => {
            if cfg!(target_os = "macos") {
                Some(
                    home.join("Library")
                        .join("Application Support")
                        .join("Claude")
                        .join("claude_desktop_config.json"),
                )
            } else if cfg!(windows) {
                let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
                let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
                resolve_windows_claude_config_path(local.as_deref(), roaming.as_deref())
            } else {
                Some(
                    home.join(".config")
                        .join("Claude")
                        .join("claude_desktop_config.json"),
                )
            }
        }
        ExternalAgentApp::AntigravityDesktop | ExternalAgentApp::AntigravityCli => {
            Some(resolve_antigravity_mcp_config_path(&home))
        }
        ExternalAgentApp::OpenCodeDesktop | ExternalAgentApp::OpenCodeCli => {
            let xdg = std::env::var_os("XDG_CONFIG_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from);
            Some(resolve_opencode_mcp_config_path(xdg.as_deref(), &home))
        }
        ExternalAgentApp::T3Code => {
            let t3_home = std::env::var_os("T3CODE_HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from);
            Some(resolve_t3_code_mcp_config_path(t3_home.as_deref(), &home))
        }
        ExternalAgentApp::ClaudeCodeCli => unreachable!(),
    }
}

/// Resolves Windows Claude Desktop's `claude_desktop_config.json`, supporting:
/// 1. Modern MSIX migrated user data (`%LOCALAPPDATA%\Claude-Data\claude_*\claude_desktop_config.json`),
/// 2. Unmigrated MSIX package storage (`%LOCALAPPDATA%\Packages\Claude_*\LocalCache\Roaming\Claude\...`),
/// 3. Classic Squirrel/EXE installer storage (`%APPDATA%\Claude\claude_desktop_config.json`).
pub fn resolve_windows_claude_config_path(
    local_app_data: Option<&Path>,
    roaming_app_data: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(local) = local_app_data {
        let claude_data = local.join("Claude-Data");
        if let Ok(entries) = std::fs::read_dir(&claude_data) {
            let mut subdirs: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_dir()
                        && path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .is_some_and(|name| name.to_ascii_lowercase().starts_with("claude_"))
                })
                .collect();
            subdirs.sort();
            if let Some(existing) = subdirs
                .iter()
                .map(|dir| dir.join("claude_desktop_config.json"))
                .find(|cfg| cfg.is_file())
            {
                return Some(existing);
            }
            if let Some(first_dir) = subdirs.into_iter().next() {
                return Some(first_dir.join("claude_desktop_config.json"));
            }
        }

        let packages = local.join("Packages");
        if let Ok(entries) = std::fs::read_dir(&packages) {
            let mut pkg_dirs: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_dir()
                        && path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .is_some_and(|name| name.to_ascii_lowercase().starts_with("claude_"))
                })
                .collect();
            pkg_dirs.sort();
            for pkg in pkg_dirs {
                let roaming_claude = pkg.join("LocalCache").join("Roaming").join("Claude");
                if !roaming_claude.is_dir() {
                    continue;
                }
                let migrated_away = std::fs::read_dir(&roaming_claude)
                    .ok()
                    .into_iter()
                    .flatten()
                    .filter_map(Result::ok)
                    .any(|entry| {
                        entry
                            .file_name()
                            .to_str()
                            .is_some_and(|name| name.starts_with(".user-data-left."))
                    });
                if !migrated_away {
                    return Some(roaming_claude.join("claude_desktop_config.json"));
                }
            }
        }
    }

    roaming_app_data.map(|dir| dir.join("Claude").join("claude_desktop_config.json"))
}

/// Resolves Antigravity's global `mcp_config.json` (v2 `~/.gemini/config/mcp_config.json`,
/// falling back to legacy 1.x `~/.gemini/antigravity/mcp_config.json` when only legacy exists).
pub fn resolve_antigravity_mcp_config_path(home: &Path) -> PathBuf {
    let v2_dir = home.join(".gemini").join("config");
    let v2_path = v2_dir.join("mcp_config.json");
    if v2_dir.is_dir() || v2_path.is_file() {
        return v2_path;
    }
    let legacy = home
        .join(".gemini")
        .join("antigravity")
        .join("mcp_config.json");
    if legacy.is_file() {
        return legacy;
    }
    v2_path
}

/// Resolves OpenCode's global `opencode.json`.
pub fn resolve_opencode_mcp_config_path(xdg_config_home: Option<&Path>, home: &Path) -> PathBuf {
    let base = xdg_config_home
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".config"));
    base.join("opencode").join("opencode.json")
}

/// Resolves T3 Code's global `settings.json`.
pub fn resolve_t3_code_mcp_config_path(t3code_home: Option<&Path>, home: &Path) -> PathBuf {
    let base = t3code_home
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".t3"));
    base.join("userdata").join("settings.json")
}

/// Returns the default Antigravity CLI global settings path (`~/.gemini/antigravity-cli/settings.json`).
pub fn default_antigravity_cli_settings_path() -> Option<PathBuf> {
    Some(
        user_home_dir()?
            .join(".gemini")
            .join("antigravity-cli")
            .join("settings.json"),
    )
}

/// Ensures `spec` is registered in `app`'s default MCP config file without clobbering existing entries.
pub fn ensure_mcp_registered(
    app: ExternalAgentApp,
    spec: &McpServerSpec,
    claude_cli_config_path: Option<&Path>,
) -> Result<(PathBuf, McpRegistration), String> {
    let Some(path) = default_mcp_config_path(app, claude_cli_config_path) else {
        return Err("Could not determine home/config directory for MCP registration".into());
    };
    let status = ensure_mcp_registered_at(app, &path, spec)?;
    Ok((path, status))
}

/// Testable core of [`ensure_mcp_registered`] operating on an explicit config file path.
pub fn ensure_mcp_registered_at(
    app: ExternalAgentApp,
    path: &Path,
    spec: &McpServerSpec,
) -> Result<McpRegistration, String> {
    match app {
        ExternalAgentApp::CodexDesktop | ExternalAgentApp::CodexCli => {
            upsert_codex_toml_mcp(path, spec)
        }
        ExternalAgentApp::ClaudeDesktop
        | ExternalAgentApp::AntigravityDesktop
        | ExternalAgentApp::AntigravityCli => upsert_json_mcp_servers(path, spec),
        ExternalAgentApp::OpenCodeDesktop | ExternalAgentApp::OpenCodeCli => {
            upsert_opencode_json_mcp(path, spec)
        }
        ExternalAgentApp::T3Code => upsert_t3_code_json_mcp(path, spec),
        ExternalAgentApp::ClaudeCodeCli => write_claude_cli_mcp_file(path, spec),
    }
}

/// Inspects the current MCP registration for `spec` at `path` without writing any file.
pub fn inspect_mcp_registration_at(
    app: ExternalAgentApp,
    path: &Path,
    spec: &McpServerSpec,
) -> McpInspectStatus {
    match app {
        ExternalAgentApp::CodexDesktop | ExternalAgentApp::CodexCli => {
            inspect_codex_toml_mcp(path, spec)
        }
        ExternalAgentApp::ClaudeDesktop
        | ExternalAgentApp::AntigravityDesktop
        | ExternalAgentApp::AntigravityCli
        | ExternalAgentApp::ClaudeCodeCli => inspect_json_mcp_servers(path, spec),
        ExternalAgentApp::OpenCodeDesktop | ExternalAgentApp::OpenCodeCli => {
            inspect_opencode_json_mcp(path, spec)
        }
        ExternalAgentApp::T3Code => inspect_t3_code_json_mcp(path, spec),
    }
}

/// Registers, repairs, or inspects `spec` across the requested [`McpSetupTarget`] list.
///
/// When `include_uninstalled` is `false`, targets whose config directory/file does not exist on
/// this machine are reported as [`McpSetupStatus::SkippedNotInstalled`].
pub fn setup_external_mcp(
    targets: &[McpSetupTarget],
    spec: &McpServerSpec,
    include_uninstalled: bool,
    check_only: bool,
) -> Vec<McpSetupOutcome> {
    let mut outcomes = Vec::with_capacity(targets.len());
    for &target in targets {
        let app = target.representative_app();
        let Some(config_path) = default_mcp_config_path(app, None) else {
            outcomes.push(McpSetupOutcome {
                target,
                config_path: None,
                installed: false,
                outcome: McpSetupStatus::Failed {
                    error: "Could not determine home/config directory".into(),
                },
            });
            continue;
        };
        let installed = McpSetupTarget::is_installed_at(&config_path);
        if !installed && !include_uninstalled {
            outcomes.push(McpSetupOutcome {
                target,
                config_path: Some(config_path),
                installed: false,
                outcome: McpSetupStatus::SkippedNotInstalled,
            });
            continue;
        }
        let outcome = if check_only {
            match inspect_mcp_registration_at(app, &config_path, spec) {
                McpInspectStatus::Configured { .. } => McpSetupStatus::AlreadyConfigured,
                McpInspectStatus::NeedsUpdate { existing_command } => {
                    McpSetupStatus::NeedsUpdate { existing_command }
                }
                McpInspectStatus::Missing => McpSetupStatus::Missing,
                McpInspectStatus::Invalid { error } => McpSetupStatus::Failed { error },
            }
        } else {
            match ensure_mcp_registered_at(app, &config_path, spec) {
                Ok(McpRegistration::Registered) => McpSetupStatus::Registered,
                Ok(McpRegistration::Updated) => McpSetupStatus::Updated,
                Ok(McpRegistration::AlreadyConfigured) => McpSetupStatus::AlreadyConfigured,
                Err(error) => McpSetupStatus::Failed { error },
            }
        };
        outcomes.push(McpSetupOutcome {
            target,
            config_path: Some(config_path),
            installed,
            outcome,
        });
    }
    outcomes
}

/// Decides whether an existing MCP `command` should be repaired/updated to `desired_bin`.
///
/// Updates when `existing_cmd` is empty, points to a non-existent explicit path, or names
/// `binary_stem` (`.exe` stripped case-insensitively) and `desired_bin` exists on disk.
/// Preserves existing custom wrapper binaries untouched.
pub fn should_replace_mcp_command(
    existing_cmd: &str,
    desired_bin: &str,
    binary_stem: &str,
) -> bool {
    let existing = existing_cmd.trim();
    let desired = desired_bin.trim();
    if desired.is_empty() || existing == desired {
        return false;
    }
    if existing.is_empty() {
        return true;
    }
    let is_explicit_path = existing.contains('/') || existing.contains('\\');
    if is_explicit_path && !Path::new(existing).is_file() {
        return true;
    }
    let file_name = existing.rsplit(['/', '\\']).next().unwrap_or(existing);
    let stem = file_name
        .strip_suffix(".exe")
        .or_else(|| file_name.strip_suffix(".EXE"))
        .unwrap_or(file_name);
    stem.eq_ignore_ascii_case(binary_stem) && Path::new(desired).is_file()
}

/// Resolves the active server key in Antigravity's `mcp_config.json`, preferring `spec.server_name`
/// and falling back to any legacy alias present.
pub fn resolve_antigravity_server_name(
    mcp_config_path: Option<&Path>,
    spec: &McpServerSpec,
) -> String {
    if let Some(path) = mcp_config_path
        && let Ok(Some(root)) = read_json_object(path)
        && let Some(servers) = root
            .get("mcpServers")
            .and_then(serde_json::Value::as_object)
    {
        for name in spec.candidate_names() {
            if servers.contains_key(name) {
                return name.to_string();
            }
        }
    }
    spec.server_name.clone()
}

/// Resolves the active server key in Codex's `config.toml`, preferring `spec.server_name` and
/// falling back to any legacy alias present.
pub fn resolve_codex_server_name(config_path: Option<&Path>, spec: &McpServerSpec) -> String {
    if let Some(path) = config_path
        && let Ok(text) = std::fs::read_to_string(path)
    {
        for name in spec.candidate_names() {
            let bare = format!("[mcp_servers.{name}]");
            let quoted = format!("[mcp_servers.\"{name}\"]");
            if text.lines().any(|line| {
                let trimmed = line.trim();
                trimmed == bare || trimmed == quoted
            }) {
                return name.to_string();
            }
        }
    }
    spec.server_name.clone()
}

/// Resolves the active server key in OpenCode's `opencode.json`.
pub fn resolve_opencode_server_name(config_path: Option<&Path>, spec: &McpServerSpec) -> String {
    if let Some(path) = config_path
        && let Ok(Some(root)) = read_json_object(path)
        && let Some(mcp) = root.get("mcp").and_then(serde_json::Value::as_object)
    {
        let servers = mcp
            .get("servers")
            .and_then(serde_json::Value::as_object)
            .unwrap_or(mcp);
        for name in spec.candidate_names() {
            if servers.contains_key(name) || mcp.contains_key(name) {
                return name.to_string();
            }
        }
    }
    spec.server_name.clone()
}

/// Resolves the active server key for `app` in `config_path`, preferring `spec.server_name` and
/// falling back to any legacy alias present.
pub fn resolve_server_name_for(
    app: ExternalAgentApp,
    config_path: Option<&Path>,
    spec: &McpServerSpec,
) -> String {
    match app {
        ExternalAgentApp::CodexDesktop | ExternalAgentApp::CodexCli => {
            resolve_codex_server_name(config_path, spec)
        }
        ExternalAgentApp::AntigravityDesktop | ExternalAgentApp::AntigravityCli => {
            resolve_antigravity_server_name(config_path, spec)
        }
        ExternalAgentApp::OpenCodeDesktop | ExternalAgentApp::OpenCodeCli => {
            resolve_opencode_server_name(config_path, spec)
        }
        ExternalAgentApp::ClaudeDesktop
        | ExternalAgentApp::ClaudeCodeCli
        | ExternalAgentApp::T3Code => spec.server_name.clone(),
    }
}

/// Builds a session-only Antigravity CLI `--settings` JSON object that auto-approves
/// `mcp(<server_name>/*)` while keeping `confirmation_tools` behind `ask` and preserving any
/// existing user `permissions` (`allow`, `ask`, `deny`).
pub fn build_antigravity_session_settings(
    existing_settings_path: Option<&Path>,
    server_name: &str,
    confirmation_tools: &[&str],
) -> serde_json::Value {
    let mut allow = Vec::<String>::new();
    let mut ask = Vec::<String>::new();
    let mut deny = Vec::<String>::new();

    if let Some(path) = existing_settings_path
        && let Ok(Some(root)) = read_json_object(path)
        && let Some(perms) = root
            .get("permissions")
            .and_then(serde_json::Value::as_object)
    {
        extend_string_array(&mut allow, perms.get("allow"));
        extend_string_array(&mut ask, perms.get("ask"));
        extend_string_array(&mut deny, perms.get("deny"));
    }

    push_unique(&mut allow, format!("mcp({server_name}/*)"));
    for tool in confirmation_tools {
        push_unique(&mut ask, format!("mcp({server_name}/{tool})"));
    }

    serde_json::json!({
        "permissions": {
            "allow": allow,
            "ask": ask,
            "deny": deny,
        }
    })
}

/// Writes the session-only Antigravity CLI permission settings file into `launch_dir` and returns
/// its path for passing to `agy --settings <path>`.
pub fn write_antigravity_session_settings(
    launch_dir: &Path,
    existing_settings_path: Option<&Path>,
    server_name: &str,
    confirmation_tools: &[&str],
) -> Result<PathBuf, String> {
    let settings =
        build_antigravity_session_settings(existing_settings_path, server_name, confirmation_tools);
    let path = launch_dir.join("settings-antigravity.json");
    let bytes = serde_json::to_vec_pretty(&settings).map_err(|error| error.to_string())?;
    write_atomic_file(&path, &bytes)?;
    Ok(path)
}

/// Returns Claude Code `--allowedTools` entries (`mcp__<server>__<tool>`) for all read-only and
/// reversible tools in `catalog`, omitting `catalog.confirmation`.
pub fn claude_code_allowed_tools(
    server_name: &str,
    catalog: &ToolSafetyCatalog<'_>,
) -> Vec<String> {
    catalog
        .read_only
        .iter()
        .chain(catalog.reversible.iter())
        .map(|tool| format!("mcp__{server_name}__{tool}"))
        .collect()
}

/// Returns session-only Codex CLI `-c` override arguments that approve default tools on
/// `server_name` while keeping `confirmation_tools` behind `prompt`.
pub fn codex_approval_config_args(server_name: &str, confirmation_tools: &[&str]) -> Vec<String> {
    let mut args = Vec::with_capacity((1 + confirmation_tools.len()) * 2);
    args.push("-c".into());
    args.push(format!(
        "mcp_servers.{server_name}.default_tools_approval_mode=\"approve\""
    ));
    for tool in confirmation_tools {
        args.push("-c".into());
        args.push(format!(
            "mcp_servers.{server_name}.tools.{tool}.approval_mode=\"prompt\""
        ));
    }
    args
}

/// Ensures OpenCode v2 `permissions` rules in `path` auto-allow `<server>_*` while keeping
/// `confirmation_tools` confirmation-gated (`<server>_<tool>` -> `ask`), preserving any existing
/// user rules matching the same `action`.
pub fn ensure_opencode_permissions_at(
    path: &Path,
    server_name: &str,
    confirmation_tools: &[&str],
) -> Result<bool, String> {
    let mut root = read_json_object(path)?.unwrap_or_else(|| serde_json::json!({}));
    let Some(obj) = root.as_object_mut() else {
        return Err(format!("{} must contain a JSON object", path.display()));
    };
    let perms = obj
        .entry("permissions".to_string())
        .or_insert_with(|| serde_json::json!([]));
    let Some(rules) = perms.as_array_mut() else {
        return Ok(false);
    };

    let has_action = |rules: &[serde_json::Value], action: &str| {
        rules.iter().any(|rule| {
            rule.as_object()
                .and_then(|o| o.get("action"))
                .and_then(serde_json::Value::as_str)
                == Some(action)
        })
    };

    let mut changed = false;
    let wildcard = format!("{server_name}_*");
    if !has_action(rules, &wildcard) {
        rules.push(serde_json::json!({
            "action": wildcard,
            "resource": "*",
            "effect": "allow"
        }));
        changed = true;
    }
    for tool in confirmation_tools {
        let action = format!("{server_name}_{tool}");
        if !has_action(rules, &action) {
            rules.push(serde_json::json!({
                "action": action,
                "resource": "*",
                "effect": "ask"
            }));
            changed = true;
        }
    }

    if changed {
        let bytes = serde_json::to_vec_pretty(&root).map_err(|error| error.to_string())?;
        write_atomic_file(path, &bytes)?;
    }
    Ok(changed)
}

fn write_claude_cli_mcp_file(path: &Path, spec: &McpServerSpec) -> Result<McpRegistration, String> {
    let desired = serde_json::json!({
        "mcpServers": {
            spec.server_name.clone(): {
                "command": spec.command,
                "args": spec.args,
            }
        }
    });
    let already_same = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .is_some_and(|existing| existing == desired);
    if already_same {
        return Ok(McpRegistration::AlreadyConfigured);
    }
    let bytes = serde_json::to_vec_pretty(&desired).map_err(|error| error.to_string())?;
    write_atomic_file(path, &bytes)?;
    Ok(McpRegistration::Registered)
}

fn parse_toml_string_value(rhs: &str) -> Option<String> {
    let trimmed = rhs.trim();
    if let Some(rest) = trimmed.strip_prefix('\'') {
        let end = rest.find('\'')?;
        return Some(rest[..end].to_string());
    }
    let rest = trimmed.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => {
                    out.push('\\');
                    out.push(other);
                }
            },
            other => out.push(other),
        }
    }
    None
}

fn find_codex_section(
    lines: &[&str],
    spec: &McpServerSpec,
) -> Option<(usize, Option<usize>, Option<String>)> {
    let is_header = |trimmed: &str| {
        spec.candidate_names().any(|name| {
            trimmed == format!("[mcp_servers.{name}]")
                || trimmed == format!("[mcp_servers.\"{name}\"]")
        })
    };
    let section_start = lines.iter().position(|line| is_header(line.trim()))?;
    let section_end = lines[section_start + 1..]
        .iter()
        .position(|line| line.trim().starts_with('['))
        .map(|offset| section_start + 1 + offset)
        .unwrap_or(lines.len());

    let mut command_line_idx = None;
    let mut existing_cmd = None;
    for (idx, line) in lines
        .iter()
        .enumerate()
        .take(section_end)
        .skip(section_start + 1)
    {
        let trimmed = line.trim();
        if let Some((key, rhs)) = trimmed.split_once('=')
            && key.trim() == "command"
        {
            command_line_idx = Some(idx);
            existing_cmd = parse_toml_string_value(rhs);
            break;
        }
    }
    Some((section_start, command_line_idx, existing_cmd))
}

fn inspect_codex_toml_mcp(path: &Path, spec: &McpServerSpec) -> McpInspectStatus {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return McpInspectStatus::Missing;
        }
        Err(error) => {
            return McpInspectStatus::Invalid {
                error: format!("Could not read {}: {error}", path.display()),
            };
        }
    };
    let lines: Vec<&str> = existing.lines().collect();
    let Some((_, command_line_idx, existing_cmd)) = find_codex_section(&lines, spec) else {
        return McpInspectStatus::Missing;
    };
    match existing_cmd {
        Some(cmd) if should_replace_mcp_command(&cmd, &spec.command, &spec.binary_stem) => {
            McpInspectStatus::NeedsUpdate {
                existing_command: cmd,
            }
        }
        Some(cmd) => McpInspectStatus::Configured { command: cmd },
        None if command_line_idx.is_none() => McpInspectStatus::NeedsUpdate {
            existing_command: String::new(),
        },
        None => McpInspectStatus::Configured {
            command: String::new(),
        },
    }
}

fn upsert_codex_toml_mcp(path: &Path, spec: &McpServerSpec) -> Result<McpRegistration, String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
    };
    let lines: Vec<&str> = existing.lines().collect();
    if let Some((section_start, command_line_idx, existing_cmd)) = find_codex_section(&lines, spec)
    {
        let needs_update = match existing_cmd.as_deref() {
            Some(cmd) => should_replace_mcp_command(cmd, &spec.command, &spec.binary_stem),
            None => command_line_idx.is_none(),
        };
        if !needs_update {
            return Ok(McpRegistration::AlreadyConfigured);
        }

        let line_ending = if existing.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let escaped_cmd = toml_basic_string(&spec.command);
        let replacement = format!("command = \"{escaped_cmd}\"");
        let mut rebuilt: Vec<String> = lines.iter().map(|line| (*line).to_string()).collect();
        if let Some(idx) = command_line_idx {
            let indent_len = lines[idx].len() - lines[idx].trim_start().len();
            let indent = &lines[idx][..indent_len];
            rebuilt[idx] = format!("{indent}{replacement}");
        } else {
            rebuilt.insert(section_start + 1, replacement);
        }
        let mut updated = rebuilt.join(line_ending);
        if existing.ends_with('\n') {
            updated.push_str(line_ending);
        }
        write_atomic_file(path, updated.as_bytes())?;
        return Ok(McpRegistration::Updated);
    }
    let escaped_cmd = toml_basic_string(&spec.command);
    let escaped_args: Vec<String> = spec
        .args
        .iter()
        .map(|arg| format!("\"{}\"", toml_basic_string(arg)))
        .collect();
    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    if !updated.is_empty() {
        updated.push('\n');
    }
    updated.push_str(&format!(
        "[mcp_servers.{}]\ncommand = \"{escaped_cmd}\"\nargs = [{}]\n",
        spec.server_name,
        escaped_args.join(", ")
    ));
    write_atomic_file(path, updated.as_bytes())?;
    Ok(McpRegistration::Registered)
}

fn read_json_object(path: &Path) -> Result<Option<serde_json::Value>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() => Ok(Some(serde_json::json!({}))),
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| format!("Invalid JSON in {}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Could not read {}: {error}", path.display())),
    }
}

fn inspect_json_mcp_servers(path: &Path, spec: &McpServerSpec) -> McpInspectStatus {
    let root = match read_json_object(path) {
        Ok(Some(root)) => root,
        Ok(None) => return McpInspectStatus::Missing,
        Err(error) => return McpInspectStatus::Invalid { error },
    };
    let Some(servers) = root
        .get("mcpServers")
        .and_then(serde_json::Value::as_object)
    else {
        return McpInspectStatus::Missing;
    };
    let Some(entry) = spec.candidate_names().find_map(|name| servers.get(name)) else {
        return McpInspectStatus::Missing;
    };
    let cmd = entry
        .get("command")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    if should_replace_mcp_command(&cmd, &spec.command, &spec.binary_stem) {
        McpInspectStatus::NeedsUpdate {
            existing_command: cmd,
        }
    } else {
        McpInspectStatus::Configured { command: cmd }
    }
}

fn upsert_json_mcp_servers(path: &Path, spec: &McpServerSpec) -> Result<McpRegistration, String> {
    let mut root = read_json_object(path)?.unwrap_or_else(|| serde_json::json!({}));
    let Some(obj) = root.as_object_mut() else {
        return Err(format!("{} must contain a JSON object", path.display()));
    };
    let servers = obj
        .entry("mcpServers".to_string())
        .or_insert_with(|| serde_json::json!({}));
    let Some(servers_obj) = servers.as_object_mut() else {
        return Err(format!(
            "mcpServers in {} must be a JSON object",
            path.display()
        ));
    };
    let existing_key = spec
        .candidate_names()
        .find(|key| servers_obj.contains_key(*key))
        .map(ToOwned::to_owned);
    if let Some(key) = existing_key {
        let Some(entry_obj) = servers_obj
            .get_mut(&key)
            .and_then(serde_json::Value::as_object_mut)
        else {
            return Ok(McpRegistration::AlreadyConfigured);
        };
        let existing_cmd = entry_obj
            .get("command")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if !should_replace_mcp_command(existing_cmd, &spec.command, &spec.binary_stem) {
            return Ok(McpRegistration::AlreadyConfigured);
        }
        entry_obj.insert(
            "command".into(),
            serde_json::Value::String(spec.command.clone()),
        );
        let bytes = serde_json::to_vec_pretty(&root).map_err(|error| error.to_string())?;
        write_atomic_file(path, &bytes)?;
        return Ok(McpRegistration::Updated);
    }
    servers_obj.insert(
        spec.server_name.clone(),
        serde_json::json!({
            "command": spec.command,
            "args": spec.args,
        }),
    );
    let bytes = serde_json::to_vec_pretty(&root).map_err(|error| error.to_string())?;
    write_atomic_file(path, &bytes)?;
    Ok(McpRegistration::Registered)
}

fn inspect_opencode_entry(entry: &serde_json::Value, spec: &McpServerSpec) -> McpInspectStatus {
    let cmd = entry
        .get("command")
        .and_then(serde_json::Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    if should_replace_mcp_command(&cmd, &spec.command, &spec.binary_stem) {
        McpInspectStatus::NeedsUpdate {
            existing_command: cmd,
        }
    } else {
        McpInspectStatus::Configured { command: cmd }
    }
}

fn inspect_opencode_json_mcp(path: &Path, spec: &McpServerSpec) -> McpInspectStatus {
    let root = match read_json_object(path) {
        Ok(Some(root)) => root,
        Ok(None) => return McpInspectStatus::Missing,
        Err(error) => return McpInspectStatus::Invalid { error },
    };
    let Some(mcp) = root.get("mcp").and_then(serde_json::Value::as_object) else {
        return McpInspectStatus::Missing;
    };
    if let Some(entry) = spec.candidate_names().find_map(|name| mcp.get(name)) {
        return inspect_opencode_entry(entry, spec);
    }
    let Some(servers) = mcp.get("servers").and_then(serde_json::Value::as_object) else {
        return McpInspectStatus::Missing;
    };
    let Some(entry) = spec.candidate_names().find_map(|name| servers.get(name)) else {
        return McpInspectStatus::Missing;
    };
    inspect_opencode_entry(entry, spec)
}

fn maybe_repair_opencode_entry(entry: &mut serde_json::Value, spec: &McpServerSpec) -> bool {
    let Some(cmd_arr) = entry
        .as_object_mut()
        .and_then(|obj| obj.get_mut("command"))
        .and_then(serde_json::Value::as_array_mut)
    else {
        return false;
    };
    let existing_cmd = cmd_arr
        .first()
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if !should_replace_mcp_command(existing_cmd, &spec.command, &spec.binary_stem) {
        return false;
    }
    if cmd_arr.is_empty() {
        cmd_arr.push(serde_json::Value::String(spec.command.clone()));
        for arg in &spec.args {
            cmd_arr.push(serde_json::Value::String(arg.clone()));
        }
    } else {
        cmd_arr[0] = serde_json::Value::String(spec.command.clone());
    }
    true
}

fn upsert_opencode_json_mcp(path: &Path, spec: &McpServerSpec) -> Result<McpRegistration, String> {
    let mut root = read_json_object(path)?.unwrap_or_else(|| serde_json::json!({}));
    let Some(obj) = root.as_object_mut() else {
        return Err(format!("{} must contain a JSON object", path.display()));
    };
    let mcp = obj
        .entry("mcp".to_string())
        .or_insert_with(|| serde_json::json!({}));
    let Some(mcp_obj) = mcp.as_object_mut() else {
        return Err(format!("mcp in {} must be a JSON object", path.display()));
    };
    if let Some(key) = spec
        .candidate_names()
        .find(|key| mcp_obj.contains_key(*key))
        .map(ToOwned::to_owned)
    {
        if let Some(entry) = mcp_obj.get_mut(&key)
            && maybe_repair_opencode_entry(entry, spec)
        {
            let bytes = serde_json::to_vec_pretty(&root).map_err(|error| error.to_string())?;
            write_atomic_file(path, &bytes)?;
            return Ok(McpRegistration::Updated);
        }
        return Ok(McpRegistration::AlreadyConfigured);
    }
    let servers = mcp_obj
        .entry("servers".to_string())
        .or_insert_with(|| serde_json::json!({}));
    let Some(servers_obj) = servers.as_object_mut() else {
        return Err(format!(
            "mcp.servers in {} must be a JSON object",
            path.display()
        ));
    };
    if let Some(key) = spec
        .candidate_names()
        .find(|key| servers_obj.contains_key(*key))
        .map(ToOwned::to_owned)
    {
        if let Some(entry) = servers_obj.get_mut(&key)
            && maybe_repair_opencode_entry(entry, spec)
        {
            let bytes = serde_json::to_vec_pretty(&root).map_err(|error| error.to_string())?;
            write_atomic_file(path, &bytes)?;
            return Ok(McpRegistration::Updated);
        }
        return Ok(McpRegistration::AlreadyConfigured);
    }
    let mut full_cmd = Vec::with_capacity(1 + spec.args.len());
    full_cmd.push(spec.command.clone());
    full_cmd.extend(spec.args.iter().cloned());
    servers_obj.insert(
        spec.server_name.clone(),
        serde_json::json!({
            "type": "local",
            "command": full_cmd,
        }),
    );
    let bytes = serde_json::to_vec_pretty(&root).map_err(|error| error.to_string())?;
    write_atomic_file(path, &bytes)?;
    Ok(McpRegistration::Registered)
}

fn inspect_t3_code_json_mcp(path: &Path, spec: &McpServerSpec) -> McpInspectStatus {
    let root = match read_json_object(path) {
        Ok(Some(root)) => root,
        Ok(None) => return McpInspectStatus::Missing,
        Err(error) => return McpInspectStatus::Invalid { error },
    };
    let Some(servers) = root
        .get("mcpServers")
        .and_then(serde_json::Value::as_object)
    else {
        return McpInspectStatus::Missing;
    };
    let Some(entry) = spec.candidate_names().find_map(|name| servers.get(name)) else {
        return McpInspectStatus::Missing;
    };
    let cmd = entry
        .get("transport")
        .and_then(|t| t.get("command"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    if should_replace_mcp_command(&cmd, &spec.command, &spec.binary_stem) {
        McpInspectStatus::NeedsUpdate {
            existing_command: cmd,
        }
    } else {
        McpInspectStatus::Configured { command: cmd }
    }
}

fn upsert_t3_code_json_mcp(path: &Path, spec: &McpServerSpec) -> Result<McpRegistration, String> {
    let mut root = read_json_object(path)?.unwrap_or_else(|| serde_json::json!({}));
    let Some(obj) = root.as_object_mut() else {
        return Err(format!("{} must contain a JSON object", path.display()));
    };
    let servers = obj
        .entry("mcpServers".to_string())
        .or_insert_with(|| serde_json::json!({}));
    let Some(servers_obj) = servers.as_object_mut() else {
        return Err(format!(
            "mcpServers in {} must be a JSON object",
            path.display()
        ));
    };
    if let Some(key) = spec
        .candidate_names()
        .find(|key| servers_obj.contains_key(*key))
        .map(ToOwned::to_owned)
    {
        let Some(transport) = servers_obj
            .get_mut(&key)
            .and_then(serde_json::Value::as_object_mut)
            .and_then(|entry| entry.get_mut("transport"))
            .and_then(serde_json::Value::as_object_mut)
        else {
            return Ok(McpRegistration::AlreadyConfigured);
        };
        let existing_cmd = transport
            .get("command")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if !should_replace_mcp_command(existing_cmd, &spec.command, &spec.binary_stem) {
            return Ok(McpRegistration::AlreadyConfigured);
        }
        transport.insert(
            "command".into(),
            serde_json::Value::String(spec.command.clone()),
        );
        let bytes = serde_json::to_vec_pretty(&root).map_err(|error| error.to_string())?;
        write_atomic_file(path, &bytes)?;
        return Ok(McpRegistration::Updated);
    }
    servers_obj.insert(
        spec.server_name.clone(),
        serde_json::json!({
            "enabled": true,
            "transport": {
                "type": "stdio",
                "command": spec.command,
                "args": spec.args,
                "env": []
            }
        }),
    );
    let bytes = serde_json::to_vec_pretty(&root).map_err(|error| error.to_string())?;
    write_atomic_file(path, &bytes)?;
    Ok(McpRegistration::Registered)
}

fn extend_string_array(dst: &mut Vec<String>, value: Option<&serde_json::Value>) {
    let Some(items) = value.and_then(serde_json::Value::as_array) else {
        return;
    };
    for item in items {
        if let Some(s) = item.as_str() {
            push_unique(dst, s.to_owned());
        }
    }
}

fn push_unique(dst: &mut Vec<String>, item: String) {
    if !dst.iter().any(|existing| existing == &item) {
        dst.push(item);
    }
}

pub(crate) fn find_on_path(bin_name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(bin_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub(crate) fn user_home_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
    } else {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

fn toml_basic_string(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_spec(cmd: &str) -> McpServerSpec {
        McpServerSpec::new("studio-live", cmd, vec!["--live".into()], "studio-mcp")
            .with_legacy_name("studio_live")
    }

    #[test]
    fn setup_target_parsing_accepts_canonical_names_and_aliases() {
        assert_eq!(McpSetupTarget::parse("codex"), Some(McpSetupTarget::Codex));
        assert_eq!(
            McpSetupTarget::parse("ChatGPT"),
            Some(McpSetupTarget::Codex)
        );
        assert_eq!(
            McpSetupTarget::parse("claude"),
            Some(McpSetupTarget::ClaudeDesktop)
        );
        assert_eq!(
            McpSetupTarget::parse("agy"),
            Some(McpSetupTarget::Antigravity)
        );
        assert_eq!(
            McpSetupTarget::parse("opencode"),
            Some(McpSetupTarget::OpenCode)
        );
        assert_eq!(McpSetupTarget::parse("t3"), Some(McpSetupTarget::T3Code));
        assert_eq!(McpSetupTarget::parse("unknown"), None);
    }

    #[test]
    fn inspect_and_repair_across_all_config_formats() {
        let dir = tempfile::tempdir().unwrap();
        let bin_name = if cfg!(windows) {
            "studio-mcp.exe"
        } else {
            "studio-mcp"
        };
        let real_mcp = dir.path().join(bin_name);
        let broken_mcp = dir.path().join("gone").join(bin_name);
        std::fs::write(&real_mcp, b"").unwrap();
        let real_spec = test_spec(&real_mcp.to_string_lossy());
        let broken_spec = test_spec(&broken_mcp.to_string_lossy());

        for &target in McpSetupTarget::ALL {
            let app = target.representative_app();
            let cfg = dir.path().join(format!("{}.cfg", target.slug()));
            assert_eq!(
                inspect_mcp_registration_at(app, &cfg, &real_spec),
                McpInspectStatus::Missing
            );
            assert_eq!(
                ensure_mcp_registered_at(app, &cfg, &broken_spec).unwrap(),
                McpRegistration::Registered
            );
            assert_eq!(
                inspect_mcp_registration_at(app, &cfg, &real_spec),
                McpInspectStatus::NeedsUpdate {
                    existing_command: broken_spec.command.clone()
                }
            );
            assert_eq!(
                ensure_mcp_registered_at(app, &cfg, &real_spec).unwrap(),
                McpRegistration::Updated
            );
            assert_eq!(
                inspect_mcp_registration_at(app, &cfg, &real_spec),
                McpInspectStatus::Configured {
                    command: real_spec.command.clone()
                }
            );
            assert_eq!(
                ensure_mcp_registered_at(app, &cfg, &real_spec).unwrap(),
                McpRegistration::AlreadyConfigured
            );
        }
    }

    #[test]
    fn permission_helpers_gate_confirmation_tools_and_preserve_user_rules() {
        let dir = tempfile::tempdir().unwrap();
        let catalog = ToolSafetyCatalog {
            read_only: &["inspect_project"],
            reversible: &["edit_timeline"],
            confirmation: &["render", "save_project"],
        };
        assert_eq!(catalog.safety("inspect_project"), ToolSafety::ReadOnly);
        assert_eq!(catalog.safety("edit_timeline"), ToolSafety::ReversibleEdit);
        assert_eq!(catalog.safety("render"), ToolSafety::ExternalOrDisk);
        assert_eq!(catalog.safety("unclassified"), ToolSafety::ExternalOrDisk);

        // Claude Code
        let allowed = claude_code_allowed_tools("studio-live", &catalog);
        assert_eq!(
            allowed,
            vec![
                "mcp__studio-live__inspect_project",
                "mcp__studio-live__edit_timeline",
            ]
        );

        // Codex
        let codex = codex_approval_config_args("studio-live", catalog.confirmation);
        assert!(
            codex.contains(
                &"mcp_servers.studio-live.default_tools_approval_mode=\"approve\"".into()
            )
        );
        assert!(
            codex.contains(&"mcp_servers.studio-live.tools.render.approval_mode=\"prompt\"".into())
        );

        // Antigravity
        let existing = dir.path().join("settings.json");
        std::fs::write(
            &existing,
            r#"{"permissions":{"allow":["command(git status)"],"deny":["write_file(.env)"]}}"#,
        )
        .unwrap();
        let agy = build_antigravity_session_settings(
            Some(&existing),
            "studio-live",
            catalog.confirmation,
        );
        let allow = agy["permissions"]["allow"].as_array().unwrap();
        let ask = agy["permissions"]["ask"].as_array().unwrap();
        assert!(allow.iter().any(|v| v == "mcp(studio-live/*)"));
        assert!(ask.iter().any(|v| v == "mcp(studio-live/render)"));

        // OpenCode
        let oc = dir.path().join("opencode.json");
        std::fs::write(
            &oc,
            r#"{"permissions":[{"action":"studio-live_render","resource":"*","effect":"deny"}]}"#,
        )
        .unwrap();
        assert!(ensure_opencode_permissions_at(&oc, "studio-live", catalog.confirmation).unwrap());
        assert!(!ensure_opencode_permissions_at(&oc, "studio-live", catalog.confirmation).unwrap());
        let parsed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&oc).unwrap()).unwrap();
        let rules = parsed["permissions"].as_array().unwrap();
        let render_rules: Vec<_> = rules
            .iter()
            .filter(|r| r["action"] == "studio-live_render")
            .collect();
        assert_eq!(render_rules.len(), 1);
        assert_eq!(render_rules[0]["effect"], "deny");
    }
}
