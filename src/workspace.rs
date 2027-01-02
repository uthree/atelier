//! Three-dock workspace layout engine, dock-switch chrome and multi-project tab bar.
//!
//! Follows Zed and Auris Studio's three-dock arrangement: a column down each side ([`Dock::Left`],
//! [`Dock::Right`]) and a strip along the bottom ([`Dock::Bottom`]) framing the central canvas.
//! Each dock shows at most one docked panel at a time while detached panels stay independent in
//! separate windows. Narrow windows shrink side docks proportionally without mutating the user's
//! saved splitter widths.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, CursorStyle, Div, ElementId, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    RenderOnce, ScrollHandle, SharedString, Size, StatefulInteractiveElement, StyleRefinement,
    Styled, TitlebarOptions, Window, WindowBounds, WindowOptions, canvas, div,
    prelude::FluentBuilder, px, size,
};

use crate::button::{Button, ControlSize};
use crate::focus::{focusable, selector};
use crate::frame::{TitleBar, WindowFrame, custom_frame};
use crate::icon::{Icon, IconName, IconSource};
use crate::overlay::Tooltip;
use crate::strings::ActiveStrings;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::{ActiveTheme, Theme};

/// Standard height of [`ProjectTabBar`] when visible (two or more tabs, or `hide_when_single(false)`).
pub const PROJECT_TAB_BAR_HEIGHT: f32 = 32.0;

/// Hit-area thickness (in pixels) of a [`DockSplitter`] resize handle.
pub const DOCK_SPLITTER_HIT_SIZE: f32 = 6.0;

/// Default keyboard resize step (in pixels) for [`DockSplitter`].
pub const DOCK_SPLITTER_KEY_STEP: f32 = 16.0;

/// Fraction of the workspace width/height used as the edge drop zone when dragging a panel.
pub const DOCK_DROP_EDGE_RATIO: f32 = 0.22;
/// Minimum edge drop-zone thickness in pixels.
pub const DOCK_DROP_MIN_EDGE: f32 = 72.0;
/// Maximum edge drop-zone thickness in pixels.
pub const DOCK_DROP_MAX_EDGE: f32 = 220.0;
/// Distance (in pixels) outside the workspace bounds that signals detaching into a new window.
pub const DETACH_OUTSIDE_MARGIN: f32 = 24.0;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type ResizeHandler = Rc<dyn Fn(&Pixels, &mut Window, &mut App) + 'static>;
type ResetHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type MoveDockHandler = Rc<dyn Fn(&Dock, &mut Window, &mut App) + 'static>;

/// An edge of the workspace window that a panel can be docked to.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dock {
    /// Column down the left-hand side.
    Left,
    /// Strip along the bottom, between the two side docks.
    Bottom,
    /// Column down the right-hand side.
    Right,
}

impl Dock {
    /// Every dock, in layout order.
    pub const ALL: [Dock; 3] = [Dock::Left, Dock::Bottom, Dock::Right];

    /// Whether this dock is a vertical side column rather than the horizontal bottom strip.
    pub fn is_side(self) -> bool {
        !matches!(self, Dock::Bottom)
    }

    /// Stable lowercase identifier (`"left"`, `"bottom"`, `"right"`) for config files.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Bottom => "bottom",
            Self::Right => "right",
        }
    }

    /// Parses a [`Self::slug`] string (case-insensitive).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "left" => Some(Self::Left),
            "bottom" => Some(Self::Bottom),
            "right" => Some(Self::Right),
            _ => None,
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Bottom => 1,
            Self::Right => 2,
        }
    }
}

/// Minimum, maximum and default dimensions governing [`DockLayout`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockConstraints {
    /// Narrowest a side dock may be dragged.
    pub min_side: Pixels,
    /// Widest a side dock may be dragged.
    pub max_side: Pixels,
    /// Shortest the bottom dock may be dragged.
    pub min_bottom: Pixels,
    /// Tallest a saved bottom dock may request before viewport clamping.
    pub max_bottom: Pixels,
    /// Minimum width reserved for the central workspace canvas.
    pub min_center_width: Pixels,
    /// Minimum height reserved for the central workspace canvas.
    pub min_center_height: Pixels,
    /// Default width of the left dock.
    pub default_left: Pixels,
    /// Default height of the bottom dock.
    pub default_bottom: Pixels,
    /// Default width of the right dock.
    pub default_right: Pixels,
}

impl Default for DockConstraints {
    fn default() -> Self {
        Self {
            min_side: px(180.0),
            max_side: px(520.0),
            min_bottom: px(120.0),
            max_bottom: px(720.0),
            min_center_width: px(240.0),
            min_center_height: px(140.0),
            default_left: px(240.0),
            default_bottom: px(260.0),
            default_right: px(280.0),
        }
    }
}

impl DockConstraints {
    /// Default size configured for `dock`.
    pub fn default_size(self, dock: Dock) -> Pixels {
        match dock {
            Dock::Left => self.default_left,
            Dock::Bottom => self.default_bottom,
            Dock::Right => self.default_right,
        }
    }

    /// Smallest size `dock` may be drawn at.
    pub fn smallest(self, dock: Dock) -> Pixels {
        if dock.is_side() {
            self.min_side
        } else {
            self.min_bottom
        }
    }

    /// Clamps `size` to the valid drag range for `dock`.
    pub fn clamped(self, dock: Dock, size: Pixels) -> Pixels {
        let ceiling = if dock.is_side() {
            self.max_side
        } else {
            self.max_bottom
        };
        size.max(self.smallest(dock)).min(ceiling)
    }

    /// Computes a dock's new size after dragging its divider by `delta`.
    ///
    /// Left dock dividers sit on the right edge (positive delta widens); bottom and right dividers
    /// sit on the near edge (positive delta shrinks). `available` is the space remaining after the
    /// central canvas keeps its minimum size.
    pub fn resized(
        self,
        dock: Dock,
        start_size: Pixels,
        delta: Pixels,
        available: Pixels,
    ) -> Pixels {
        let wanted = match dock {
            Dock::Left => start_size + delta,
            Dock::Bottom | Dock::Right => start_size - delta,
        };
        let floor = self.smallest(dock);
        let ceiling = if dock.is_side() {
            self.max_side.min(available)
        } else {
            available
        };
        wanted.max(floor).min(ceiling.max(floor))
    }

    /// Proportions the drawn widths of `(left, right)` side docks in a window `viewport` wide so
    /// the central column keeps at least `keep` pixels without mutating the user's saved widths.
    pub fn side_widths(
        asked: (Pixels, Pixels),
        viewport: Pixels,
        keep: Pixels,
    ) -> (Pixels, Pixels) {
        let total = asked.0 + asked.1;
        let room = (viewport - keep).max(px(0.0));
        if total <= room {
            return asked;
        }
        let left = px((f32::from(room) * f32::from(asked.0) / f32::from(total)).floor());
        (left, room - left)
    }

    /// Drawn height of the bottom dock in a window `viewport` tall after subtracting window
    /// `chrome` and [`Self::min_center_height`].
    pub fn bottom_height(self, asked: Pixels, viewport: Pixels, chrome: Pixels) -> Pixels {
        asked.min((viewport - chrome - self.min_center_height).max(px(0.0)))
    }
}

