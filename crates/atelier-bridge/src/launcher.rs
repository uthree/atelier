//! Launch external coding agents (desktop GUI apps or terminal CLIs) bound to a live bridge.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::mcp_setup::{
    ExternalAgentApp, ToolSafetyCatalog, claude_code_allowed_tools, codex_approval_config_args,
    find_on_path, user_home_dir,
};
use crate::wire::write_atomic_file;

/// Reasoning effort preference mapped onto each external CLI's native effort flag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningEffort {
    /// Leave the CLI's own configured default untouched.
    #[default]
    Default,
    /// Disable extended thinking where supported.
    None,
    /// Minimal reasoning effort (Codex).
    Minimal,
    /// Low reasoning effort.
    Low,
    /// Medium reasoning effort.
    Medium,
    /// High reasoning effort.
    High,
    /// Extra-high reasoning effort.
    Xhigh,
    /// Maximum reasoning effort (Claude Code / Antigravity).
    Max,
}

impl ReasoningEffort {
    /// Wire/CLI string representation for non-default levels.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::None => "none",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

/// Optional user-configured CLI executable path overrides.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConfiguredCliPaths<'a> {
    pub codex: &'a str,
    pub claude: &'a str,
    pub antigravity: &'a str,
    pub opencode: &'a str,
    pub t3: &'a str,
}

/// Pure, testable launch plan produced for one external coding agent (GUI or CLI).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchPlan {
    /// Open a custom URI scheme (`codex://...`, `claude://...`, `antigravity://...`, `opencode://...`).
    OpenUrl {
        /// Deep-link URL to hand to the OS.
        url: String,
        /// Handoff prompt copied to clipboard as a backup.
        clipboard_prompt: String,
    },
    /// Open a workspace and start a new thread in T3 Code via its `t3` CLI.
    LaunchT3Code {
        /// Path to the `t3` CLI launcher (`t3.cmd` / `t3.exe` / `t3`).
        program: PathBuf,
        /// Workspace directory to register and open as a T3 Code project.
        workspace_dir: PathBuf,
        /// Sanitized project title used when registering a new T3 Code project.
        project_title: String,
        /// Handoff prompt fed via stdin to `t3 thread start` and copied to clipboard as backup.
        clipboard_prompt: String,
    },
    /// Open a fresh OS terminal window in `workspace_dir` and start an interactive CLI session.
    SpawnTerminal {
        /// Stable filename slug (`codex`, `claude`, `antigravity`, `opencode`).
        slug: &'static str,
        /// CLI executable path.
        program: PathBuf,
        /// Arguments placed before the initial interactive prompt argument.
        args_before_prompt: Vec<String>,
        /// Working directory for the terminal session.
        workspace_dir: PathBuf,
        /// Handoff prompt passed to the CLI and copied to clipboard as backup.
        clipboard_prompt: String,
    },
}

impl LaunchPlan {
    /// Returns the handoff prompt carried by this plan (for copying to clipboard as backup).
    pub fn clipboard_prompt(&self) -> &str {
        match self {
            Self::OpenUrl {
                clipboard_prompt, ..
            }
            | Self::LaunchT3Code {
                clipboard_prompt, ..
            }
            | Self::SpawnTerminal {
                clipboard_prompt, ..
            } => clipboard_prompt,
        }
    }

    /// Executes this launch plan on the host OS, storing generated CLI launcher scripts in `launch_dir`.
    pub fn execute(&self, launch_dir: &Path) -> Result<(), String> {
        match self {
            Self::OpenUrl { url, .. } => open_url(url),
            Self::LaunchT3Code {
                program,
                workspace_dir,
                project_title,
                clipboard_prompt,
            } => spawn_t3_code_thread(
                program.clone(),
                workspace_dir.clone(),
                project_title.clone(),
                clipboard_prompt.clone(),
            ),
            Self::SpawnTerminal {
                slug,
                program,
                args_before_prompt,
                workspace_dir,
                clipboard_prompt,
            } => {
                let script = prepare_cli_launcher_files(
                    launch_dir,
                    slug,
                    workspace_dir,
                    program,
                    args_before_prompt,
                    clipboard_prompt,
                )?;
                spawn_terminal_script(workspace_dir, &script)
            }
        }
    }
}

