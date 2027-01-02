//! Atelier: a design language for gpui creator tools with AI agents built in.
//!
//! Every component reads its colours, sizes and fonts from the installed [`Theme`]. A theme is
//! derived from a [`Direction`] — one of the design candidates — and an [`Appearance`]:
//!
//! ```ignore
//! use atelier::prelude::*;
//!
//! gpui_platform::application().with_assets(Assets::default()).run(|cx| {
//!     atelier::init(cx, Theme::new(Direction::Glass, Appearance::Dark));
//!     // open windows; read the theme with `cx.theme()`
//! });
//! ```
//!
//! [`prelude`] brings in the theme, the extension traits and the components most windows use;
//! everything else is at the crate root or in its module ([`agent`], [`viz`], [`plot`],
//! [`ambient`], [`metal`], [`emoji`], [`motion`]). Atelier re-exports the [`gpui`] it is built
//! against, so `atelier::gpui` always matches it.
//!
//! # Features
//!
//! - `gpu` (default): shade the liquid metal, the ambient backdrops and the 3-D plots on the
//!   crate's own wgpu device. Without it they draw on the CPU, as on a machine with no GPU, and
//!   wgpu is not built.
//! - `runtime-shaders`: turn on gpui's `runtime_shaders`, so an application builds on a Mac with
//!   only the Command Line Tools installed.

/// The `atelier-agents` crate Atelier was built with, which runs the coding-agent CLIs that
/// [`agent::AgentConnection`] shows. Needs the `agents` feature.
#[cfg(feature = "agents")]
pub use atelier_agents as agents;
/// Framework-independent design tokens, palettes and contrast math shared with non-desktop
/// frontends (such as `gpui-mobile` and headless renderers).
pub use atelier_tokens as tokens;
pub use gpui;

mod addable;
pub mod agent;
pub mod ambient;
pub mod app_menu;
mod backdrop;
mod button;
mod chain;
mod color;
mod controls;
mod dialog;
mod display;
mod drop;
pub mod emoji;
mod focus;
mod follow;
mod form;
mod frame;
pub mod gestures;
mod gpu;
pub mod graph;
mod history;
mod icon;
mod inline_edit;
mod input;
mod keyboard;
pub mod keymap;
mod layout;
mod log_view;
mod markdown;
mod media;
mod menu;
pub mod metal;
pub mod motion;
pub mod notifications;
mod overlay;
pub mod palette;
pub mod plot;
mod preferences;
mod progress;
mod rating;
mod scrollbar;
pub mod select;
mod selectable;
mod service;
mod stat;
mod strings;
mod table;
pub mod terminal;
mod text;
mod theme;
pub mod theme_import;
pub mod timeline;
mod transport;
pub mod viz;
pub mod web;
mod window;
pub mod workspace;