/// How a workspace panel is currently hosted.
///
/// Passing this to [`DockPanel`] lets one panel builder render cleanly in both places:
/// - [`Self::Docked`] draws the dock header and a single hairline facing the canvas.
/// - [`Self::Detached`] strips the panel header and outer border so the panel fills a
///   [`DetachedWindowFrame`] edge-to-edge without a redundant double frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelPresentation {
    /// Hosted inside one of the main window's three docks.
    Docked(Dock),
    /// Hosted in an independent OS window wrapped by [`DetachedWindowFrame`].
    Detached,
}

impl PanelPresentation {
    /// Whether the panel is hosted in a detached window.
    pub const fn is_detached(self) -> bool {
        matches!(self, Self::Detached)
    }

    /// The dock edge when docked, or `None` when detached.
    pub const fn dock(self) -> Option<Dock> {
        match self {
            Self::Docked(dock) => Some(dock),
            Self::Detached => None,
        }
    }
}

/// What happens when the user closes a detached panel's OS window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DetachedCloseAction {
    /// Re-attach the panel to its return dock and show it there (default).
    #[default]
    Reattach,
    /// Re-attach the panel to its return dock in the closed state.
    ReattachClosed,
    /// Keep the panel marked detached and simply hide it; showing it again reopens its window.
    Hide,
}

/// How detached panel windows respond when the main workspace window closes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DetachedLifecycle {
    /// Close every detached panel window owned by the workspace (default).
    #[default]
    CloseWithMain,
    /// Leave detached windows open independently.
    Independent,
}

/// Standard behaviour and geometry policy for detached panel windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetachedWindowPolicy {
    /// Behaviour when the user closes a detached window.
    pub close_action: DetachedCloseAction,
    /// Behaviour when the main workspace window closes.
    pub lifecycle: DetachedLifecycle,
    /// Minimum size enforced on detached windows.
    pub min_size: Size<Pixels>,
    /// Default initial size when no persisted window bounds exist.
    pub default_size: Size<Pixels>,
}

impl Default for DetachedWindowPolicy {
    fn default() -> Self {
        Self {
            close_action: DetachedCloseAction::Reattach,
            lifecycle: DetachedLifecycle::CloseWithMain,
            min_size: size(px(320.0), px(240.0)),
            default_size: size(px(440.0), px(580.0)),
        }
    }
}

/// Builds [`WindowOptions`] for a detached panel window using [`custom_frame`] and `policy`.
///
/// Pass the resulting options to `cx.open_window`, call [`crate::set_window_background`] inside
/// the open callback, and wrap the root view in [`DetachedWindowFrame`] so the panel renders
/// flush against the window edges without a double frame.
pub fn detached_window_options(
    title: impl Into<SharedString>,
    policy: &DetachedWindowPolicy,
    bounds: Option<WindowBounds>,
    theme: &Theme,
) -> WindowOptions {
    custom_frame(
        WindowOptions {
            window_bounds: bounds,
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                ..Default::default()
            }),
            window_min_size: Some(policy.min_size),
            ..Default::default()
        },
        theme,
    )
}

/// Placement and visibility state for one panel inside [`DockLayout`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockPanelState {
    /// Dock edge the panel belongs to (also its return dock when detached).
    pub dock: Dock,
    /// Whether the panel is currently open.
    pub open: bool,
    /// Whether the panel is presented in an independent floating/OS window.
    pub detached: bool,
}

impl DockPanelState {
    /// A docked panel on `dock`, open or closed.
    pub const fn docked(dock: Dock, open: bool) -> Self {
        Self {
            dock,
            open,
            detached: false,
        }
    }
}

/// Generic three-dock workspace layout state parameterised by an application's panel enum `P`.
///
/// Enforces the invariant that at most one docked (non-detached) panel is open per [`Dock`] while
/// preserving declaration order for dock switch strips and keeping detached panels independent.
#[derive(Clone, Debug, PartialEq)]
pub struct DockLayout<P: Copy + Eq + Ord> {
    order: Vec<P>,
    panels: BTreeMap<P, DockPanelState>,
    sizes: [Pixels; 3],
    constraints: DockConstraints,
}

impl<P: Copy + Eq + Ord> DockLayout<P> {
    /// Builds a layout from `(panel, initial_state)` entries in display order.
    ///
    /// Automatically normalises the single-open-docked-panel-per-dock invariant (the first open
    /// panel in each dock wins).
    pub fn new(
        entries: impl IntoIterator<Item = (P, DockPanelState)>,
        constraints: DockConstraints,
    ) -> Self {
        let mut order = Vec::new();
        let mut panels = BTreeMap::new();
        for (panel, state) in entries {
            if !panels.contains_key(&panel) {
                order.push(panel);
            }
            panels.insert(panel, state);
        }
        let mut layout = Self {
            order,
            panels,
            sizes: [
                constraints.clamped(Dock::Left, constraints.default_left),
                constraints.clamped(Dock::Bottom, constraints.default_bottom),
                constraints.clamped(Dock::Right, constraints.default_right),
            ],
            constraints,
        };
        layout.normalize_single_open_per_dock();
        layout
    }

    /// Layout constraints governing minimum, maximum and default dock dimensions.
    pub fn constraints(&self) -> DockConstraints {
        self.constraints
    }

    /// Returns the dock edge `panel` belongs to (defaults to [`Dock::Left`] if unregistered).
    pub fn dock(&self, panel: P) -> Dock {
        self.panels
            .get(&panel)
            .map(|state| state.dock)
            .unwrap_or(Dock::Left)
    }

    /// Whether `panel` is currently open (either docked or detached).
    pub fn is_open(&self, panel: P) -> bool {
        self.panels.get(&panel).is_some_and(|state| state.open)
    }

    /// Whether `panel` is presented in a detached independent window.
    pub fn is_detached(&self, panel: P) -> bool {
        self.panels.get(&panel).is_some_and(|state| state.detached)
    }

    /// How `panel` is currently presented: [`PanelPresentation::Detached`] when popped out, or
    /// [`PanelPresentation::Docked`] with its dock edge.
    pub fn presentation(&self, panel: P) -> PanelPresentation {
        if self.is_detached(panel) {
            PanelPresentation::Detached
        } else {
            PanelPresentation::Docked(self.dock(panel))
        }
    }

    /// Switches detached presentation while retaining the panel's return dock and showing it.
    pub fn set_detached(&mut self, panel: P, detached: bool) {
        if let Some(state) = self.panels.get_mut(&panel) {
            state.detached = detached;
        }
        self.show(panel);
    }

    /// Applies [`DetachedCloseAction`] when `panel`'s detached window is closed by the user.
    pub fn close_detached(&mut self, panel: P, action: DetachedCloseAction) {
        match action {
            DetachedCloseAction::Reattach => {
                self.set_detached(panel, false);
            }
            DetachedCloseAction::ReattachClosed => {
                if let Some(state) = self.panels.get_mut(&panel) {
                    state.detached = false;
                    state.open = false;
                }
            }
            DetachedCloseAction::Hide => {
                if let Some(state) = self.panels.get_mut(&panel) {
                    state.open = false;
                }
            }
        }
    }