/// Non-interactive CLI launch specification for an autonomous subagent (for example, inside an
/// embedded PTY or background worker).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubagentPlan {
    /// Executable path for the chosen CLI agent.
    pub program: PathBuf,
    /// Full argument list including the trailing prompt.
    pub args: Vec<String>,
}

/// Options for building an interactive [`LaunchPlan`].
#[derive(Clone, Copy, Debug)]
pub struct InteractiveLaunchOptions<'a> {
    /// MCP server name registered in the target agent (for example `"auris-live"`).
    pub server_name: &'a str,
    /// Path to Claude Code's `--mcp-config` file, when launching Claude Code.
    pub claude_mcp_config: Option<&'a Path>,
    /// Path to Antigravity's session-scoped `--settings` file, when launching Antigravity.
    pub antigravity_settings: Option<&'a Path>,
    /// Safety catalog used to build auto-approval flags for reversible tools.
    pub safety_catalog: ToolSafetyCatalog<'a>,
    /// Requested reasoning effort.
    pub effort: ReasoningEffort,
    /// Optional window title suffix stripped for T3 Code project titles (for example `"— Auris Studio"`).
    pub window_title_suffix: Option<&'a str>,
}

/// Options for building a non-interactive [`SubagentPlan`].
#[derive(Clone, Copy, Debug)]
pub struct SubagentLaunchOptions<'a> {
    /// MCP server name registered in the target agent.
    pub server_name: &'a str,
    /// Path to Claude Code's `--mcp-config` file, when launching Claude Code.
    pub claude_mcp_config: Option<&'a Path>,
    /// Path to Antigravity's session-scoped `--settings` file, when launching Antigravity.
    pub antigravity_settings: Option<&'a Path>,
    /// Safety catalog used to build auto-approval flags for reversible tools.
    pub safety_catalog: ToolSafetyCatalog<'a>,
    /// Requested reasoning effort.
    pub effort: ReasoningEffort,
    /// Environment variable name pinning Codex MCP calls to a specific window/target ID
    /// (for example `"AURIS_LIVE_DEFAULT_WINDOW"`).
    pub target_env_var: Option<&'a str>,
}

/// Effort choices exposed for each CLI coding agent.
pub fn cli_effort_choices(app: ExternalAgentApp) -> &'static [ReasoningEffort] {
    match app {
        ExternalAgentApp::AntigravityCli => &[
            ReasoningEffort::Default,
            ReasoningEffort::None,
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::Xhigh,
            ReasoningEffort::Max,
        ],
        ExternalAgentApp::ClaudeCodeCli => &[
            ReasoningEffort::Default,
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::Xhigh,
            ReasoningEffort::Max,
        ],
        ExternalAgentApp::CodexCli => &[
            ReasoningEffort::Default,
            ReasoningEffort::None,
            ReasoningEffort::Minimal,
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::Xhigh,
        ],
        _ => &[],
    }
}

/// Maps a saved [`ReasoningEffort`] to the nearest level supported by `app`.
pub fn effective_cli_effort(app: ExternalAgentApp, effort: ReasoningEffort) -> ReasoningEffort {
    match app {
        ExternalAgentApp::AntigravityCli => match effort {
            ReasoningEffort::Minimal => ReasoningEffort::Low,
            other => other,
        },
        ExternalAgentApp::ClaudeCodeCli => match effort {
            ReasoningEffort::None | ReasoningEffort::Minimal => ReasoningEffort::Low,
            other => other,
        },
        ExternalAgentApp::CodexCli => match effort {
            ReasoningEffort::Max => ReasoningEffort::Xhigh,
            other => other,
        },
        _ => ReasoningEffort::Default,
    }
}

/// Returns the CLI flags requesting `effort` for `app`, or empty when `Default` / unsupported.
pub fn cli_effort_args(app: ExternalAgentApp, effort: ReasoningEffort) -> Vec<String> {
    let effective = effective_cli_effort(app, effort);
    if effective == ReasoningEffort::Default {
        return Vec::new();
    }
    let level = effective.as_str();
    match app {
        ExternalAgentApp::AntigravityCli | ExternalAgentApp::ClaudeCodeCli => {
            vec!["--effort".into(), level.into()]
        }
        ExternalAgentApp::CodexCli => {
            vec!["-c".into(), format!("model_reasoning_effort=\"{level}\"")]
        }
        _ => Vec::new(),
    }
}

