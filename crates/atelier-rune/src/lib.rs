//! Atelier design language, themes, icons, and components for the
//! [Rune](https://github.com/anomalyco/rune) UI framework (macOS, Windows, Linux, Android, iOS,
//! and Web).
//!
//! Every colour, radius, spacing, density, and shadow token is derived directly from
//! [`atelier_tokens::ThemeTokens`], keeping all six Atelier themes (`Studio`, `Glass`, `Mono` ×
//! `Light`, `Dark`) plus `.touch()` (44 pt+ hit targets for Android/iOS) in lockstep with
//! Atelier's gpui and web kits.
//!
//! # Quick start
//!
//! ```ignore
//! use atelier_rune::prelude::*;
//!
//! let k = atelier_rune::kit(Direction::Glass, Appearance::Dark);
//! // On Android / iOS, use `touch_kit`:
//! // let k = atelier_rune::touch_kit(Direction::Glass, Appearance::Dark);
//!
//! let save = Button::new("Save").primary().build(&k);
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub use atelier_tokens as tokens;
pub use rune;
pub use rune_kit;

pub mod agent;
pub mod button;
pub mod chrome;
pub mod controls;
pub mod display;
pub mod icons;
pub mod theme;

pub use button::{Button, ButtonVariant, ControlSize};
pub use chrome::{
    AppMenuBar, CommandPalette, DetachedWindowFrame, Dock, DockPanel, DockSplitter, PaletteEntry,
    PanelPresentation, Sidebar, SidebarEdge, StatusBar, TitleBar, Toolbar, WindowFrame,
    visible_pinned_count,
};
pub use controls::{
    Card, ChoiceGroup, Knob, Link, ListItem, OptionCard, Rating, rating_after_press,
};
pub use display::{
    Avatar, Badge, Banner, Divider, Kbd, LevelMeter, LiveIndicator, METER_FLOOR_DB, ModeChip,
    Readout, ReadoutStrip, SectionHeader, Stat, StatSize, StatusDot, Tone, meter_position,
};
pub use icons::{IconName, ProviderLogo};
pub use theme::{
    AtelierTokens, ButtonPaint, GLYPHS, atelier, kit, kit_from_tokens, kit_from_tokens_with_touch,
    solve_color, to_rune_color, touch_kit,
};

/// Everyday Atelier + Rune imports for building views.
pub mod prelude {
    pub use atelier_tokens::{Appearance, Direction, Material, PrimaryStyle, ThemeTokens};
    pub use rune_kit::{Kit, KitExt};

    pub use crate::agent::{
        AgentActivity, AgentPhase, AssistantMessage, ChoiceCard, Composer, ContextChip, PlanView,
        StepState, UserMessage,
    };
    pub use crate::button::{Button, ButtonVariant, ControlSize};
    pub use crate::chrome::{
        AppMenuBar, CommandPalette, DetachedWindowFrame, Dock, DockPanel, DockSplitter,
        PaletteEntry, PanelPresentation, Sidebar, SidebarEdge, StatusBar, TitleBar, Toolbar,
        WindowFrame, visible_pinned_count,
    };
    pub use crate::controls::{
        Card, ChoiceGroup, Knob, Link, ListItem, OptionCard, Rating, rating_after_press,
    };
    pub use crate::display::{
        Avatar, Badge, Banner, Divider, Kbd, LevelMeter, LiveIndicator, METER_FLOOR_DB, ModeChip,
        Readout, ReadoutStrip, SectionHeader, Stat, StatSize, StatusDot, Tone, meter_position,
    };
    pub use crate::icons::{IconName, ProviderLogo};
    pub use crate::theme::{AtelierTokens, atelier, kit, kit_from_tokens, touch_kit};
}