    /// Every panel that is currently open in a detached window, in declaration order.
    pub fn detached_panels(&self) -> impl Iterator<Item = P> + '_ {
        self.order.iter().copied().filter(move |&panel| {
            self.panels
                .get(&panel)
                .is_some_and(|state| state.open && state.detached)
        })
    }

    /// Default stored size for `dock` from [`Self::constraints`].
    pub fn default_size(&self, dock: Dock) -> Pixels {
        self.constraints.default_size(dock)
    }

    /// The panel currently shown in `dock`, if any docked panel is open there.
    pub fn showing(&self, dock: Dock) -> Option<P> {
        self.order.iter().copied().find(|&panel| {
            self.panels
                .get(&panel)
                .is_some_and(|state| state.dock == dock && state.open && !state.detached)
        })
    }

    /// Every panel assigned to `dock` (open, closed, or detached) in declaration order.
    pub fn panels_in(&self, dock: Dock) -> impl Iterator<Item = P> + '_ {
        self.order.iter().copied().filter(move |&panel| {
            self.panels
                .get(&panel)
                .is_some_and(|state| state.dock == dock)
        })
    }

    /// Iterates over all panels and their current [`DockPanelState`] in declaration order.
    pub fn states(&self) -> impl Iterator<Item = (P, DockPanelState)> + '_ {
        self.order
            .iter()
            .filter_map(|&panel| self.panels.get(&panel).copied().map(|state| (panel, state)))
    }

    /// Stored size for `dock` (width for left/right, height for bottom).
    pub fn size(&self, dock: Dock) -> Pixels {
        self.sizes[dock.index()]
    }

    /// Sets and clamps the stored size for `dock`.
    pub fn set_size(&mut self, dock: Dock, size: Pixels) {
        self.sizes[dock.index()] = self.constraints.clamped(dock, size);
    }

    /// Shows `panel`, replacing any other docked panel in the same dock. Detached panels open
    /// independently without closing their return dock.
    pub fn show(&mut self, panel: P) {
        let Some(target) = self.panels.get(&panel).copied() else {
            return;
        };
        if target.detached {
            if let Some(state) = self.panels.get_mut(&panel) {
                state.open = true;
            }
            return;
        }
        for (&other, state) in &mut self.panels {
            if state.dock == target.dock && !state.detached {
                state.open = other == panel;
            }
        }
    }

    /// Hides `panel`, closing its dock if it was the active panel there.
    pub fn hide(&mut self, panel: P) {
        if let Some(state) = self.panels.get_mut(&panel) {
            state.open = false;
        }
    }

    /// Toggles `panel` open or closed.
    pub fn toggle(&mut self, panel: P) {
        if self.is_open(panel) {
            self.hide(panel);
        } else {
            self.show(panel);
        }
    }

    /// Moves `panel` into `dock` (re-attaching if detached) and shows it there.
    pub fn move_to(&mut self, panel: P, dock: Dock) {
        if let Some(state) = self.panels.get_mut(&panel) {
            state.detached = false;
            state.dock = dock;
        }
        self.show(panel);
    }

    /// Applies a stored [`DockPanelState`] (for deserialising persisted config files). Call
    /// [`Self::normalize_single_open_per_dock`] after loading all panels.
    pub fn set_panel_state(&mut self, panel: P, state: DockPanelState) {
        if !self.panels.contains_key(&panel) {
            self.order.push(panel);
        }
        self.panels.insert(panel, state);
    }

    /// Enforces that each dock has at most one open non-detached panel (the first in declaration
    /// order wins).
    pub fn normalize_single_open_per_dock(&mut self) {
        for dock in Dock::ALL {
            let mut found_open = false;
            for &panel in &self.order {
                if let Some(state) = self.panels.get_mut(&panel)
                    && state.dock == dock
                    && state.open
                    && !state.detached
                {
                    if found_open {
                        state.open = false;
                    } else {
                        found_open = true;
                    }
                }
            }
        }
    }

    /// Computes a dock's resized dimension after dragging its divider by `delta`.
    pub fn resized(
        &self,
        dock: Dock,
        start_size: Pixels,
        delta: Pixels,
        available: Pixels,
    ) -> Pixels {
        self.constraints.resized(dock, start_size, delta, available)
    }

    /// Drawn widths for `(left, right)` side docks in a window `viewport` wide, keeping `keep`
    /// pixels for the central canvas (pass `keep >= constraints.min_center_width`).
    pub fn side_widths(&self, viewport: Pixels, keep: Pixels) -> (Pixels, Pixels) {
        let asked_left = if self.showing(Dock::Left).is_some() {
            self.size(Dock::Left)
        } else {
            px(0.0)
        };
        let asked_right = if self.showing(Dock::Right).is_some() {
            self.size(Dock::Right)
        } else {
            px(0.0)
        };
        DockConstraints::side_widths((asked_left, asked_right), viewport, keep)
    }

    /// Drawn height for the bottom dock in a window `viewport` tall after subtracting `chrome`.
    pub fn bottom_height(&self, viewport: Pixels, chrome: Pixels) -> Pixels {
        let asked = if self.showing(Dock::Bottom).is_some() {
            self.size(Dock::Bottom)
        } else {
            px(0.0)
        };
        self.constraints.bottom_height(asked, viewport, chrome)
    }
}

/// One toggle icon inside [`DockSwitches`].
pub struct DockSwitch {
    id: ElementId,
    icon: IconSource,
    tooltip: SharedString,
    shortcut: Option<SharedString>,
    active: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl DockSwitch {
    /// A dock switch icon with a required tooltip naming the panel.
    pub fn new(
        id: impl Into<ElementId>,
        icon: impl Into<IconSource>,
        tooltip: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            tooltip: tooltip.into(),
            shortcut: None,
            active: false,
            disabled: false,
            on_click: None,
        }
    }

    /// Optional keyboard shortcut label shown beside the tooltip.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Highlights the switch while its panel is open.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Disables the switch (for example while a modal dialog blocks layout changes).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Click handler toggling the panel.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// Compact row of icon switches for toggling panels docked to one edge (typically placed in a
/// [`crate::StatusBar`] or title-bar chrome).
#[derive(IntoElement)]
pub struct DockSwitches {
    switches: Vec<DockSwitch>,
}

impl Default for DockSwitches {
    fn default() -> Self {
        Self::new()
    }
}

impl DockSwitches {
    /// An empty dock switch strip.
    pub fn new() -> Self {
        Self {
            switches: Vec::new(),
        }
    }

    /// Appends one [`DockSwitch`].
    pub fn switch(mut self, switch: DockSwitch) -> Self {
        self.switches.push(switch);
        self
    }

    /// Appends multiple [`DockSwitch`]es.
    pub fn switches(mut self, switches: impl IntoIterator<Item = DockSwitch>) -> Self {
        self.switches.extend(switches);
        self
    }
}

impl RenderOnce for DockSwitches {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(theme.spacing.xxs)
            .children(self.switches.into_iter().map(|sw| {
                let mut btn = Button::icon_only(sw.id, sw.icon)
                    .size(ControlSize::Small)
                    .selected(sw.active)
                    .disabled(sw.disabled)
                    .tooltip(sw.tooltip);
                if let Some(shortcut) = sw.shortcut {
                    btn = btn.shortcut(shortcut);
                }
                if let Some(handler) = sw.on_click {
                    btn = btn.on_click(move |event, window, cx| handler(event, window, cx));
                }
                btn
            }))
    }
}

