# Atelier for Rune

The Atelier design language for the [Rune](https://github.com/anomalyco/rune) native GPU-rendered
Rust UI framework (macOS, Windows, Linux, Android, iOS, and Web): the same six themes (`Studio`,
`Glass`, `Mono` × `Light`, `Dark`), the same icons, and matching core, creator, and AI agent
components built directly on `atelier-tokens`, `rune`, and `rune-kit`.

## Install

```toml
[dependencies]
atelier-rune = { git = "https://github.com/uthree/atelier", tag = "v0.4.0" }
```

`atelier-rune` re-exports the exact `rune`, `rune-kit`, and `atelier-tokens` versions it is built
against (`atelier_rune::rune`, `atelier_rune::rune_kit`, `atelier_rune::tokens`).

## Themes & Android Touch Mode

Every token is derived from `atelier-tokens::ThemeTokens` and mapped onto `rune_kit::Kit`, with
Atelier-specific tokens (`chrome`, `agent`, `meter`, `heat`, `ports`, `terminal`, button paints,
spacing, density, and shape) attached via `KitExt` (`atelier(&k)`):

```rust
use atelier_rune::prelude::*;

// Desktop (Glass Dark, Studio Light, Mono Dark, ...)
let k = atelier_rune::kit(Direction::Glass, Appearance::Dark);

// Android / iOS (lifts interactive controls and rows to 44 pt+ hit targets)
let k_mobile = atelier_rune::touch_kit(Direction::Glass, Appearance::Dark);

// Or from any custom / zoomed ThemeTokens:
let k_zoomed = atelier_rune::kit_from_tokens(&ThemeTokens::new(Direction::Studio, Appearance::Light).zoomed(1.2));
```

Because `atelier_rune::kit(..)` produces a full `rune_kit::Kit`, every `rune-kit` widget
(`Switch`, `Checkbox`, `Slider`, `SegmentedControl`, `Select`, `TextInput`, `TextArea`, `Dialog`,
`Table`, `Timeline`, `NodeGraph`, `Markdown`, etc.) automatically renders in Atelier's theme.

## Components

| Atelier (`gpui`) | `atelier-rune` / `rune-kit` |
| --- | --- |
| `Button` (`Primary`, `Secondary`, `Ghost`, `Danger`, `Agent`, `selected`, `icon_only`) | `atelier_rune::Button` (`ButtonVariant`, `ControlSize`) |
| `TitleBar`, `Toolbar`, `Sidebar`, `StatusBar`, `WindowFrame` | `atelier_rune::{TitleBar, Toolbar, Sidebar, StatusBar, WindowFrame}` (with frosted `backdrop_blur` under `Glass` and `safe_area` insets for Android/iOS) |
| `Badge`, `StatusDot`, `ModeChip`, `LiveIndicator`, `Kbd`, `Avatar`, `Divider`, `SectionHeader` | `atelier_rune::{Badge, StatusDot, ModeChip, LiveIndicator, Kbd, Avatar, Divider, SectionHeader}` |
| `Stat`, `Banner`, `LevelMeter`, `Readout`, `ReadoutStrip` | `atelier_rune::{Stat, Banner, LevelMeter, meter_position, Readout, ReadoutStrip}` |
| `Card`, `ListItem`, `OptionCard`, `Rating`, `Knob` | `atelier_rune::{Card, ListItem, OptionCard, Rating, rating_after_press, Knob}` |
| `ContextChip`, `UserMessage`, `AssistantMessage`, `AgentActivity`, `PlanView`, `ChoiceCard`, `Composer` | `atelier_rune::agent::{ContextChip, UserMessage, AssistantMessage, AgentActivity, PlanView, ChoiceCard, Composer}` |
| `IconName`, `ProviderLogo` | `atelier_rune::{IconName, ProviderLogo}` (generated at build time from `assets/icons/*.svg` and `assets/logos/*.svg`) |
| `Switch`, `Checkbox`, `Slider`, `SegmentedControl`, `Tabs`, `TextInput`, `TextArea`, `Dialog`, `Select`, `Popover`, `Table`, `Timeline`, `NodeGraph`, `Markdown` | `rune_kit::*` styled via `atelier_rune::kit(..)` / `touch_kit(..)` |

## Showcase & Headless Verification

Run the showcase interactively:

```sh
cargo run -p atelier-rune --example showcase
```

Render PNGs headlessly without opening a window:

```sh
cargo run -p atelier-rune --example showcase -- --snap glass-dark.png --scene glass-dark --settle --size 1200x760 --scale 2
cargo run -p atelier-rune --example showcase -- --snap glass-light.png --scene glass-light --settle --size 1200x760 --scale 2
cargo run -p atelier-rune --example showcase -- --snap studio-dark.png --scene studio-dark --settle --size 1200x760 --scale 2
cargo run -p atelier-rune --example showcase -- --snap mono-light.png --scene mono-light --settle --size 1200x760 --scale 2
cargo run -p atelier-rune --example showcase -- --snap android.png --scene android-glass-dark --settle --size 390x844 --scale 2
```