/// Builds an interactive [`LaunchPlan`] for `app`.
#[allow(clippy::too_many_arguments)]
pub fn build_launch_plan(
    app: ExternalAgentApp,
    workspace_dir: &Path,
    has_saved_project: bool,
    window_title: &str,
    prompt: String,
    paths: ConfiguredCliPaths<'_>,
    options: InteractiveLaunchOptions<'_>,
) -> Result<LaunchPlan, String> {
    match app {
        ExternalAgentApp::CodexDesktop => {
            let url = format!("codex://new?prompt={}", encode_query_component(&prompt));
            Ok(LaunchPlan::OpenUrl {
                url,
                clipboard_prompt: prompt,
            })
        }
        ExternalAgentApp::ClaudeDesktop => {
            let url = if has_saved_project {
                format!(
                    "claude://code/new?q={}&folder={}",
                    encode_query_component(&prompt),
                    encode_query_component(&workspace_dir.to_string_lossy())
                )
            } else {
                format!(
                    "claude://claude.ai/new?q={}",
                    encode_query_component(&prompt)
                )
            };
            Ok(LaunchPlan::OpenUrl {
                url,
                clipboard_prompt: prompt,
            })
        }
        ExternalAgentApp::AntigravityDesktop => {
            let url = format!(
                "antigravity://open?prompt={}",
                encode_query_component(&prompt)
            );
            Ok(LaunchPlan::OpenUrl {
                url,
                clipboard_prompt: prompt,
            })
        }
        ExternalAgentApp::OpenCodeDesktop => {
            let url = format!(
                "opencode://open-project?directory={}",
                encode_query_component(&workspace_dir.to_string_lossy())
            );
            Ok(LaunchPlan::OpenUrl {
                url,
                clipboard_prompt: prompt,
            })
        }
        ExternalAgentApp::T3Code => {
            let program = find_t3_cli(paths.t3)?;
            let project_title =
                sanitize_t3_project_title(window_title, options.window_title_suffix);
            Ok(LaunchPlan::LaunchT3Code {
                program,
                workspace_dir: workspace_dir.to_path_buf(),
                project_title,
                clipboard_prompt: prompt,
            })
        }
        ExternalAgentApp::CodexCli => {
            let program = find_codex_launcher(paths.codex)?;
            let mut args_before_prompt = codex_approval_config_args(
                options.server_name,
                options.safety_catalog.confirmation,
            );
            args_before_prompt.extend(cli_effort_args(app, options.effort));
            Ok(LaunchPlan::SpawnTerminal {
                slug: "codex",
                program,
                args_before_prompt,
                workspace_dir: workspace_dir.to_path_buf(),
                clipboard_prompt: prompt,
            })
        }
        ExternalAgentApp::ClaudeCodeCli => {
            let program = find_claude_cli(paths.claude)?;
            let mut args_before_prompt = Vec::new();
            if let Some(mcp_cfg) = options.claude_mcp_config {
                args_before_prompt.push("--mcp-config".into());
                args_before_prompt.push(mcp_cfg.to_string_lossy().into_owned());
            }
            args_before_prompt.extend(cli_effort_args(app, options.effort));
            let allowed = claude_code_allowed_tools(options.server_name, &options.safety_catalog);
            if !allowed.is_empty() {
                args_before_prompt.push("--allowedTools".into());
                args_before_prompt.push(allowed.join(","));
                args_before_prompt.push("--".into());
            }
            Ok(LaunchPlan::SpawnTerminal {
                slug: "claude",
                program,
                args_before_prompt,
                workspace_dir: workspace_dir.to_path_buf(),
                clipboard_prompt: prompt,
            })
        }
        ExternalAgentApp::AntigravityCli => {
            let program = find_antigravity_cli(paths.antigravity)?;
            let mut args_before_prompt = Vec::new();
            if let Some(settings_path) = options.antigravity_settings {
                args_before_prompt.push("--settings".into());
                args_before_prompt.push(settings_path.to_string_lossy().into_owned());
            }
            args_before_prompt.extend(cli_effort_args(app, options.effort));
            args_before_prompt.push("-i".into());
            Ok(LaunchPlan::SpawnTerminal {
                slug: "antigravity",
                program,
                args_before_prompt,
                workspace_dir: workspace_dir.to_path_buf(),
                clipboard_prompt: prompt,
            })
        }
        ExternalAgentApp::OpenCodeCli => {
            let program = find_opencode_cli(paths.opencode)?;
            Ok(LaunchPlan::SpawnTerminal {
                slug: "opencode",
                program,
                args_before_prompt: vec!["--prompt".into()],
                workspace_dir: workspace_dir.to_path_buf(),
                clipboard_prompt: prompt,
            })
        }
    }
}