/// One open project or document tab inside [`ProjectTabBar`].
pub struct ProjectTab {
    id: ElementId,
    title: SharedString,
    dirty: bool,
    active: bool,
    enabled: bool,
    tooltip: Option<SharedString>,
    close_tooltip: Option<SharedString>,
    close_shortcut: Option<SharedString>,
    on_select: Option<ClickHandler>,
    on_close: Option<ClickHandler>,
}

impl ProjectTab {
    /// A project tab titled `title`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            dirty: false,
            active: false,
            enabled: true,
            tooltip: None,
            close_tooltip: None,
            close_shortcut: None,
            on_select: None,
            on_close: None,
        }
    }

    /// Marks the tab with an unsaved-changes indicator (`•`).
    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    /// Marks this tab as the currently selected document.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Disables tab switching and closing (e.g. while a confirmation modal is open).
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Tooltip displayed on hover (for example the full saved file path).
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Tooltip and optional shortcut label for the per-tab close button.
    pub fn close_tooltip(
        mut self,
        tooltip: impl Into<SharedString>,
        shortcut: Option<SharedString>,
    ) -> Self {
        self.close_tooltip = Some(tooltip.into());
        self.close_shortcut = shortcut;
        self
    }

    /// Called when the tab is clicked.
    pub fn on_select(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called when the tab's close button (`×`) is clicked.
    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

/// Multi-document tab strip with horizontal scrolling, unsaved-change indicators, per-tab close
/// buttons, and a trailing `+` new-tab button. Hidden by default when only one tab is open.
#[derive(IntoElement)]
pub struct ProjectTabBar {
    id: ElementId,
    tabs: Vec<ProjectTab>,
    hide_when_single: bool,
    enabled: bool,
    scroll: Option<ScrollHandle>,
    on_new: Option<ClickHandler>,
    new_tooltip: Option<SharedString>,
    new_shortcut: Option<SharedString>,
}

impl ProjectTabBar {
    /// Creates a tab bar that hides automatically when `tabs.len() <= 1`.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            hide_when_single: true,
            enabled: true,
            scroll: None,
            on_new: None,
            new_tooltip: None,
            new_shortcut: None,
        }
    }

    /// Appends one [`ProjectTab`].
    pub fn tab(mut self, tab: ProjectTab) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Appends multiple [`ProjectTab`]s.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = ProjectTab>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    /// Controls whether the strip collapses when 0 or 1 tabs are present (defaults to `true`).
    pub fn hide_when_single(mut self, hide: bool) -> Self {
        self.hide_when_single = hide;
        self
    }

    /// Disables the trailing `+` new-tab button.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Attaches a `ScrollHandle` so switching tabs can call `scroll_to_item(index)`.
    pub fn track_scroll(mut self, handle: ScrollHandle) -> Self {
        self.scroll = Some(handle);
        self
    }

    /// Adds a trailing `+` button to create a new document tab.
    pub fn on_new(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_new = Some(Rc::new(handler));
        self
    }

    /// Tooltip and optional shortcut for the trailing `+` button.
    pub fn new_tooltip(
        mut self,
        tooltip: impl Into<SharedString>,
        shortcut: Option<SharedString>,
    ) -> Self {
        self.new_tooltip = Some(tooltip.into());
        self.new_shortcut = shortcut;
        self
    }

    /// Whether this tab bar will render with non-zero height ([`PROJECT_TAB_BAR_HEIGHT`]).
    pub fn is_visible(&self) -> bool {
        !self.hide_when_single || self.tabs.len() > 1
    }
}

impl RenderOnce for ProjectTabBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        if !self.is_visible() {
            return div().id(self.id);
        }
        let theme = cx.theme();
        let list_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "list".into());
        let new_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "new".into());

        let mut row = div()
            .id(list_id)
            .flex()
            .items_center()
            .gap(theme.spacing.xxs)
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_x_scroll();
        if let Some(scroll) = self.scroll {
            row = row.track_scroll(&scroll);
        }

        for tab in self.tabs {
            let select_id =
                ElementId::NamedChild(std::sync::Arc::new(tab.id.clone()), "select".into());
            let close_id =
                ElementId::NamedChild(std::sync::Arc::new(tab.id.clone()), "close".into());
            let label_text: SharedString = if tab.dirty {
                format!("{} •", tab.title).into()
            } else {
                tab.title
            };
            let bg = if tab.active {
                theme.colors.elevated
            } else {
                gpui::transparent_black()
            };
            let hover_bg = if tab.active {
                theme.colors.elevated
            } else {
                theme.colors.hover
            };
            let text_color = if tab.active {
                TextColor::Default
            } else {
                TextColor::Muted
            };
            let tooltip_text = tab.tooltip;

            let mut item = div()
                .id(tab.id)
                .flex()
                .items_center()
                .flex_shrink_0()
                .gap(theme.spacing.xxs)
                .pl(theme.spacing.sm)
                .pr(theme.spacing.xxs)
                .h(px(PROJECT_TAB_BAR_HEIGHT - 8.0))
                .rounded(theme.shape.radius_sm)
                .bg(bg)
                .hover(move |style| style.bg(hover_bg))
                .child(
                    div()
                        .id(select_id)
                        .flex()
                        .items_center()
                        .max_w(px(192.0))
                        .min_w_0()
                        .overflow_hidden()
                        .when(tab.enabled, |el| el.cursor_pointer())
                        .when_some(tab.on_select, |el, handler| {
                            el.when(tab.enabled, |el| {
                                el.on_click(move |event, window, cx| handler(event, window, cx))
                            })
                        })
                        .when_some(tooltip_text, |el, tip| {
                            el.tooltip(move |window, cx| {
                                Tooltip::new(tip.clone()).build(window, cx)
                            })
                        })
                        .child(
                            Label::new(label_text)
                                .size(TextSize::Small)
                                .color(text_color)
                                .truncate(),
                        ),
                );

            if let Some(on_close) = tab.on_close {
                let mut close_btn = Button::icon_only(close_id, IconName::Close)
                    .size(ControlSize::Small)
                    .disabled(!tab.enabled)
                    .on_click(move |event, window, cx| on_close(event, window, cx));
                if let Some(tip) = tab.close_tooltip {
                    close_btn = close_btn.tooltip(tip);
                }
                if let Some(shortcut) = tab.close_shortcut {
                    close_btn = close_btn.shortcut(shortcut);
                }
                item = item.child(close_btn);
            }

            row = row.child(item);
        }

        let mut bar = div()
            .id(self.id)
            .flex()
            .items_center()
            .h(px(PROJECT_TAB_BAR_HEIGHT))
            .flex_shrink_0()
            .gap(theme.spacing.xs)
            .px(theme.spacing.sm)
            .bg(theme.colors.sunken)
            .border_b_1()
            .border_color(theme.colors.separator)
            .child(row);

        if let Some(on_new) = self.on_new {
            let mut new_btn = Button::icon_only(new_id, IconName::Plus)
                .size(ControlSize::Small)
                .disabled(!self.enabled)
                .on_click(move |event, window, cx| on_new(event, window, cx));
            if let Some(tip) = self.new_tooltip {
                new_btn = new_btn.tooltip(tip);
            }
            if let Some(shortcut) = self.new_shortcut {
                new_btn = new_btn.shortcut(shortcut);
            }
            bar = bar.child(new_btn);
        }

        bar
    }
}