pub use addable::AddableGroup;
pub use ambient::{Ambience, AmbientBackdrop};
pub use app_menu::{
    APP_MENU_CONTEXT, AppMenuHost, AppMenuModel, AppMenuSection, OpenAppMenu, stepped_row,
    stepped_section, visible_pinned_count,
};
pub use backdrop::BackdropPalette;
pub use button::{Button, ButtonVariant, ControlSize, CopyButton, binding_label};
pub use chain::{ChainList, ChainSlot, reorder_delta};
pub use color::{ColorPicker, ColorSwatch, Hsv, HsvChannel, hex, parse_hex};
pub use controls::{
    Checkbox, ChoiceGroup, ChoiceOption, Knob, Link, Segment, SegmentedControl, Slider, Switch,
    TextField,
};
pub use dialog::{DIALOG_CONTEXT, Dialog, DialogItem};
pub use display::{
    Avatar, AvatarKind, Badge, Divider, Kbd, LevelMeter, LiveIndicator, METER_FLOOR_DB, ModeChip,
    Spinner, StatusDot, Tone,
};
pub use drop::{DropOverlay, DropZone, DroppedFiles, collect_dropped_paths, sort_dropped};
pub use focus::{
    CONTROL_CONTEXT, FocusNext, FocusPrevious, LIST_CONTEXT, SelectFirst, SelectLast, SelectNext,
    SelectPrevious, StepBackward, StepForward, StepToEnd, StepToStart, TRACK_CONTEXT,
    focus_visible, set_focus_visible, tab_navigation,
};
pub use follow::{BackToPlayhead, Follow, PlayheadSide};
pub use form::{Banner, FormField, FormGroup, LabelPlacement, StatusBar};
pub use frame::{TitleBar, WindowFrame, custom_frame, title_bar_icon_size};
pub use gestures::{
    DRAG_THRESHOLD, PointerPhase, TOUCH_TARGET_MIN, TileGrid, WheelIntent, ZoomSlider,
    past_drag_threshold, pinch_zoom_factor, ruler_snap, wheel_intent, zoom_factor,
};
pub use history::{VersionList, VersionRow};
pub use icon::{Assets, Icon, IconName, IconSource, ProviderLogo};
pub use inline_edit::{InlineEdit, SpotBook};
pub use input::{
    AcceptCompletion, CancelText, DismissCompletions, NextCompletion, PreviousCompletion,
    SubmitText, TEXT_INPUT_CONTEXT, TextBuffer, TextInput, TextInputEvent,
};
pub use keyboard::{PianoKeyboard, note_name};
pub use keymap::{
    CommandSpec, Keymap, expand_portable, format_keystroke, is_valid_keystroke,
    keystroke_to_portable, normalize_portable, parse_portable_keystroke,
};
pub use layout::{
    Card, Disclosure, Edge, EmptyState, ListItem, OptionCard, SectionHeader, Sidebar, Tabs, Toolbar,
};
pub use log_view::{LogLevel, LogLine, LogView};
pub use markdown::Markdown;
pub use media::AudioPlayer;
pub use menu::{ContextMenu, MENU_CONTEXT, MenuAction, MenuAt, MenuHost, MenuModel, MenuRow};
pub use metal::MetalBackdrop;
pub use motion::{Measure, Morph, Motion};
pub use notifications::{DesktopNotification, build_toast_xml, send_notification, xml_escape};
pub use overlay::{Completion, Completions, MenuItem, Popover, Tooltip, menu_separator};
pub use palette::{
    CommandPalette, DEFAULT_VISIBLE_ROWS, PaletteEntry, best_score, filter_entries, match_score,
    step_selection, visible_window,
};
pub use preferences::{
    Captured, KeyBinding, KeybindingList, PreferencesWindow, Setting, SettingsGroup, SettingsPage,
    keystroke_label,
};
pub use progress::{
    ProgressBar, ProgressRing, Skeleton, StepList, StepState, TaskProgress, TaskState,
    skeleton_paragraph,
};
pub use rating::{Rating, rating_after_press};
pub use scrollbar::{
    SCROLLBAR_THICKNESS, ScrollArea, Scrollbar, scrollbar_dragged, scrollbar_paged, scrollbar_thumb,
};
pub use select::{
    SELECT_CONTEXT, Select, SelectOption, TYPEAHEAD_RESET, step_option, typeahead_match,
};
pub use selectable::{
    BLOCK_SEPARATOR, CopySelection, LINE_SEPARATOR, LinkHandler, SELECTABLE_CONTEXT, SelectAll,
    SelectableText, SelectionScope,
};
pub use service::{PathField, ServiceRow, UpdateNotice, UpdateState, path_tail};
pub use stat::Stat;
pub use strings::{ActiveStrings, Strings};
pub use table::{Column, ColumnWidth, RowMark, Table, TableCell, TableRow};
pub use text::{Label, TextColor, TextSize, truncate_chars};
pub use theme::{
    ActiveTheme, Appearance, Colors, Density, Direction, Elevation, Material, PrimaryStyle, Shape,
    Spacing, TerminalColors, Theme, Typography, contrast, ensure_contrast, lighten, mix, mono_font,
    mono_font_for, ui_font,
};
pub use theme_import::{ImportedPalette, import_vscode_theme, parse_vscode_theme_str};
pub use transport::{Readout, ReadoutStrip};
pub use window::{AsyncDialogGate, DialogPermit, open_themed_window, set_window_background};

/// Install `theme`, bind Tab and Shift-Tab to move keyboard focus, and keep Enter and Space
/// for the focused control. Call it at start-up, before opening windows. Calling it again only
/// installs the theme, but to switch themes later call [`Theme::install`].
pub fn init(cx: &mut gpui::App, theme: Theme) {
    focus::init(cx);
    theme.install(cx);
}

/// What most windows built with Atelier use: the theme and its tokens, the extension traits that
/// read the theme and the words (`cx.theme()`, `cx.strings()`), and the everyday components.
/// Specialised parts stay in their modules: [`agent`], [`viz`], [`plot`], [`ambient`],
/// [`metal`], [`emoji`] and [`motion`].
///
/// ```ignore
/// use atelier::prelude::*;
/// ```
pub mod prelude {
    pub use crate::{
        ActiveStrings, ActiveTheme, Appearance, Assets, Avatar, Badge, Button, ButtonVariant, Card,
        Checkbox, ContextMenu, ControlSize, Dialog, Direction, Divider, EmptyState, FormField,
        FormGroup, Icon, IconName, Label, ListItem, MenuAction, MenuAt, MenuHost, MenuItem,
        MenuModel, MenuRow, Popover, SectionHeader, Sidebar, Slider, Spinner, StatusBar, Strings,
        Switch, Tabs, TextColor, TextField, TextInput, TextInputEvent, TextSize, Theme, TitleBar,
        Tone, Toolbar, Tooltip, WindowFrame,
    };
}