/// Builds a non-interactive [`SubagentPlan`] for running an autonomous CLI agent task pinned to
/// `target_id`.
pub fn build_subagent_plan(
    app: ExternalAgentApp,
    paths: ConfiguredCliPaths<'_>,
    options: SubagentLaunchOptions<'_>,
    target_id: Option<&str>,
    prompt: String,
) -> Result<SubagentPlan, String> {
    let program = match app {
        ExternalAgentApp::AntigravityCli => find_antigravity_cli(paths.antigravity)?,
        ExternalAgentApp::ClaudeCodeCli => find_claude_cli(paths.claude)?,
        ExternalAgentApp::CodexCli => find_codex_launcher(paths.codex)?,
        ExternalAgentApp::OpenCodeCli => find_opencode_cli(paths.opencode)?,
        other => return Err(format!("{} is not a CLI agent", other.display_name())),
    };
    let args = build_subagent_args(app, options, target_id, prompt)?;
    Ok(SubagentPlan { program, args })
}

/// Pure argument builder for [`build_subagent_plan`].
pub fn build_subagent_args(
    app: ExternalAgentApp,
    options: SubagentLaunchOptions<'_>,
    target_id: Option<&str>,
    prompt: String,
) -> Result<Vec<String>, String> {
    match app {
        ExternalAgentApp::AntigravityCli => {
            let mut args = vec!["--no-server".to_string()];
            if let Some(settings_path) = options.antigravity_settings {
                args.push("--settings".into());
                args.push(settings_path.to_string_lossy().into_owned());
            }
            args.extend(cli_effort_args(app, options.effort));
            args.push("-p".into());
            args.push(prompt);
            Ok(args)
        }
        ExternalAgentApp::ClaudeCodeCli => {
            let mut args = vec!["-p".to_string(), "--no-session-persistence".to_string()];
            if let Some(mcp_cfg) = options.claude_mcp_config {
                args.push("--mcp-config".into());
                args.push(mcp_cfg.to_string_lossy().into_owned());
            }
            args.extend(cli_effort_args(app, options.effort));
            let allowed = claude_code_allowed_tools(options.server_name, &options.safety_catalog);
            if !allowed.is_empty() {
                args.push("--allowedTools".into());
                args.push(allowed.join(","));
                args.push("--".into());
            }
            args.push(prompt);
            Ok(args)
        }
        ExternalAgentApp::CodexCli => {
            let mut args = vec![
                "exec".to_string(),
                "--skip-git-repo-check".to_string(),
                "--ephemeral".to_string(),
                "--color".to_string(),
                "always".to_string(),
            ];
            if let (Some(env_var), Some(target)) = (options.target_env_var, target_id) {
                let quoted_target = target.replace('\\', "\\\\").replace('"', "\\\"");
                args.push("-c".to_string());
                args.push(format!(
                    "mcp_servers.{}.env.{env_var}=\"{quoted_target}\"",
                    options.server_name
                ));
            }
            args.extend(codex_approval_config_args(
                options.server_name,
                options.safety_catalog.confirmation,
            ));
            args.extend(cli_effort_args(app, options.effort));
            args.push(prompt);
            Ok(args)
        }
        ExternalAgentApp::OpenCodeCli => {
            Ok(vec!["run".to_string(), "--archived".to_string(), prompt])
        }
        other => Err(format!("{} is not a CLI agent", other.display_name())),
    }
}