/// Destination resolved while dragging a panel header across or outside the workspace window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DockDropTarget {
    /// Dock the panel onto the given edge of the workspace.
    Dock(Dock),
    /// Open the panel in its own independent window.
    Detach,
}

/// Resolves which [`DockDropTarget`] `pointer` hits relative to the workspace `bounds`.
///
/// - Moving `DETACH_OUTSIDE_MARGIN` pixels beyond any edge of `bounds` resolves to
///   [`DockDropTarget::Detach`].
/// - Inside `bounds`, strips along the left, right, and bottom edges resolve to their
///   corresponding [`Dock`].
/// - The central canvas returns `None`.
pub fn dock_drop_target(pointer: Point<Pixels>, bounds: Bounds<Pixels>) -> Option<DockDropTarget> {
    let left = f32::from(bounds.origin.x);
    let top = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let right = left + width;
    let bottom = top + height;
    let x = f32::from(pointer.x);
    let y = f32::from(pointer.y);

    if x < left - DETACH_OUTSIDE_MARGIN
        || x > right + DETACH_OUTSIDE_MARGIN
        || y < top - DETACH_OUTSIDE_MARGIN
        || y > bottom + DETACH_OUTSIDE_MARGIN
    {
        return Some(DockDropTarget::Detach);
    }

    if x < left || x > right || y < top || y > bottom {
        return None;
    }

    let side_band = (width * DOCK_DROP_EDGE_RATIO).clamp(DOCK_DROP_MIN_EDGE, DOCK_DROP_MAX_EDGE);
    let bottom_band = (height * DOCK_DROP_EDGE_RATIO).clamp(DOCK_DROP_MIN_EDGE, DOCK_DROP_MAX_EDGE);

    let dist_left = x - left;
    let dist_right = right - x;
    let dist_bottom = bottom - y;

    if dist_left <= side_band && dist_left <= dist_right && dist_left <= dist_bottom {
        Some(DockDropTarget::Dock(Dock::Left))
    } else if dist_right <= side_band && dist_right <= dist_bottom {
        Some(DockDropTarget::Dock(Dock::Right))
    } else if dist_bottom <= bottom_band {
        Some(DockDropTarget::Dock(Dock::Bottom))
    } else {
        None
    }
}

/// Visual drop-target preview rendered over a `relative()` workspace container while dragging a
/// panel to another dock or outside the window to detach it.
///
/// Dock edge previews sit flush against the workspace edge with square corners (no rounded inset
/// card) so they match the flat 1px-divided workspace geometry.
#[derive(IntoElement)]
pub struct DockDropOverlay {
    target: DockDropTarget,
    preview_size: Option<Pixels>,
    detach_label: Option<SharedString>,
}

impl DockDropOverlay {
    /// Creates an overlay highlighting `target`.
    pub fn new(target: DockDropTarget) -> Self {
        Self {
            target,
            preview_size: None,
            detach_label: None,
        }
    }

    /// Overrides the preview band width/height (defaults to [`DockConstraints::default`]).
    pub fn preview_size(mut self, size: Pixels) -> Self {
        self.preview_size = Some(size);
        self
    }

    /// Overrides the label shown for [`DockDropTarget::Detach`].
    pub fn detach_label(mut self, label: impl Into<SharedString>) -> Self {
        self.detach_label = Some(label.into());
        self
    }
}

impl RenderOnce for DockDropOverlay {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let defaults = DockConstraints::default();

        let zone = match self.target {
            DockDropTarget::Dock(dock) => {
                let extent = self
                    .preview_size
                    .unwrap_or_else(|| defaults.default_size(dock));
                let box_el = div()
                    .absolute()
                    .bg(colors.accent_wash)
                    .border_color(colors.accent);
                match dock {
                    Dock::Left => box_el.top_0().bottom_0().left_0().w(extent).border_r_2(),
                    Dock::Right => box_el.top_0().bottom_0().right_0().w(extent).border_l_2(),
                    Dock::Bottom => box_el.left_0().right_0().bottom_0().h(extent).border_t_2(),
                }
            }
            DockDropTarget::Detach => {
                let label = self
                    .detach_label
                    .unwrap_or_else(|| cx.strings().drop_to_detach.clone());
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(theme.spacing.sm)
                            .px(theme.spacing.lg)
                            .py(theme.spacing.md)
                            .rounded(theme.shape.radius_lg)
                            .bg(colors.overlay)
                            .border_2()
                            .border_color(colors.accent)
                            .shadow(theme.elevation.medium.clone())
                            .child(
                                Icon::new(IconName::ExternalLink)
                                    .size(px(16.0))
                                    .color(colors.accent_text),
                            )
                            .child(Label::new(label).weight(theme.typography.label_weight)),
                    )
            }
        };

        div()
            .id("atelier-dock-drop-overlay")
            .absolute()
            .inset_0()
            .child(zone)
    }
}

#[derive(Default)]
struct SplitterGrab {
    from: Option<(Pixels, Pixels)>,
}

/// Draggable and keyboard-accessible resize handle separating a docked panel from the canvas.
///
/// Drag along the dock's resize axis to update the stored size via [`DockConstraints::resized`],
/// double-click (or press Enter / Space while focused) to restore the default size, or use the
/// arrow keys while focused to step by [`Self::step`].
#[derive(IntoElement)]
pub struct DockSplitter {
    id: ElementId,
    dock: Dock,
    size: Pixels,
    available: Pixels,
    constraints: DockConstraints,
    step: Pixels,
    on_resize: Option<ResizeHandler>,
    on_reset: Option<ResetHandler>,
}

impl DockSplitter {
    /// Creates a splitter for `dock` currently drawn at `size` within `available` room.
    pub fn new(
        id: impl Into<ElementId>,
        dock: Dock,
        size: Pixels,
        available: Pixels,
        constraints: DockConstraints,
    ) -> Self {
        Self {
            id: id.into(),
            dock,
            size,
            available,
            constraints,
            step: px(DOCK_SPLITTER_KEY_STEP),
            on_resize: None,
            on_reset: None,
        }
    }

    /// Distance moved per arrow key press (defaults to [`DOCK_SPLITTER_KEY_STEP`]).
    pub fn step(mut self, step: Pixels) -> Self {
        self.step = step;
        self
    }

    /// Called with the clamped new dock size while dragging or stepping with the keyboard.
    pub fn on_resize(mut self, handler: impl Fn(&Pixels, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(handler));
        self
    }

    /// Called on double-click or Enter/Space to restore the dock's default size.
    pub fn on_reset(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reset = Some(Rc::new(handler));
        self
    }
}

fn splitter_axis_coord(point: Point<Pixels>, dock: Dock) -> Pixels {
    if dock.is_side() { point.x } else { point.y }
}

