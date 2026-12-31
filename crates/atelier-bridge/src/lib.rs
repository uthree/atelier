//! Loopback MCP live bridge, external client presence tracking, and coding-agent setup/launching.
//!
//! `atelier-bridge` carries no UI or async-runtime dependency so desktop applications (GPUI,
//! Tauri, etc.), headless MCP binaries, and CLI setup commands can share one contract.

pub mod launcher;
pub mod mcp_setup;
pub mod presence;
pub mod wire;

pub use launcher::{
    CliPaths, ConfiguredCliPaths, InteractiveLaunchOptions, LaunchPlan, LaunchRequest,
    PreparedLaunch, ReasoningEffort, SubagentLaunchOptions, SubagentPlan, SubagentRequest,
    build_launch_plan, build_subagent_args, build_subagent_plan, cli_effort_args,
    cli_effort_choices, effective_cli_effort, encode_query_component, find_antigravity_cli,
    find_claude_cli, find_cli_for, find_codex_launcher, find_opencode_cli, find_t3_cli,
    is_cli_available, open_url, prepare_cli_launcher_files, prepare_interactive_launch,
    prepare_subagent_launch, render_posix_script, render_powershell_script,
    sanitize_t3_project_title, spawn_t3_code_thread, spawn_terminal_script,
};
pub use mcp_setup::{
    AgentVendor, CLI_PATH_SPECS, CliPathSpec, ExternalAgentApp, McpInspectStatus, McpRegistration,
    McpServerSpec, McpSetupOutcome, McpSetupStatus, McpSetupTarget, ToolSafety, ToolSafetyCatalog,
    build_antigravity_session_settings, claude_code_allowed_tools, codex_approval_config_args,
    default_antigravity_cli_settings_path, default_mcp_config_path, ensure_mcp_registered,
    ensure_mcp_registered_at, ensure_opencode_permissions_at, find_mcp_binary,
    inspect_mcp_registration_at, resolve_antigravity_mcp_config_path,
    resolve_antigravity_server_name, resolve_codex_server_name, resolve_opencode_mcp_config_path,
    resolve_opencode_server_name, resolve_server_name_for, resolve_t3_code_mcp_config_path,
    resolve_windows_claude_config_path, setup_external_mcp, should_replace_mcp_command,
    write_antigravity_session_settings,
};
pub use presence::{PresenceClient, PresenceSnapshot, PresenceTracker, friendly_client_name};
pub use wire::{
    BridgeEndpoint, BridgeErrorCode, CONNECT_TIMEOUT, IncomingCall, LoopbackServer,
    LoopbackServerConfig, MAX_WIRE_BYTES, PRESENCE_HEARTBEAT_INTERVAL, PRESENCE_TIMEOUT,
    PRESENCE_TTL, PROTOCOL_VERSION, REQUEST_TIMEOUT, WireEnvelope, constant_time_eq,
    generate_token, read_json_line, send_request, write_atomic_file, write_json_line,
};