/// Renders a PowerShell launcher script that reads `prompt_file` as UTF-8 and runs `program`.
pub fn render_powershell_script(
    workspace_dir: &Path,
    prompt_file: &Path,
    program: &Path,
    args_before_prompt: &[String],
) -> String {
    let ps_quote = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let mut call_args = String::new();
    for arg in args_before_prompt {
        call_args.push(' ');
        call_args.push_str(&ps_quote(arg));
    }
    format!(
        "[Console]::InputEncoding = [System.Text.UTF8Encoding]::new($false)\r\n\
         [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)\r\n\
         Set-Location -LiteralPath {}\r\n\
         $prompt = [System.IO.File]::ReadAllText({}, [System.Text.UTF8Encoding]::new($false))\r\n\
         & {}{} $prompt\r\n",
        ps_quote(&workspace_dir.to_string_lossy()),
        ps_quote(&prompt_file.to_string_lossy()),
        ps_quote(&program.to_string_lossy()),
        call_args,
    )
}

/// Renders a POSIX shell launcher script (`.command` on macOS, `.sh` on Linux).
pub fn render_posix_script(
    workspace_dir: &Path,
    prompt_file: &Path,
    program: &Path,
    args_before_prompt: &[String],
) -> String {
    let sh_quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let mut call_args = String::new();
    for arg in args_before_prompt {
        call_args.push(' ');
        call_args.push_str(&sh_quote(arg));
    }
    format!(
        "#!/bin/sh\n\
         cd {} || exit 1\n\
         prompt=\"$(cat {})\"\n\
         exec {}{} \"$prompt\"\n",
        sh_quote(&workspace_dir.to_string_lossy()),
        sh_quote(&prompt_file.to_string_lossy()),
        sh_quote(&program.to_string_lossy()),
        call_args,
    )
}

/// Writes the UTF-8 prompt file and platform launcher script under `launch_dir`.
pub fn prepare_cli_launcher_files(
    launch_dir: &Path,
    slug: &str,
    workspace_dir: &Path,
    program: &Path,
    args_before_prompt: &[String],
    prompt: &str,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(launch_dir)
        .map_err(|error| format!("Could not create {}: {error}", launch_dir.display()))?;
    let prompt_file = launch_dir.join(format!("prompt-{slug}.txt"));
    write_atomic_file(&prompt_file, prompt.as_bytes())?;

    if cfg!(windows) {
        let script_path = launch_dir.join(format!("launch-{slug}.ps1"));
        let script =
            render_powershell_script(workspace_dir, &prompt_file, program, args_before_prompt);
        // UTF-8 with BOM ensures Windows PowerShell 5.1 parses non-ASCII paths cleanly.
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(script.as_bytes());
        write_atomic_file(&script_path, &bytes)?;
        Ok(script_path)
    } else {
        let ext = if cfg!(target_os = "macos") {
            "command"
        } else {
            "sh"
        };
        let script_path = launch_dir.join(format!("launch-{slug}.{ext}"));
        let script = render_posix_script(workspace_dir, &prompt_file, program, args_before_prompt);
        write_atomic_file(&script_path, script.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o700));
        }
        Ok(script_path)
    }
}

/// Opens a custom URI scheme or web URL with the host operating system's default handler.
pub fn open_url(url: &str) -> Result<(), String> {
    if cfg!(windows) {
        let mut cmd = std::process::Command::new("explorer.exe");
        cmd.arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        cmd.spawn()
            .map(|_| ())
            .map_err(|error| format!("explorer.exe ({error})"))
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("open ({error})"))
    } else {
        std::process::Command::new("xdg-open")
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("xdg-open ({error})"))
    }
}