impl RenderOnce for DockSplitter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dock = self.dock;
        let is_side = dock.is_side();
        let start_size = self.size;
        let available = self.available;
        let constraints = self.constraints;
        let step = self.step;
        let on_resize = self.on_resize;
        let on_reset = self.on_reset;

        let grab = window.use_keyed_state(self.id.clone(), cx, |_, _| SplitterGrab::default());
        let dragging = grab.read(cx).from.is_some();

        let theme = cx.theme();
        let border = theme.colors.border;
        let accent = theme.colors.accent;
        let hit = px(DOCK_SPLITTER_HIT_SIZE);
        let overhang = px((DOCK_SPLITTER_HIT_SIZE - 1.0) * 0.5);
        let group_name: SharedString = format!("atelier-splitter-{}", dock.slug()).into();

        // Occupies exactly 1px in layout as the pane divider hairline, while an overhanging
        // transparent hit area keeps dragging comfortable without stealing canvas space.
        let line = div()
            .bg(if dragging { accent } else { border })
            .group_hover(group_name.clone(), move |style| style.bg(accent))
            .map(|el| {
                if is_side {
                    el.w(if dragging { px(2.0) } else { px(1.0) }).h_full()
                } else {
                    el.h(if dragging { px(2.0) } else { px(1.0) }).w_full()
                }
            });

        let press_grab = grab.clone();
        let reset_on_double = on_reset.clone();
        let key_resize = on_resize.clone();
        let key_reset = on_reset.clone();

        let hit_strip = focusable(
            div().id(self.id.clone()),
            &self.id,
            false,
            px(0.0),
            window,
            cx,
        )
        .group(group_name)
        .absolute()
        .flex()
        .items_center()
        .justify_center()
        .map(|el| {
            if is_side {
                el.top_0()
                    .bottom_0()
                    .left(-overhang)
                    .w(hit)
                    .cursor(CursorStyle::ResizeLeftRight)
            } else {
                el.left_0()
                    .right_0()
                    .top(-overhang)
                    .h(hit)
                    .cursor(CursorStyle::ResizeUpDown)
            }
        })
        .child(line)
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                if event.click_count == 2 {
                    if let Some(reset) = &reset_on_double {
                        reset(window, cx);
                    }
                    return;
                }
                let coord = splitter_axis_coord(event.position, dock);
                press_grab.update(cx, |g, _| g.from = Some((coord, start_size)));
                window.refresh();
            },
        )
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            let delta = match (dock, key) {
                (Dock::Left | Dock::Right, "left") => Some(-step),
                (Dock::Left | Dock::Right, "right") => Some(step),
                (Dock::Bottom, "up") => Some(-step),
                (Dock::Bottom, "down") => Some(step),
                (_, "enter" | "space") => {
                    if let Some(reset) = &key_reset {
                        cx.stop_propagation();
                        reset(window, cx);
                    }
                    return;
                }
                _ => None,
            };
            if let (Some(delta), Some(resize)) = (delta, &key_resize) {
                cx.stop_propagation();
                let next = constraints.resized(dock, start_size, delta, available);
                resize(&next, window, cx);
            }
        });

        let slot = div()
            .relative()
            .flex_none()
            .map(|el| {
                if is_side {
                    el.w(px(1.0)).h_full()
                } else {
                    el.h(px(1.0)).w_full()
                }
            })
            .child(hit_strip);

        if !dragging {
            return slot;
        }

        slot.child(
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let grab_move = grab.clone();
                    let resize_move = on_resize.clone();
                    window.on_mouse_event(
                        move |event: &gpui::MouseMoveEvent, phase, window, cx| {
                            if !phase.bubble() {
                                return;
                            }
                            let Some((pressed, initial)) = grab_move.read(cx).from else {
                                return;
                            };
                            let delta = splitter_axis_coord(event.position, dock) - pressed;
                            let next = constraints.resized(dock, initial, delta, available);
                            if let Some(resize) = &resize_move {
                                resize(&next, window, cx);
                            }
                            window.refresh();
                        },
                    );
                    window.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, window, cx| {
                        if phase.bubble() {
                            grab.update(cx, |g, _| g.from = None);
                            window.refresh();
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        )
    }
}

/// Standard dockable workspace panel with a shared header, dock-move / detach / close controls,
/// and automatic double-frame suppression when hosted in a detached window.
///
/// Pass [`DockLayout::presentation`] so one panel builder works in both places:
/// - [`PanelPresentation::Docked`]: draws a chrome surface (or [`Self::surface`] opaque fill), a
///   single hairline border facing the central canvas, and the standard header bar.
/// - [`PanelPresentation::Detached`]: omits the panel header and outer border so the body sits
///   edge-to-edge inside [`DetachedWindowFrame`] without a redundant inner frame.
#[derive(IntoElement)]
pub struct DockPanel {
    id: ElementId,
    title: SharedString,
    presentation: PanelPresentation,
    icon: Option<IconSource>,
    use_surface: bool,
    bordered: bool,
    actions: Vec<AnyElement>,
    allowed_docks: Vec<Dock>,
    on_move_dock: Option<MoveDockHandler>,
    on_detach: Option<ClickHandler>,
    on_close: Option<ClickHandler>,
    base: Div,
}

impl DockPanel {
    /// Creates a panel titled `title` rendered for `presentation`.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        presentation: PanelPresentation,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            presentation,
            icon: None,
            use_surface: false,
            bordered: true,
            actions: Vec::new(),
            allowed_docks: Dock::ALL.to_vec(),
            on_move_dock: None,
            on_detach: None,
            on_close: None,
            base: div(),
        }
    }

    /// Leading icon shown beside the panel title when docked.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Uses opaque `colors.surface` instead of `colors.chrome` while docked.
    pub fn surface(mut self) -> Self {
        self.use_surface = true;
        self
    }

    /// Controls whether the docked panel draws its own 1px canvas-facing hairline (defaults to
    /// `true`). Pass `false` when an adjacent [`DockSplitter`] already draws that 1px divider so
    /// the boundary stays a single crisp hairline.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Appends a panel-specific action to the docked header (before dock-move / detach / close).
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Restricts which docks are offered by [`Self::on_move_dock`].
    pub fn allowed_docks(mut self, docks: impl IntoIterator<Item = Dock>) -> Self {
        self.allowed_docks = docks.into_iter().collect();
        self
    }

    /// Enables quick dock-edge move buttons in the docked header for other allowed docks.
    pub fn on_move_dock(
        mut self,
        handler: impl Fn(&Dock, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_move_dock = Some(Rc::new(handler));
        self
    }

    /// Adds a standard detach button (`Open in separate window`) to the docked header.
    pub fn on_detach(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_detach = Some(Rc::new(handler));
        self
    }

    /// Adds a standard close button (`Close panel`) to the docked header.
    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl Styled for DockPanel {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for DockPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements)
    }
}

