# Atelier

A design language and component kit for [gpui](https://crates.io/crates/gpui) creator tools with
built-in AI agents: theme tokens in three candidate directions (Glass, adopted; Studio and Mono
as alternatives), basic controls, creator controls (knobs, meters, transport), audio visualisations, 2-D and 3-D
plots, welcome-screen backdrops, and the agent side panel, transcript and composer. It ships as a Rust crate and as an agent Skill for Claude Code and Codex.

![Glass light](doc/images/arrange-glass-light.png)

## Install

Atelier is used straight from this repository, pinned to a release tag:

```toml
[dependencies]
gpui = { package = "gpui-pre", version = "=0.3.10" }
gpui_platform = { package = "gpui-pre-platform", version = "=0.3.10" }
atelier = { git = "https://github.com/uthree/atelier", tag = "v0.4.0" }
```

```rust
use atelier::prelude::*;   // theme, cx.theme(), cx.strings() and the everyday components
use atelier::agent::Composer; // specialised parts stay in their modules: agent, graph, viz, plot, …
```

- **Pin a tag.** Each tag `vX.Y.Z` matches the crate's version and a section of
  [CHANGELOG.md](CHANGELOG.md), which lists what to change and what workarounds to delete when
  you move up. `Cargo.lock` records the exact commit, so a build never moves on its own; to
  upgrade, change the tag and run `cargo update -p atelier`. A `rev = "<commit>"` works too, for
  a fix that is not in a release yet.
- **Same gpui.** Atelier pins the gpui-pre snapshot `=0.3.10`; depend on the same version, or use
  `atelier::gpui`, which is always the one Atelier was built with.
- **Features.** `agents` adds `AgentConnection` and `AgentFeed`, which run a coding-agent CLI
  through `atelier-agents` and show it in a `ChatView`. `terminal` adds `terminal::PtySession`
  and `terminal::TerminalView` (`alacritty_terminal` + `portable-pty`) for embedding an
  interactive coding-agent CLI directly in a panel with Japanese/CJK IME and live theme sync.
  `gpu` (on by default) shades the liquid metal, the ambient backdrops and the 3-D
  plots with wgpu. An application that shows none of them, or wants a smaller build, can turn it
  off with `default-features = false`; those parts then draw on the CPU, exactly as they do on a
  machine without a GPU. `runtime-shaders` turns on gpui's `runtime_shaders`, so the app builds
  on a Mac with only the Command Line Tools installed.
- **Working on both at once.** Point Cargo at a local checkout without touching the
  dependency line, in the application's `.cargo/config.toml` or `Cargo.toml`:

  ```toml
  [patch."https://github.com/uthree/atelier"]
  atelier = { path = "../atelier" }
  ```

Atelier is not on crates.io: gpui itself has no stable release there yet, and a crate with a git
dependency cannot be published. An application that depends on Atelier from git cannot be
published to crates.io either, but builds, ships binaries and bundles as usual. Setting up the
theme, windows and fonts is in
[skills/atelier-gpui/references/adopting.md](skills/atelier-gpui/references/adopting.md).

Try the mock creator tool used to compare the candidates:

```bash
cargo run --example showcase -- --direction glass --appearance dark
```

More examples — a coding-agent app, a physical-model instrument view, an analyser, a node-based
workflow editor, a MATLAB-style plotting workbench with 3-D views, welcome screens over liquid
metal and ambient backdrops, two Auris Studio windows redrawn, a preferences window and a legend of which control
handles which concept — are in [doc/examples.md](doc/examples.md). Install the Skill: see
[doc/skill.md](doc/skill.md). The candidates are compared in
[doc/candidates.md](doc/candidates.md); app icons and logos, two-letter element marks such as
Auris Studio's **Au**, are set out in [doc/app-icons.md](doc/app-icons.md); the rules and API live in
[skills/atelier-gpui](skills/atelier-gpui/SKILL.md).

To run the agents themselves, the `atelier-agents` crate in this repository drives Claude Code,
Codex, OpenCode and Antigravity CLI as subprocesses behind one event stream, with no UI and no
gpui; `atelier-agents-mock` plays all four from a script for tests. See
[crates/atelier-agents](crates/atelier-agents/README.md). With the `agents` feature,
`atelier::agent::AgentConnection` shows such an agent in a `ChatView` (example `agent_cli`).

For an application's own words, `atelier-i18n` keeps them in one TOML file per language and
compiles them into the binary, with a missing translation failing the build; it has no gpui
either, so a command-line tool can share the table. See
[crates/atelier-i18n](crates/atelier-i18n/README.md).

For mobile GPUI frontends (such as `gpui-mobile`), headless renderers or tools that do not share
the desktop `gpui` ABI, `atelier-tokens` provides the complete palette, WCAG contrast math,
terminal ANSI colours, spacing, radii and touch density with zero dependencies. See
[crates/atelier-tokens](crates/atelier-tokens/README.md).

For live MCP bridges between a desktop creator app and external coding agents (Codex, Claude
Desktop, Claude Code CLI, Antigravity, OpenCode and T3 Code), `atelier-bridge` provides the
loopback TCP wire protocol, atomic endpoint discovery, client presence tracking, MCP config
registration/repair, and cross-platform agent launching with no UI dependency. See
[crates/atelier-bridge](crates/atelier-bridge/README.md).

For a browser or a Tauri webview, [`web/`](web/README.md) carries the same themes, components and
ambient backdrops as CSS, a little JavaScript and WebGPU, with the tokens written from the Rust
theme.

For [Rune](https://github.com/anomalyco/rune) native apps (including Android, iOS, desktop, and
web), [`crates/atelier-rune`](crates/atelier-rune/README.md) maps `atelier-tokens` onto
`rune_kit::Kit` (with `touch_kit` for 44 pt+ mobile targets), generates all `assets/icons` and
`assets/logos` as `rune::Icon`s, and provides matching Atelier core, creator, and AI agent
components.

## License

Apache-2.0