/// Spawns a fresh OS terminal window running `script_path` in `workspace_dir`.
pub fn spawn_terminal_script(workspace_dir: &Path, script_path: &Path) -> Result<(), String> {
    if cfg!(windows) {
        let shell = find_on_path("pwsh.exe")
            .or_else(|| find_on_path("powershell.exe"))
            .unwrap_or_else(|| PathBuf::from("powershell.exe"));
        if let Some(wt) = find_on_path("wt.exe") {
            let mut cmd = std::process::Command::new(&wt);
            cmd.arg("-d")
                .arg(workspace_dir)
                .arg(&shell)
                .arg("-NoExit")
                .arg("-ExecutionPolicy")
                .arg("Bypass")
                .arg("-File")
                .arg(script_path)
                .env_remove("ELECTRON_RUN_AS_NODE")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            return cmd
                .spawn()
                .map(|_| ())
                .map_err(|error| format!("{} ({error})", wt.display()));
        }
        let mut cmd = std::process::Command::new(&shell);
        cmd.arg("-NoExit")
            .arg("-ExecutionPolicy")
            .arg("Bypass")
            .arg("-File")
            .arg(script_path)
            .env_remove("ELECTRON_RUN_AS_NODE")
            .current_dir(workspace_dir);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            cmd.creation_flags(CREATE_NEW_CONSOLE);
        }
        return cmd
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("{} ({error})", shell.display()));
    }

    if cfg!(target_os = "macos") {
        return std::process::Command::new("open")
            .arg("-a")
            .arg("Terminal")
            .arg(script_path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("open -a Terminal ({error})"));
    }

    for (term, flag) in [
        ("x-terminal-emulator", "-e"),
        ("gnome-terminal", "--"),
        ("konsole", "-e"),
        ("alacritty", "-e"),
        ("kitty", "--"),
        ("xterm", "-e"),
    ] {
        if let Some(bin) = find_on_path(term) {
            return std::process::Command::new(&bin)
                .arg(flag)
                .arg(script_path)
                .current_dir(workspace_dir)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map(|_| ())
                .map_err(|error| format!("{} ({error})", bin.display()));
        }
    }
    Err("Could not find a terminal emulator to launch the external CLI".into())
}

/// Runs `t3 project add` → `t3 app` → `t3 thread start --generate-title <dir> -` on a background
/// thread so the caller's UI never blocks while T3 Code boots.
pub fn spawn_t3_code_thread(
    program: PathBuf,
    workspace_dir: PathBuf,
    project_title: String,
    prompt: String,
) -> Result<(), String> {
    std::thread::Builder::new()
        .name("atelier-t3-launch".into())
        .spawn(move || {
            use std::io::Write;

            let mut add = std::process::Command::new(&program);
            add.arg("project").arg("add");
            if !project_title.is_empty() {
                add.arg("--title").arg(&project_title);
            }
            add.arg(&workspace_dir);
            configure_hidden_command(&mut add);
            let _ = add.output();

            let mut app = std::process::Command::new(&program);
            app.arg("app").arg(&workspace_dir);
            configure_hidden_command(&mut app);
            let _ = app.output();

            for attempt in 0..8 {
                let mut start = std::process::Command::new(&program);
                start
                    .arg("thread")
                    .arg("start")
                    .arg("--generate-title")
                    .arg(&workspace_dir)
                    .arg("-");
                configure_hidden_command(&mut start);
                start.stdin(std::process::Stdio::piped());
                if let Ok(mut child) = start.spawn() {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(prompt.as_bytes());
                    }
                    if matches!(child.wait_with_output(), Ok(output) if output.status.success()) {
                        return;
                    }
                }
                if attempt < 7 {
                    std::thread::sleep(std::time::Duration::from_millis(600));
                }
            }
        })
        .map(|_| ())
        .map_err(|error| format!("Could not start T3 Code launcher thread ({error})"))
}

fn configure_hidden_command(cmd: &mut std::process::Command) {
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

/// Strips an optional application window suffix (such as `"— Auris Studio"`) and shell-hostile
/// characters before passing a title to `t3 project add --title`.
pub fn sanitize_t3_project_title(window_title: &str, suffix: Option<&str>) -> String {
    let trimmed = window_title.trim();
    let stripped = match suffix {
        Some(sfx) if !sfx.is_empty() => trimmed.strip_suffix(sfx).unwrap_or(trimmed),
        _ => trimmed,
    };
    stripped
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '&' | '|' | '<' | '>' | '^' | '%'))
        .collect::<String>()
        .trim()
        .to_string()
}