impl RenderOnce for DockPanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let body = self.base.flex().flex_col().flex_1().min_h_0().min_w_0();

        let PanelPresentation::Docked(dock) = self.presentation else {
            // Detached windows already own the outer frame and TitleBar: render the body flush
            // edge-to-edge without a duplicate header or redundant border.
            return selector(div().id(self.id.clone()), &self.id)
                .flex()
                .flex_col()
                .flex_1()
                .size_full()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .child(body);
        };

        let theme = cx.theme();
        let strings = cx.strings();
        let bg = if self.use_surface {
            theme.colors.surface
        } else {
            theme.colors.chrome
        };

        let mut controls: Vec<AnyElement> = self.actions;
        if let Some(move_dock) = self.on_move_dock {
            for target in self.allowed_docks {
                if target == dock {
                    continue;
                }
                let (icon, tip) = match target {
                    Dock::Left => (IconName::SidebarLeft, strings.dock_left.clone()),
                    Dock::Bottom => (IconName::ChevronDown, strings.dock_bottom.clone()),
                    Dock::Right => (IconName::SidebarRight, strings.dock_right.clone()),
                };
                let move_id = ElementId::NamedChild(
                    std::sync::Arc::new(self.id.clone()),
                    format!("move-{}", target.slug()).into(),
                );
                let handler = move_dock.clone();
                controls.push(
                    Button::icon_only(move_id, icon)
                        .size(ControlSize::Small)
                        .tooltip(tip)
                        .on_click(move |_, window, cx| handler(&target, window, cx))
                        .into_any_element(),
                );
            }
        }
        if let Some(on_detach) = self.on_detach {
            let detach_id =
                ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "detach".into());
            controls.push(
                Button::icon_only(detach_id, IconName::ExternalLink)
                    .size(ControlSize::Small)
                    .tooltip(strings.detach_panel.clone())
                    .on_click(move |event, window, cx| on_detach(event, window, cx))
                    .into_any_element(),
            );
        }
        if let Some(on_close) = self.on_close {
            let close_id =
                ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "close".into());
            controls.push(
                Button::icon_only(close_id, IconName::Close)
                    .size(ControlSize::Small)
                    .tooltip(strings.close_panel.clone())
                    .on_click(move |event, window, cx| on_close(event, window, cx))
                    .into_any_element(),
            );
        }

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .h(theme.density.title_bar)
            .px(theme.spacing.sm)
            .gap(theme.spacing.xs)
            .border_b_1()
            .border_color(theme.colors.separator)
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .gap(theme.spacing.xs)
                    .when_some(self.icon, |el, icon| {
                        el.child(
                            Icon::new(icon)
                                .size(px(14.0))
                                .color(theme.colors.text_muted),
                        )
                    })
                    .child(
                        Label::new(self.title)
                            .size(TextSize::Small)
                            .weight(theme.typography.label_weight)
                            .truncate(),
                    ),
            )
            .when(!controls.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(theme.spacing.xxs)
                        .children(controls),
                )
            });

        selector(div().id(self.id.clone()), &self.id)
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .min_w_0()
            .bg(bg)
            .border_color(theme.colors.border)
            .map(|el| match dock {
                Dock::Left => el.when(self.bordered, |el| el.border_r_1()).h_full(),
                Dock::Right => el.when(self.bordered, |el| el.border_l_1()).h_full(),
                Dock::Bottom => el.when(self.bordered, |el| el.border_t_1()).w_full(),
            })
            .child(header)
            .child(body)
    }
}

/// Root frame for a detached panel window.
///
/// Combines [`WindowFrame`] and [`TitleBar`] with a standard trailing "Dock back into window"
/// button and a flush, zero-padding content area so detached panels never show a redundant double
/// frame inside the window border.
#[derive(IntoElement)]
pub struct DetachedWindowFrame {
    title: SharedString,
    app_icon: Option<IconSource>,
    leading: Vec<AnyElement>,
    trailing: Vec<AnyElement>,
    on_reattach: Option<ClickHandler>,
    reattach_tooltip: Option<SharedString>,
    base: Div,
}

impl DetachedWindowFrame {
    /// Creates a detached window frame titled `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            app_icon: None,
            leading: Vec::new(),
            trailing: Vec::new(),
            on_reattach: None,
            reattach_tooltip: None,
            base: div(),
        }
    }

    /// Sets the application mark on Windows and Linux (skipped on macOS by [`TitleBar`]).
    pub fn app_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.app_icon = Some(icon.into());
        self
    }

    /// Adds a leading control to the detached window's title bar.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading.push(element.into_any_element());
        self
    }

    /// Adds a trailing control to the detached window's title bar (before the re-attach button).
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing.push(element.into_any_element());
        self
    }

    /// Adds the standard "Dock back into window" button to the title bar's trailing edge.
    pub fn on_reattach(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reattach = Some(Rc::new(handler));
        self
    }

    /// Overrides the tooltip of the re-attach button (defaults to [`crate::Strings::reattach_panel`]).
    pub fn reattach_tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.reattach_tooltip = Some(tooltip.into());
        self
    }
}

impl Styled for DetachedWindowFrame {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for DetachedWindowFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements)
    }
}

impl RenderOnce for DetachedWindowFrame {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let reattach_tip = self
            .reattach_tooltip
            .unwrap_or_else(|| cx.strings().reattach_panel.clone());

        let mut title_bar = TitleBar::new().title(self.title);
        if let Some(icon) = self.app_icon {
            title_bar = title_bar.app_icon(icon);
        }
        for el in self.leading {
            title_bar = title_bar.leading(el);
        }
        for el in self.trailing {
            title_bar = title_bar.trailing(el);
        }
        if let Some(on_reattach) = self.on_reattach {
            title_bar = title_bar.trailing(
                Button::icon_only("atelier-reattach-panel", IconName::WindowRestore)
                    .size(ControlSize::Small)
                    .tooltip(reattach_tip)
                    .on_click(move |event, window, cx| on_reattach(event, window, cx)),
            );
        }

        // Flush body: zero outer padding, zero radius, zero inner border so panels fill the
        // detached window edge-to-edge without a redundant double frame.
        let body = self
            .base
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden();

        WindowFrame::new()
            .flex()
            .flex_col()
            .child(title_bar)
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum SamplePanel {
        Library,
        Editor,
        Mixer,
        Inspector,
        Agent,
    }

    fn sample_layout() -> DockLayout<SamplePanel> {
        DockLayout::new(
            [
                (
                    SamplePanel::Library,
                    DockPanelState::docked(Dock::Left, true),
                ),
                (
                    SamplePanel::Editor,
                    DockPanelState::docked(Dock::Bottom, true),
                ),
                (
                    SamplePanel::Mixer,
                    DockPanelState::docked(Dock::Bottom, false),
                ),
                (
                    SamplePanel::Inspector,
                    DockPanelState::docked(Dock::Right, true),
                ),
                (
                    SamplePanel::Agent,
                    DockPanelState::docked(Dock::Right, false),
                ),
            ],
            DockConstraints::default(),
        )
    }

