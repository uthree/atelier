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
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::button::{Button, ControlSize};
use crate::icon::{IconName, IconSource};
use crate::overlay::Tooltip;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

/// Standard height of [`ProjectTabBar`] when visible (two or more tabs, or `hide_when_single(false)`).
pub const PROJECT_TAB_BAR_HEIGHT: f32 = 32.0;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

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

    /// Switches detached presentation while retaining the panel's return dock and showing it.
    pub fn set_detached(&mut self, panel: P, detached: bool) {
        if let Some(state) = self.panels.get_mut(&panel) {
            state.detached = detached;
        }
        self.show(panel);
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
}