/// RFC 3986 percent-encoding (`%20` for spaces rather than `+`).
pub fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for &byte in input.as_bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Locates the `codex` CLI executable, honoring an explicit `configured` path override.
pub fn find_codex_launcher(configured: &str) -> Result<PathBuf, String> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "Configured Codex path '{}' does not exist",
            path.display()
        ));
    }
    let bin_name = if cfg!(windows) { "codex.exe" } else { "codex" };
    if let Some(found) = find_on_path(bin_name) {
        return Ok(found);
    }
    if cfg!(windows)
        && let Some(local) = std::env::var_os("LOCALAPPDATA")
    {
        let candidate = PathBuf::from(local)
            .join("Programs")
            .join("OpenAI")
            .join("Codex")
            .join("bin")
            .join("codex.exe");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if cfg!(target_os = "macos") {
        for candidate in [
            PathBuf::from("/opt/homebrew/bin/codex"),
            PathBuf::from("/usr/local/bin/codex"),
        ] {
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("Could not find `codex` CLI. Install Codex or configure its executable path.".into())
}

/// Locates the `claude` CLI executable, honoring an explicit `configured` path override.
pub fn find_claude_cli(configured: &str) -> Result<PathBuf, String> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "Configured Claude Code path '{}' does not exist",
            path.display()
        ));
    }
    let bin_name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    if let Some(found) = find_on_path(bin_name) {
        return Ok(found);
    }
    if let Some(home) = user_home_dir() {
        let candidate = home.join(".local").join("bin").join(bin_name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if cfg!(target_os = "macos") {
        for candidate in [
            PathBuf::from("/opt/homebrew/bin/claude"),
            PathBuf::from("/usr/local/bin/claude"),
        ] {
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("Could not find `claude` CLI. Install Claude Code or configure its executable path.".into())
}

/// Locates the `agy` CLI executable, honoring an explicit `configured` path override.
pub fn find_antigravity_cli(configured: &str) -> Result<PathBuf, String> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "Configured Antigravity CLI path '{}' does not exist",
            path.display()
        ));
    }
    let bin_name = if cfg!(windows) { "agy.exe" } else { "agy" };
    if let Some(found) = find_on_path(bin_name) {
        return Ok(found);
    }
    if cfg!(windows)
        && let Some(local) = std::env::var_os("LOCALAPPDATA")
    {
        let candidate = PathBuf::from(local).join("agy").join("bin").join("agy.exe");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Some(home) = user_home_dir() {
        let candidate = home.join(".local").join("bin").join(bin_name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if cfg!(target_os = "macos") {
        for candidate in [
            PathBuf::from("/opt/homebrew/bin/agy"),
            PathBuf::from("/usr/local/bin/agy"),
        ] {
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(
        "Could not find `agy` CLI. Install Antigravity CLI or configure its executable path."
            .into(),
    )
}

/// Locates the `opencode` CLI executable, honoring an explicit `configured` path override.
pub fn find_opencode_cli(configured: &str) -> Result<PathBuf, String> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "Configured OpenCode CLI path '{}' does not exist",
            path.display()
        ));
    }
    let bin_name = if cfg!(windows) {
        "opencode.exe"
    } else {
        "opencode"
    };
    if let Some(found) = find_on_path(bin_name) {
        return Ok(found);
    }
    if cfg!(windows)
        && let Some(local) = std::env::var_os("LOCALAPPDATA")
    {
        let desktop_cli = PathBuf::from(local)
            .join("Programs")
            .join("ai.opencode.desktop")
            .join("opencode-cli.exe");
        if desktop_cli.is_file() {
            return Ok(desktop_cli);
        }
    }
    if let Some(home) = user_home_dir() {
        for candidate in [
            home.join(".opencode").join("bin").join(bin_name),
            home.join(".local").join("bin").join(bin_name),
        ] {
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    if cfg!(target_os = "macos") {
        for candidate in [
            PathBuf::from("/opt/homebrew/bin/opencode"),
            PathBuf::from("/usr/local/bin/opencode"),
        ] {
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("Could not find `opencode` CLI. Install OpenCode or configure its executable path.".into())
}

/// Locates the `t3` CLI executable, honoring `configured` and `T3CODE_CLI_PATH`.
pub fn find_t3_cli(configured: &str) -> Result<PathBuf, String> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let path = PathBuf::from(configured);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "Configured T3 Code CLI path '{}' does not exist",
            path.display()
        ));
    }
    if let Some(env_cli) = std::env::var_os("T3CODE_CLI_PATH") {
        let candidate = PathBuf::from(env_cli);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    let bin_names: &[&str] = if cfg!(windows) {
        &["t3.cmd", "t3.exe"]
    } else {
        &["t3"]
    };
    for bin_name in bin_names {
        if let Some(found) = find_on_path(bin_name) {
            return Ok(found);
        }
    }
    if let Some(t3_home) = std::env::var_os("T3CODE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
    {
        for bin_name in bin_names {
            let candidate = t3_home.join("bin").join(bin_name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    if let Some(home) = user_home_dir() {
        for bin_name in bin_names {
            let candidate = home.join(".t3").join("bin").join(bin_name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(
        "Could not find `t3` CLI. Install T3 Code and open it once to install the `t3` command."
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_encoding_and_t3_title_sanitization() {
        assert_eq!(
            encode_query_component("a b/日本語"),
            "a%20b%2F%E6%97%A5%E6%9C%AC%E8%AA%9E"
        );
        assert_eq!(
            sanitize_t3_project_title("My Song & Mix — Auris Studio", Some("— Auris Studio")),
            "My Song  Mix"
        );
    }

    #[test]
    fn desktop_launch_plans_build_expected_uris() {
        let workspace = Path::new("/tmp/project");
        let opts = InteractiveLaunchOptions {
            server_name: "studio-live",
            claude_mcp_config: None,
            antigravity_settings: None,
            safety_catalog: ToolSafetyCatalog::default(),
            effort: ReasoningEffort::Default,
            window_title_suffix: None,
        };
        let plan = build_launch_plan(
            ExternalAgentApp::ClaudeDesktop,
            workspace,
            true,
            "Demo",
            "Hello world".into(),
            ConfiguredCliPaths::default(),
            opts,
        )
        .unwrap();
        assert_eq!(
            plan,
            LaunchPlan::OpenUrl {
                url: "claude://code/new?q=Hello%20world&folder=%2Ftmp%2Fproject".into(),
                clipboard_prompt: "Hello world".into(),
            }
        );

        let unsaved = build_launch_plan(
            ExternalAgentApp::ClaudeDesktop,
            workspace,
            false,
            "Demo",
            "Hello".into(),
            ConfiguredCliPaths::default(),
            opts,
        )
        .unwrap();
        assert_eq!(
            unsaved,
            LaunchPlan::OpenUrl {
                url: "claude://claude.ai/new?q=Hello".into(),
                clipboard_prompt: "Hello".into(),
            }
        );
    }

    #[test]
    fn subagent_args_pin_codex_target_and_gate_confirmation_tools() {
        let catalog = ToolSafetyCatalog {
            read_only: &["inspect"],
            reversible: &["edit"],
            confirmation: &["export"],
        };
        let args = build_subagent_args(
            ExternalAgentApp::CodexCli,
            SubagentLaunchOptions {
                server_name: "studio-live",
                claude_mcp_config: None,
                antigravity_settings: None,
                safety_catalog: catalog,
                effort: ReasoningEffort::High,
                target_env_var: Some("STUDIO_DEFAULT_WINDOW"),
            },
            Some("workshop-c1"),
            "Compose intro".into(),
        )
        .unwrap();
        assert!(args.contains(&"exec".into()));
        assert!(
            args.contains(
                &"mcp_servers.studio-live.env.STUDIO_DEFAULT_WINDOW=\"workshop-c1\"".into()
            )
        );
        assert!(args.contains(&"model_reasoning_effort=\"high\"".into()));
        assert_eq!(args.last().unwrap(), "Compose intro");
    }

    #[test]
    fn launcher_scripts_escape_single_quotes_and_write_files() {
        let dir = tempfile::tempdir().unwrap();
        let script = prepare_cli_launcher_files(
            dir.path(),
            "codex",
            Path::new("/tmp/my'project"),
            Path::new("/usr/bin/codex"),
            &["-c".into(), "foo=\"bar\"".into()],
            "Hello!",
        )
        .unwrap();
        assert!(script.is_file());
        assert!(dir.path().join("prompt-codex.txt").is_file());
    }
}