    #[test]
    fn single_open_panel_per_dock_and_detached_independence() {
        let mut layout = sample_layout();
        assert_eq!(layout.showing(Dock::Bottom), Some(SamplePanel::Editor));
        layout.show(SamplePanel::Mixer);
        assert_eq!(layout.showing(Dock::Bottom), Some(SamplePanel::Mixer));
        assert!(!layout.is_open(SamplePanel::Editor));

        // Detached panel stays open independently while its return dock shows another panel.
        layout.set_detached(SamplePanel::Mixer, true);
        layout.show(SamplePanel::Editor);
        assert!(layout.is_open(SamplePanel::Mixer));
        assert!(layout.is_detached(SamplePanel::Mixer));
        assert_eq!(layout.showing(Dock::Bottom), Some(SamplePanel::Editor));

        // Re-attaching takes back its return dock and closes the sibling.
        layout.set_detached(SamplePanel::Mixer, false);
        assert_eq!(layout.showing(Dock::Bottom), Some(SamplePanel::Mixer));
        assert!(!layout.is_open(SamplePanel::Editor));
    }

    #[test]
    fn move_to_reattaches_and_shows_in_destination_dock() {
        let mut layout = sample_layout();
        layout.set_detached(SamplePanel::Agent, true);
        layout.move_to(SamplePanel::Agent, Dock::Left);
        assert!(!layout.is_detached(SamplePanel::Agent));
        assert_eq!(layout.dock(SamplePanel::Agent), Dock::Left);
        assert_eq!(layout.showing(Dock::Left), Some(SamplePanel::Agent));
        assert!(!layout.is_open(SamplePanel::Library));
    }

    #[test]
    fn resize_direction_and_proportional_side_shrinking_match_invariants() {
        let c = DockConstraints::default();
        // Left widens with positive delta; right and bottom widen with negative delta.
        assert_eq!(
            c.resized(Dock::Left, px(240.0), px(40.0), px(500.0)),
            px(280.0)
        );
        assert_eq!(
            c.resized(Dock::Right, px(240.0), px(-40.0), px(500.0)),
            px(280.0)
        );
        assert_eq!(
            c.resized(Dock::Bottom, px(240.0), px(-40.0), px(500.0)),
            px(280.0)
        );

        // Narrow viewport shrinks both side docks proportionally while summing exactly to room.
        let (left, right) =
            DockConstraints::side_widths((px(300.0), px(300.0)), px(640.0), px(340.0));
        assert_eq!(left + right, px(300.0));
        assert_eq!(left, px(150.0));
        assert_eq!(right, px(150.0));

        // Bottom height clamps cleanly to protect central canvas.
        assert_eq!(c.bottom_height(px(300.0), px(400.0), px(120.0)), px(140.0));
    }

    #[test]
    fn normalize_keeps_first_open_panel_when_loaded_state_has_duplicates() {
        let mut layout = sample_layout();
        layout.set_panel_state(
            SamplePanel::Mixer,
            DockPanelState::docked(Dock::Bottom, true),
        );
        layout.normalize_single_open_per_dock();
        assert_eq!(layout.showing(Dock::Bottom), Some(SamplePanel::Editor));
        assert!(!layout.is_open(SamplePanel::Mixer));
    }

    #[test]
    fn project_tab_bar_hides_when_single_by_default() {
        let one = ProjectTabBar::new("tabs").tab(ProjectTab::new("t0", "Song A"));
        assert!(!one.is_visible());

        let two = ProjectTabBar::new("tabs")
            .tab(ProjectTab::new("t0", "Song A"))
            .tab(ProjectTab::new("t1", "Song B"));
        assert!(two.is_visible());

        let forced = ProjectTabBar::new("tabs")
            .hide_when_single(false)
            .tab(ProjectTab::new("t0", "Song A"));
        assert!(forced.is_visible());
    }

    #[test]
    fn detached_close_actions_and_presentation_follow_policy() {
        let mut layout = sample_layout();
        assert_eq!(
            layout.presentation(SamplePanel::Agent),
            PanelPresentation::Docked(Dock::Right)
        );

        layout.set_detached(SamplePanel::Agent, true);
        assert_eq!(
            layout.presentation(SamplePanel::Agent),
            PanelPresentation::Detached
        );
        assert_eq!(
            layout.detached_panels().collect::<Vec<_>>(),
            vec![SamplePanel::Agent]
        );

        // Default Reattach returns the panel to its return dock and shows it.
        layout.close_detached(SamplePanel::Agent, DetachedCloseAction::Reattach);
        assert!(!layout.is_detached(SamplePanel::Agent));
        assert_eq!(layout.showing(Dock::Right), Some(SamplePanel::Agent));
        assert!(!layout.is_open(SamplePanel::Inspector));

        // ReattachClosed returns the panel to its dock without opening it.
        layout.set_detached(SamplePanel::Agent, true);
        layout.show(SamplePanel::Inspector);
        layout.close_detached(SamplePanel::Agent, DetachedCloseAction::ReattachClosed);
        assert!(!layout.is_detached(SamplePanel::Agent));
        assert!(!layout.is_open(SamplePanel::Agent));
        assert_eq!(layout.showing(Dock::Right), Some(SamplePanel::Inspector));

        // Hide keeps the panel detached so showing it later reopens its independent window.
        layout.set_detached(SamplePanel::Agent, true);
        layout.close_detached(SamplePanel::Agent, DetachedCloseAction::Hide);
        assert!(layout.is_detached(SamplePanel::Agent));
        assert!(!layout.is_open(SamplePanel::Agent));
        assert!(layout.detached_panels().next().is_none());
        layout.show(SamplePanel::Agent);
        assert!(layout.is_open(SamplePanel::Agent));
        assert!(layout.is_detached(SamplePanel::Agent));
    }

    #[test]
    fn dock_drop_target_detects_edges_center_and_detach_outside() {
        let workspace = Bounds::new(
            gpui::point(px(100.0), px(50.0)),
            size(px(1000.0), px(700.0)),
        );

        // Left, right and bottom edge bands.
        assert_eq!(
            dock_drop_target(gpui::point(px(140.0), px(350.0)), workspace),
            Some(DockDropTarget::Dock(Dock::Left))
        );
        assert_eq!(
            dock_drop_target(gpui::point(px(1060.0), px(350.0)), workspace),
            Some(DockDropTarget::Dock(Dock::Right))
        );
        assert_eq!(
            dock_drop_target(gpui::point(px(600.0), px(700.0)), workspace),
            Some(DockDropTarget::Dock(Dock::Bottom))
        );

        // Central canvas does not accept a dock drop.
        assert_eq!(
            dock_drop_target(gpui::point(px(600.0), px(350.0)), workspace),
            None
        );

        // Dragging past the detach margin outside any edge detaches.
        assert_eq!(
            dock_drop_target(gpui::point(px(60.0), px(350.0)), workspace),
            Some(DockDropTarget::Detach)
        );
        assert_eq!(
            dock_drop_target(gpui::point(px(600.0), px(10.0)), workspace),
            Some(DockDropTarget::Detach)
        );
    }

    #[test]
    fn detached_window_options_applies_policy_and_custom_frame() {
        let theme = Theme::new(crate::Direction::Glass, crate::Appearance::Dark);
        let policy = DetachedWindowPolicy::default();
        let options = detached_window_options("Agent", &policy, None, &theme);
        assert_eq!(options.window_min_size, Some(policy.min_size));
        assert_eq!(
            options.titlebar.as_ref().and_then(|t| t.title.as_deref()),
            Some("Agent")
        );
    }
}
