# atelier-bridge

UI-independent loopback MCP live bridge, client presence tracker, external coding-agent MCP
configuration manager, and launcher for Atelier creator tools.

## What it provides

- **`wire`**: Atomic discovery file (`BridgeEndpoint`), 256-bit bearer tokens (`generate_token`),
  constant-time verification (`constant_time_eq`), size-capped newline-delimited JSON framing
  (`write_json_line` / `read_json_line`), generic `LoopbackServer<Req, Resp>` and `send_request`.
- **`presence`**: `PresenceTracker` and `PresenceSnapshot` for tracking connected external MCP
  clients with TTL expiry, internal-target filtering (such as headless workshop candidates), and
  short-window active bursts — ready to feed `atelier::LiveIndicator`.
- **`mcp_setup`**: Automatic config discovery, registration, inspection, and stale-path repair
  for Codex (TOML), Claude Desktop (macOS/Linux + Windows MSIX/Squirrel), Claude Code CLI
  (`--mcp-config`), Antigravity (v2 + legacy v1), OpenCode (v2 + legacy v1), and T3 Code, plus
  per-agent permission helpers derived from an app's `ToolSafetyCatalog`.
- **`launcher`**: `LaunchPlan` (`OpenUrl`, `LaunchT3Code`, `SpawnTerminal`) and non-interactive
  `SubagentPlan` builders, CLI binary discovery, RFC 3986 deep-link encoding, and cross-platform
  terminal script generation.
