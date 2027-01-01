//! Context menus: a menu that opens at a pointer position and looks after itself while open.
//!
//! Atelier offers two ways to drive a context menu over the same surface and keyboard behaviour:
//!
//! - [`ContextMenu`] for inline, closure-driven menus built inside `render` (such as an
//!   [`crate::AddableGroup`] dropdown).
//! - [`MenuModel`] and [`MenuHost`] for data-driven right-click and picker menus (the pattern
//!   from Auris Studio): each row carries a command value `C` instead of a closure, so components
//!   build plain data wherever a click happens, tests inspect the menu and its placement without a
//!   window, and one [`MenuHost`] owns opening, focus restoration, full-window backdrop dismissal,
//!   keyboard stepping, scrolling and command dispatch.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, ClickEvent, ElementId, Entity, FocusHandle, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Point, RenderOnce, ScrollHandle, SharedString, Size, StatefulInteractiveElement,
    Styled, Window, anchored, deferred, div, point, prelude::FluentBuilder, px, size,
};

use crate::icon::{Icon, IconName, IconSource};
use crate::overlay::{MenuItem, Popover, menu_separator};
use crate::scrollbar::Scrollbar;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

type DismissHandler = Rc<dyn Fn(&(), &mut Window, &mut App) + 'static>;

/// The key context of an open [`ContextMenu`] or [`MenuHost`].
pub const MENU_CONTEXT: &str = "AtelierMenu";

/// The gap kept between a menu and the window's edges.
const MARGIN: f32 = 8.;

/// Default layout metrics used by [`MenuModel::size`] and [`MenuHost::render`].
const ITEM_HEIGHT: f32 = 26.;
const DESCRIBED_ITEM_HEIGHT: f32 = 42.;
const SEPARATOR_HEIGHT: f32 = 9.;
const TITLE_HEIGHT: f32 = 22.;
const HEADING_HEIGHT: f32 = 22.;
const SURFACE_PADDING: f32 = 4.;
const SURFACE_BORDER: f32 = 1.;
const MARK_WIDTH: f32 = 14.;
const SHORTCUT_GAP: f32 = 16.;
const SWATCH_WIDTH: f32 = 20.;
const DEFAULT_MIN_WIDTH: f32 = 200.;
const DEFAULT_MAX_WIDTH: f32 = 320.;
const CHARACTER_WIDTH: f32 = 7.0;

/// Rough advance width of `text` at the menu's text size, counting non-ASCII characters (such as
/// CJK glyphs) as full-width so menus do not clip Japanese or other wide labels.
fn estimated_label_width(label: &str) -> f32 {
    label
        .chars()
        .map(|ch| {
            if ch.is_ascii() {
                CHARACTER_WIDTH
            } else {
                CHARACTER_WIDTH * 2.0
            }
        })
        .sum()
}

/// Keeps the pointer clear when possible, flipping to the opposite side when the menu would run
/// past the viewport edge, and clamping inside the viewport when neither side fits.
pub(crate) fn origin_on_axis(
    anchor: Pixels,
    extent: Pixels,
    viewport: Pixels,
    margin: Pixels,
) -> Pixels {
    let min = margin.min(viewport);
    let max_extent = (viewport - min * 2.0).max(px(0.));
    let extent = extent.min(max_extent);
    let max_origin = (viewport - min - extent).max(min);
    let after = (viewport - min - anchor).max(px(0.));
    let before = (anchor - min).max(px(0.));
    if extent <= after {
        anchor.clamp(min, max_origin)
    } else if extent <= before {
        (anchor - extent).clamp(min, max_origin)
    } else {
        anchor.clamp(min, max_origin)
    }
}

/// The pointer position a mouse event carries, in window coordinates.
///
/// Implemented for both [`ClickEvent`] (picker buttons) and [`MouseDownEvent`] (right-click
/// surfaces), so one helper opens a menu from either gesture.
pub trait MenuAt {
    /// Where the pointer was, in window coordinates.
    fn menu_at(&self) -> Point<Pixels>;
}

impl MenuAt for ClickEvent {
    fn menu_at(&self) -> Point<Pixels> {
        self.position()
    }
}

impl MenuAt for MouseDownEvent {
    fn menu_at(&self) -> Point<Pixels> {
        self.position
    }
}

impl MenuAt for Point<Pixels> {
    fn menu_at(&self) -> Point<Pixels> {
        *self
    }
}

/// One data-driven action row in a [`MenuModel`].
#[derive(Clone, Debug, PartialEq)]
pub struct MenuAction<C> {
    /// Text shown in the row.
    pub label: SharedString,
    /// Value handed back when the row is chosen.
    pub command: C,
    /// Optional second line explaining what the choice does.
    pub description: Option<SharedString>,
    /// Optional leading icon.
    pub icon: Option<IconSource>,
    /// Optional shortcut hint, already formatted for the platform.
    pub shortcut: Option<SharedString>,
    /// Optional colour swatch shown at the trailing edge.
    pub swatch: Option<Hsla>,
    /// Whether the row shows a check mark.
    pub checked: bool,
    /// Whether the row is styled as a destructive action.
    pub danger: bool,
    /// Whether the row can be chosen.
    pub enabled: bool,
}

impl<C> MenuAction<C> {
    /// An enabled action row with `label` and `command`.
    pub fn new(label: impl Into<SharedString>, command: C) -> Self {
        Self {
            label: label.into(),
            command,
            description: None,
            icon: None,
            shortcut: None,
            swatch: None,
            checked: false,
            danger: false,
            enabled: true,
        }
    }

    /// A line under the label saying what the choice does.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Leading icon.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Shortcut hint, already formatted for the platform.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        let shortcut = shortcut.into();
        self.shortcut = (!shortcut.is_empty()).then_some(shortcut);
        self
    }

    /// Trailing colour swatch.
    pub fn swatch(mut self, color: impl Into<Hsla>) -> Self {
        self.swatch = Some(color.into());
        self
    }

    /// Show a check mark.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Draw as a destructive action.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Enable or disable the row.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Grey out the row and exclude it from keyboard stepping.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.enabled = !disabled;
        self
    }
}

/// One row in a [`MenuModel`].
#[derive(Clone, Debug, PartialEq)]
pub enum MenuRow<C> {
    /// An actionable (or greyed-out) row carrying a command.
    Item(MenuAction<C>),
    /// A rule between two groups.
    Separator,
    /// A small muted heading above a group of rows.
    Heading(SharedString),
}

/// Plain-data description of a context menu carrying commands of type `C`.
///
/// Build a [`MenuModel`] wherever a right-click or picker click occurs, pass it to
/// [`MenuHost::open`], and handle chosen commands in one place. Because it holds no closures,
/// builders and placement logic can be tested without opening a window.
#[derive(Clone, Debug)]
pub struct MenuModel<C> {
    /// Where the pointer was when the menu opened, in window coordinates.
    pub anchor: Point<Pixels>,
    /// Optional small heading naming what the menu acts on.
    pub title: Option<SharedString>,
    /// The menu's rows.
    pub entries: Vec<MenuRow<C>>,
    /// The row the keyboard is on, once the keyboard has moved through the menu.
    ///
    /// Starts as `None` so a menu opened with the mouse does not draw an unrequested highlight,
    /// and the first Down lands on the first enabled row while the first Up lands on the last.
    pub highlighted: Option<usize>,
    /// Scroll state shared with keyboard stepping so the highlighted row stays visible.
    pub scroll: ScrollHandle,
    /// Minimum width of the menu surface.
    pub min_width: Pixels,
    /// Maximum width of the menu surface.
    pub max_width: Pixels,
}

impl<C> MenuModel<C> {
    /// An empty menu anchored at `anchor` with a title naming what it acts on.
    pub fn new(anchor: Point<Pixels>, title: impl Into<SharedString>) -> Self {
        let title = title.into();
        Self {
            anchor,
            title: (!title.is_empty()).then_some(title),
            entries: Vec::new(),
            highlighted: None,
            scroll: ScrollHandle::new(),
            min_width: px(DEFAULT_MIN_WIDTH),
            max_width: px(DEFAULT_MAX_WIDTH),
        }
    }

    /// An empty menu anchored at `anchor` without a title.
    pub fn untitled(anchor: Point<Pixels>) -> Self {
        Self {
            anchor,
            title: None,
            entries: Vec::new(),
            highlighted: None,
            scroll: ScrollHandle::new(),
            min_width: px(DEFAULT_MIN_WIDTH),
            max_width: px(DEFAULT_MAX_WIDTH),
        }
    }

    /// Narrowest the menu draws.
    pub fn min_width(mut self, width: Pixels) -> Self {
        self.min_width = width;
        self
    }

    /// Widest the menu draws.
    pub fn max_width(mut self, width: Pixels) -> Self {
        self.max_width = width;
        self
    }

    /// Add a fully configured [`MenuAction`].
    pub fn action(mut self, action: MenuAction<C>) -> Self {
        self.entries.push(MenuRow::Item(action));
        self
    }

    /// Add a [`MenuAction`] only when `shown` is true.
    pub fn action_if(self, shown: bool, action: MenuAction<C>) -> Self {
        if shown { self.action(action) } else { self }
    }

    /// Add an enabled row.
    pub fn item(self, label: impl Into<SharedString>, command: C) -> Self {
        self.action(MenuAction::new(label, command))
    }

    /// Add a row only when `shown` is true; omit it otherwise.
    pub fn item_if(self, shown: bool, label: impl Into<SharedString>, command: C) -> Self {
        if shown {
            self.item(label, command)
        } else {
            self
        }
    }

    /// Add a run of rows that share one condition.
    pub fn items_if<L: Into<SharedString>>(
        self,
        shown: bool,
        rows: impl IntoIterator<Item = (L, C)>,
    ) -> Self {
        if !shown {
            return self;
        }
        rows.into_iter()
            .fold(self, |menu, (label, command)| menu.item(label, command))
    }

    /// Add a row that stays visible and is greyed out unless `enabled` is true.
    pub fn item_greyed_unless(
        self,
        enabled: bool,
        label: impl Into<SharedString>,
        command: C,
    ) -> Self {
        self.action(MenuAction::new(label, command).enabled(enabled))
    }

    /// Add a destructive row.
    pub fn danger_item(self, label: impl Into<SharedString>, command: C) -> Self {
        self.action(MenuAction::new(label, command).danger())
    }

    /// Add a row that shows a check mark when `checked`.
    pub fn toggle(self, label: impl Into<SharedString>, command: C, checked: bool) -> Self {
        self.action(MenuAction::new(label, command).checked(checked))
    }

    /// Add a toggle row only when `shown` is true.
    pub fn toggle_if(
        self,
        shown: bool,
        label: impl Into<SharedString>,
        command: C,
        checked: bool,
    ) -> Self {
        if shown {
            self.toggle(label, command, checked)
        } else {
            self
        }
    }

    /// Add a toggle row that stays visible and is greyed out unless `enabled` is true.
    pub fn toggle_greyed_unless(
        self,
        enabled: bool,
        label: impl Into<SharedString>,
        command: C,
        checked: bool,
    ) -> Self {
        self.action(
            MenuAction::new(label, command)
                .enabled(enabled)
                .checked(checked),
        )
    }

    /// Add a row whose choice is a colour, shown as a trailing swatch and checked when active.
    pub fn color(
        self,
        label: impl Into<SharedString>,
        command: C,
        swatch: impl Into<Hsla>,
        checked: bool,
    ) -> Self {
        self.action(
            MenuAction::new(label, command)
                .swatch(swatch)
                .checked(checked),
        )
    }

    /// Add a small muted heading above a group of rows.
    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.entries.push(MenuRow::Heading(heading.into()));
        self
    }

    /// Add a rule between two groups. Leading and consecutive rules are ignored automatically so
    /// conditional groups never leave a dangling or doubled separator.
    pub fn separator(mut self) -> Self {
        if matches!(self.entries.last(), Some(MenuRow::Item(_))) {
            self.entries.push(MenuRow::Separator);
        }
        self
    }

    /// Fill in missing shortcut hints from a keymap lookup function.
    pub fn with_shortcuts(mut self, resolve: impl Fn(&C) -> Option<SharedString>) -> Self {
        for entry in &mut self.entries {
            if let MenuRow::Item(item) = entry
                && item.shortcut.is_none()
                && let Some(keys) = resolve(&item.command)
                && !keys.is_empty()
            {
                item.shortcut = Some(keys);
            }
        }
        self
    }

    /// Whether the menu has no actionable or displayable item rows.
    pub fn is_empty(&self) -> bool {
        !self
            .entries
            .iter()
            .any(|entry| matches!(entry, MenuRow::Item(_)))
    }

    /// Every command in the menu, in order, ignoring separators and headings.
    pub fn commands(&self) -> Vec<&C> {
        self.entries
            .iter()
            .filter_map(|entry| match entry {
                MenuRow::Item(item) => Some(&item.command),
                MenuRow::Separator | MenuRow::Heading(_) => None,
            })
            .collect()
    }

    /// Move the keyboard highlight by `delta` choosable rows, skipping separators, headings and
    /// disabled rows, wrapping at the ends and scrolling the highlighted row into view.
    pub fn step(&mut self, delta: isize) {
        let choosable: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| match entry {
                MenuRow::Item(item) if item.enabled => Some(index),
                _ => None,
            })
            .collect();
        let (Some(&first), Some(&last)) = (choosable.first(), choosable.last()) else {
            return;
        };
        let next = match self.highlighted {
            None => {
                if delta >= 0 {
                    first
                } else {
                    last
                }
            }
            Some(current) => {
                let at = choosable
                    .iter()
                    .position(|index| *index == current)
                    .map_or(-1, |pos| pos as isize);
                let count = choosable.len() as isize;
                choosable[(at + delta).rem_euclid(count) as usize]
            }
        };
        self.highlighted = Some(next);
        self.scroll.scroll_to_item(next);
    }

    /// Jump the keyboard highlight to the first enabled row.
    pub fn step_to_start(&mut self) {
        self.highlighted = None;
        self.step(1);
    }

    /// Jump the keyboard highlight to the last enabled row.
    pub fn step_to_end(&mut self) {
        self.highlighted = None;
        self.step(-1);
    }

    /// The command on the currently highlighted row, if it is enabled.
    pub fn highlighted_command(&self) -> Option<&C> {
        match self.entries.get(self.highlighted?) {
            Some(MenuRow::Item(item)) if item.enabled => Some(&item.command),
            _ => None,
        }
    }

    /// Entries trimmed of any trailing separator left behind by conditional builders.
    fn trimmed_entries(&self) -> &[MenuRow<C>] {
        let mut end = self.entries.len();
        while end > 0 && matches!(self.entries[end - 1], MenuRow::Separator) {
            end -= 1;
        }
        &self.entries[..end]
    }

    /// The menu's natural size before constraining it to the window.
    pub fn size(&self) -> Size<Pixels> {
        let entries = self.trimmed_entries();
        let widest = entries
            .iter()
            .filter_map(|entry| match entry {
                MenuRow::Item(item) => {
                    let label = estimated_label_width(&item.label);
                    let description = item
                        .description
                        .as_deref()
                        .map_or(0.0, |text| estimated_label_width(text) * 0.88);
                    let shortcut = item
                        .shortcut
                        .as_deref()
                        .map_or(0.0, |keys| SHORTCUT_GAP + estimated_label_width(keys));
                    let icon = if item.icon.is_some() { 23.0 } else { 0.0 };
                    let swatch = if item.swatch.is_some() {
                        SWATCH_WIDTH
                    } else {
                        0.0
                    };
                    Some(label.max(description) + icon + shortcut + swatch)
                }
                MenuRow::Heading(heading) => Some(estimated_label_width(heading) * 0.88),
                MenuRow::Separator => None,
            })
            .reduce(f32::max)
            .unwrap_or(0.0);
        let title_width = self
            .title
            .as_deref()
            .map_or(0.0, |title| estimated_label_width(title) * 0.88);
        let min_w = f32::from(self.min_width);
        let max_w = f32::from(self.max_width).max(min_w);
        let width = (widest.max(title_width) + MARK_WIDTH + 32.0).clamp(min_w, max_w);

        let title_height = if self.title.is_some() {
            TITLE_HEIGHT
        } else {
            0.0
        };
        let rows_height: f32 = entries
            .iter()
            .map(|entry| match entry {
                MenuRow::Item(item) if item.description.is_some() => DESCRIBED_ITEM_HEIGHT,
                MenuRow::Item(_) => ITEM_HEIGHT,
                MenuRow::Separator => SEPARATOR_HEIGHT,
                MenuRow::Heading(_) => HEADING_HEIGHT,
            })
            .sum();
        let height = title_height + rows_height + SURFACE_PADDING * 2.0 + SURFACE_BORDER * 2.0;
        size(px(width), px(height))
    }

    /// The on-screen size inside `viewport`, keeping a margin around the edges.
    pub fn visible_size(&self, viewport: Size<Pixels>) -> Size<Pixels> {
        let natural = self.size();
        let max_w = (viewport.width - px(MARGIN * 2.)).max(px(0.));
        let max_h = (viewport.height - px(MARGIN * 2.)).max(px(0.));
        size(natural.width.min(max_w), natural.height.min(max_h))
    }

    /// Where the menu's top-left corner lands inside `viewport`: flips to the opposite side of
    /// the pointer when there is room there, and clamps inside the viewport otherwise.
    pub fn origin(&self, viewport: Size<Pixels>) -> Point<Pixels> {
        let visible = self.visible_size(viewport);
        let margin = px(MARGIN);
        point(
            origin_on_axis(self.anchor.x, visible.width, viewport.width, margin),
            origin_on_axis(self.anchor.y, visible.height, viewport.height, margin),
        )
    }
}

struct MenuHostState<C> {
    menu: Option<MenuModel<C>>,
    focus: FocusHandle,
    focus_return: Option<FocusHandle>,
}

/// Owns an application's open data-driven context menu, its keyboard focus and its dismissal.
///
/// Store one `MenuHost<MyCommand>` on a view (cheaply cloneable handle backed by a gpui entity).
/// Call [`MenuHost::open`] or [`MenuHost::open_at`] from any right-click or picker handler, and
/// render [`MenuHost::render`] once near the root of the view.
pub struct MenuHost<C: 'static> {
    state: Entity<MenuHostState<C>>,
}

impl<C: 'static> Clone for MenuHost<C> {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
        }
    }
}

impl<C: 'static> MenuHost<C> {
    /// Create a closed menu host with its own focus handle.
    pub fn new(cx: &mut App) -> Self {
        let state = cx.new(|cx| MenuHostState {
            menu: None,
            focus: cx.focus_handle(),
            focus_return: None,
        });
        Self { state }
    }

    /// Open `menu`, unless it is empty. Saves the currently focused handle so closing restores it,
    /// and moves focus onto the menu immediately. Returns whether a menu opened.
    pub fn open(&self, menu: MenuModel<C>, window: &mut Window, cx: &mut App) -> bool {
        if menu.is_empty() {
            return false;
        }
        self.state.update(cx, |state, cx| {
            if state.focus_return.is_none() {
                state.focus_return = window.focused(cx);
            }
            state.menu = Some(menu);
            window.focus(&state.focus, cx);
            cx.notify();
        });
        true
    }

    /// Open a menu built at `event.menu_at()`, stopping event propagation when non-empty.
    pub fn open_at(
        &self,
        event: &impl MenuAt,
        build: impl FnOnce(Point<Pixels>) -> MenuModel<C>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let opened = self.open(build(event.menu_at()), window, cx);
        if opened {
            cx.stop_propagation();
        }
        opened
    }

    /// Close any open menu and restore focus to whatever held it before the menu opened (unless
    /// focus was intentionally moved somewhere else). Returns whether a menu was open.
    pub fn close(&self, window: &mut Window, cx: &mut App) -> bool {
        self.state.update(cx, |state, cx| {
            let was_open = state.menu.take().is_some();
            if let Some(previous) = state.focus_return.take()
                && state.focus.contains_focused(window, cx)
            {
                window.focus(&previous, cx);
            }
            if was_open {
                cx.notify();
            }
            was_open
        })
    }

    /// Close any open menu without touching window focus (for example when switching tabs or
    /// tearing down a window).
    pub fn dismiss(&self, cx: &mut App) -> bool {
        self.state.update(cx, |state, cx| {
            state.focus_return = None;
            let was_open = state.menu.take().is_some();
            if was_open {
                cx.notify();
            }
            was_open
        })
    }

    /// Whether a menu is currently open.
    pub fn is_open(&self, cx: &App) -> bool {
        self.state.read(cx).menu.is_some()
    }

    /// Inspect the currently open [`MenuModel`], if any.
    pub fn model<'a>(&self, cx: &'a App) -> Option<&'a MenuModel<C>> {
        self.state.read(cx).menu.as_ref()
    }

    /// Mutate the currently open [`MenuModel`], if any.
    pub fn update_model<R>(
        &self,
        cx: &mut App,
        f: impl FnOnce(&mut MenuModel<C>) -> R,
    ) -> Option<R> {
        self.state.update(cx, |state, cx| {
            let result = state.menu.as_mut().map(f);
            if result.is_some() {
                cx.notify();
            }
            result
        })
    }

    /// The dedicated focus handle owned by this menu host.
    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.read(cx).focus.clone()
    }

    /// Render the open menu over the window, or `None` when closed.
    ///
    /// `on_select` runs after the menu closes whenever a row is clicked or confirmed with Enter
    /// or Space.
    pub fn render(
        &self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &App,
        on_select: impl Fn(&C, &mut Window, &mut App) + 'static,
    ) -> Option<AnyElement>
    where
        C: Clone,
    {
        let id = id.into();
        let state = self.state.read(cx);
        let menu = state.menu.as_ref()?;
        let focus = state.focus.clone();
        let theme = cx.theme().clone();
        let colors = &theme.colors;

        let viewport = window.viewport_size();
        let natural = menu.size();
        let visible = menu.visible_size(viewport);
        let origin = menu.origin(viewport);
        let scrolls = natural.height > visible.height;
        let highlighted = menu.highlighted;
        let scroll = menu.scroll.clone();
        let title = menu.title.clone();
        let entries = menu.trimmed_entries().to_vec();

        let on_select = Rc::new(on_select);
        let host = self.clone();

        let rows: Vec<AnyElement> = entries
            .into_iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                MenuRow::Separator => menu_separator(cx).into_any_element(),
                MenuRow::Heading(heading) => div()
                    .flex()
                    .items_center()
                    .h(px(HEADING_HEIGHT))
                    .flex_none()
                    .px(px(8.))
                    .child(
                        Label::new(heading)
                            .size(TextSize::XSmall)
                            .color(TextColor::Muted),
                    )
                    .into_any_element(),
                MenuRow::Item(item) => {
                    let is_highlighted = highlighted == Some(index);
                    let enabled = item.enabled;
                    let text_color = if !enabled {
                        colors.text_disabled
                    } else if item.danger {
                        colors.danger
                    } else {
                        colors.text
                    };
                    let hover_bg = if item.danger {
                        colors.danger_wash
                    } else {
                        colors.hover
                    };
                    let row_id = ElementId::NamedChild(
                        std::sync::Arc::new(id.clone()),
                        format!("item-{index}").into(),
                    );
                    let selector_name = format!("{id}-item-{index}");
                    let mut row = div()
                        .id(row_id)
                        .debug_selector(move || selector_name.clone())
                        .flex()
                        .flex_none()
                        .gap(px(8.))
                        .px(px(8.))
                        .map(|row| match item.description {
                            Some(_) => row.items_start().py(px(6.)),
                            None => row.items_center().h(px(ITEM_HEIGHT)),
                        })
                        .rounded(theme.shape.radius_sm)
                        .text_size(theme.typography.size_md)
                        .text_color(text_color)
                        .when(is_highlighted && enabled, |row| row.bg(hover_bg))
                        .when(enabled, |row| row.hover(move |style| style.bg(hover_bg)))
                        .child(
                            div()
                                .w(px(MARK_WIDTH))
                                .flex_none()
                                .children(item.checked.then(|| {
                                    Icon::new(IconName::Check)
                                        .size(px(13.))
                                        .color(colors.accent_text)
                                })),
                        )
                        .children(item.icon.map(|icon| {
                            Icon::new(icon).size(px(15.)).color(text_color.opacity(0.8))
                        }))
                        .child(match item.description {
                            Some(description) => div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.))
                                .child(div().truncate().child(item.label))
                                .child(Label::new(description).size(TextSize::Small).color(
                                    if enabled {
                                        TextColor::Muted
                                    } else {
                                        TextColor::Disabled
                                    },
                                )),
                            None => div().flex_1().min_w_0().truncate().child(item.label),
                        })
                        .children(item.shortcut.map(|shortcut| {
                            Label::new(shortcut)
                                .size(TextSize::Small)
                                .color(TextColor::Faint)
                        }))
                        .children(item.swatch.map(|swatch| {
                            div()
                                .flex_none()
                                .w(px(12.))
                                .h(px(12.))
                                .rounded(px(3.))
                                .bg(swatch)
                                .border_1()
                                .border_color(colors.border)
                        }));

                    if enabled {
                        let host = host.clone();
                        let on_select = on_select.clone();
                        let command = item.command;
                        row = row.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            cx.stop_propagation();
                            host.close(window, cx);
                            on_select(&command, window, cx);
                        });
                    }
                    row.into_any_element()
                }
            })
            .collect();

        let panel_selector = format!("{id}-panel");
        let rows_selector = format!("{id}-rows");
        let rows_id = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "rows".into());
        let bar_id = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "scrollbar".into());

        let panel = div()
            .id((id.clone(), "panel"))
            .debug_selector(move || panel_selector.clone())
            .absolute()
            .left(origin.x)
            .top(origin.y)
            .w(visible.width)
            .h(visible.height)
            .flex()
            .flex_col()
            .p(px(SURFACE_PADDING))
            .rounded(theme.shape.radius_md)
            .bg(colors.overlay)
            .border_1()
            .border_color(colors.border)
            .shadow(theme.elevation.medium.clone())
            .font(theme.typography.ui.clone())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .when_some(title, |panel, title| {
                panel.child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(TITLE_HEIGHT))
                        .flex_none()
                        .px(px(8.))
                        .child(
                            Label::new(title)
                                .size(TextSize::XSmall)
                                .color(TextColor::Faint)
                                .truncate(),
                        ),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id(rows_id)
                            .debug_selector(move || rows_selector.clone())
                            .flex()
                            .flex_col()
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .when(scrolls, |list| list.pr(px(10.)))
                            .children(rows),
                    )
                    .when(scrolls, |container| {
                        container.child(Scrollbar::vertical(bar_id, &scroll))
                    }),
            );

        let close_left = self.clone();
        let close_right = self.clone();
        let key_host = self.clone();
        let key_select = on_select;

        let backdrop = crate::focus::selector(div().id(id), &ElementId::from("menu-backdrop"))
            .absolute()
            .inset_0()
            .track_focus(&focus)
            .key_context(MENU_CONTEXT)
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                close_left.close(window, cx);
            })
            .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                cx.stop_propagation();
                close_right.close(window, cx);
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                match key {
                    "escape" => {
                        cx.stop_propagation();
                        key_host.close(window, cx);
                    }
                    "down" => {
                        cx.stop_propagation();
                        crate::focus::set_focus_visible(true, cx);
                        key_host.update_model(cx, |menu| menu.step(1));
                    }
                    "up" => {
                        cx.stop_propagation();
                        crate::focus::set_focus_visible(true, cx);
                        key_host.update_model(cx, |menu| menu.step(-1));
                    }
                    "home" => {
                        cx.stop_propagation();
                        crate::focus::set_focus_visible(true, cx);
                        key_host.update_model(cx, |menu| menu.step_to_start());
                    }
                    "end" => {
                        cx.stop_propagation();
                        crate::focus::set_focus_visible(true, cx);
                        key_host.update_model(cx, |menu| menu.step_to_end());
                    }
                    "enter" | "space" => {
                        cx.stop_propagation();
                        let command = key_host
                            .model(cx)
                            .and_then(|menu| menu.highlighted_command().cloned());
                        key_host.close(window, cx);
                        if let Some(command) = command {
                            key_select(&command, window, cx);
                        }
                    }
                    // Keep unknown keys from leaking into covered editors while the menu is open.
                    _ => {
                        cx.stop_propagation();
                    }
                }
            })
            .child(panel);

        Some(deferred(backdrop).with_priority(3).into_any_element())
    }
}

enum Entry {
    Item(MenuItem),
    Separator,
    Heading(SharedString),
}

/// A menu opened at a point: a right-click on a clip, a press on a "+ Add" button, a long press.
///
/// Keep it while it is open and draw it from anywhere in the window; it lays itself over
/// everything at [`ContextMenu::new`]'s `anchor`, in window coordinates (a mouse event's
/// `position`), and moves in from the window's edges rather than run past them. It takes focus
/// when it appears, on its first row that can be pressed. Up and Down, Home and End move
/// through the rows, Enter or Space presses one, and Escape, a press outside the menu or a
/// pressed row calls [`ContextMenu::on_dismiss`], where the application stops drawing it and puts
/// focus back on what opened it.
///
/// For larger applications with many right-click surfaces and command enums, see [`MenuModel`]
/// and [`MenuHost`].
///
/// ```ignore
/// ContextMenu::new("clip-menu", self.menu_at)
///     .title("Verse 2")
///     .item(MenuItem::new("rename", "Rename").on_click(cx.listener(..)))
///     .item(MenuItem::new("loop", "Loop").checked(self.looping).on_click(..))
///     .separator()
///     .item(MenuItem::new("delete", "Delete").danger().on_click(..))
///     .on_dismiss(cx.listener(|this, _: &(), _, cx| { this.menu_at = None; cx.notify() }))
/// ```
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    anchor: Point<Pixels>,
    title: Option<SharedString>,
    entries: Vec<Entry>,
    min_width: Pixels,
    width: Option<Pixels>,
    on_dismiss: Option<DismissHandler>,
}

impl ContextMenu {
    /// A menu with its top-left corner at `anchor`, in window coordinates.
    pub fn new(id: impl Into<ElementId>, anchor: Point<Pixels>) -> Self {
        Self {
            id: id.into(),
            anchor,
            title: None,
            entries: Vec::new(),
            min_width: px(200.),
            width: None,
            on_dismiss: None,
        }
    }

    /// What the menu acts on, set small above the rows: a clip's or a track's name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A row. Its `on_click` runs, then the menu is dismissed.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    /// A row added only when `shown` is true.
    pub fn item_if(self, shown: bool, item: MenuItem) -> Self {
        if shown { self.item(item) } else { self }
    }

    /// Rows, in order.
    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Item));
        self
    }

    /// A rule between two groups of rows. Leading and consecutive rules are ignored.
    pub fn separator(mut self) -> Self {
        if matches!(self.entries.last(), Some(Entry::Item(_))) {
            self.entries.push(Entry::Separator);
        }
        self
    }

    /// A small label over a group of rows, such as "Tuning" in a menu of several kinds of thing.
    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Heading(heading.into()));
        self
    }

    /// A fixed width. Without it the menu is as wide as its widest row, and at least 200 px.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// The narrowest the menu draws: wide enough to tell its rows apart, whatever opened it.
    pub fn min_width(mut self, width: Pixels) -> Self {
        self.min_width = width;
        self
    }

    /// Called on Escape, on a press outside the menu and after a row is pressed: stop drawing
    /// the menu here. It takes `&()` so that `cx.listener(|this, _: &(), window, cx| ..)` fits.
    pub fn on_dismiss(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    /// Whether the menu has no rows, so there is nothing to open.
    pub fn is_empty(&self) -> bool {
        !self
            .entries
            .iter()
            .any(|entry| matches!(entry, Entry::Item(_)))
    }
}

/// Which row the arrow keys land on from `from`, among `count` rows of which `enabled` can be
/// pressed: the next one that can, wrapping at the ends. `None` when none can.
pub(crate) fn step(enabled: &[bool], from: Option<usize>, key: &str) -> Option<usize> {
    let count = enabled.len();
    let first = enabled.iter().position(|on| *on)?;
    let last = enabled.iter().rposition(|on| *on)?;
    match key {
        "home" => Some(first),
        "end" => Some(last),
        "down" => match from {
            None => Some(first),
            Some(at) => (1..=count).map(|k| (at + k) % count).find(|&i| enabled[i]),
        },
        "up" => match from {
            None => Some(last),
            Some(at) => (1..=count)
                .map(|k| (at + count - k) % count)
                .find(|&i| enabled[i]),
        },
        _ => None,
    }
}

impl RenderOnce for ContextMenu {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        while matches!(self.entries.last(), Some(Entry::Separator)) {
            self.entries.pop();
        }
        let rows = self
            .entries
            .iter()
            .filter(|entry| matches!(entry, Entry::Item(_)))
            .count();
        // One handle per row, kept while the menu is open.
        let state = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "rows".into()),
            cx,
            |_, _| (Vec::<FocusHandle>::new(), ScrollHandle::new()),
        );
        let (handles, scroll) = state.update(cx, |(handles, scroll), cx| {
            while handles.len() < rows {
                handles.push(cx.focus_handle().tab_stop(true));
            }
            (handles.clone(), scroll.clone())
        });
        let enabled: Vec<bool> = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item(item) => Some(item.enabled()),
                _ => None,
            })
            .collect();

        // Focus the first row that can be pressed, once per opening.
        let first = window.with_global_id(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "opened".into()),
            |global_id, window| {
                window.with_element_state(global_id, |done: Option<bool>, _| (done.is_none(), true))
            },
        );
        if first && let Some(at) = step(&enabled, None, "down") {
            let handle = handles[at].clone();
            window.defer(cx, move |window, cx| window.focus(&handle, cx));
        }

        let theme = cx.theme();
        let viewport = window.viewport_size();
        let dismiss = self.on_dismiss.clone();
        let mut index = 0;
        let mut item_child_indices = Vec::with_capacity(rows);
        let mut children: Vec<AnyElement> = Vec::new();
        if let Some(title) = self.title {
            children.push(
                div()
                    .px(px(8.))
                    .pt(px(4.))
                    .pb(px(2.))
                    .child(
                        Label::new(title)
                            .size(TextSize::XSmall)
                            .color(TextColor::Faint)
                            .truncate(),
                    )
                    .into_any_element(),
            );
        }
        for entry in self.entries {
            match entry {
                Entry::Separator => children.push(menu_separator(cx).into_any_element()),
                Entry::Heading(heading) => children.push(
                    div()
                        .px(px(8.))
                        .pt(px(6.))
                        .pb(px(2.))
                        .child(
                            Label::new(heading)
                                .size(TextSize::XSmall)
                                .color(TextColor::Muted),
                        )
                        .into_any_element(),
                ),
                Entry::Item(mut item) => {
                    let handle = &handles[index];
                    item_child_indices.push(children.len());
                    index += 1;
                    if let Some(click) = item.take_click() {
                        let dismiss = dismiss.clone();
                        item = item.on_click(move |event, window, cx| {
                            click(event, window, cx);
                            if let Some(dismiss) = &dismiss {
                                dismiss(&(), window, cx);
                            }
                        });
                    }
                    children.push(item.track_focus(handle).into_any_element());
                }
            }
        }

        let keys_handles = handles.clone();
        let keys_dismiss = dismiss.clone();
        let keys_scroll = scroll.clone();
        let bar_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "bar".into());
        let surface = Popover::new()
            .id((self.id.clone(), "surface"))
            .min_w(self.min_width)
            .when_some(self.width, |surface, width| surface.w(width))
            .max_w(viewport.width - px(MARGIN * 2.))
            .child(
                div()
                    .relative()
                    .child(
                        div()
                            .id((self.id.clone(), "rows"))
                            .flex()
                            .flex_col()
                            // Room inside the scrolling area for a focused row's outline.
                            .m(px(-4.))
                            .p(px(4.))
                            .max_h(viewport.height - px(MARGIN * 2.))
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .children(children),
                    )
                    .child(Scrollbar::vertical(bar_id, &scroll)),
            );
        let menu = crate::focus::selector(div().id(self.id.clone()), &self.id)
            .key_context(MENU_CONTEXT)
            .occlude()
            .font(theme.typography.ui.clone())
            .on_mouse_down_out(move |_, window, cx| {
                if let Some(dismiss) = &dismiss {
                    dismiss(&(), window, cx);
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if key == "escape" {
                    cx.stop_propagation();
                    if let Some(dismiss) = &keys_dismiss {
                        dismiss(&(), window, cx);
                    }
                    return;
                }
                let from = keys_handles
                    .iter()
                    .position(|handle| handle.is_focused(window));
                if let Some(to) = step(&enabled, from, key) {
                    cx.stop_propagation();
                    crate::focus::set_focus_visible(true, cx);
                    window.focus(&keys_handles[to], cx);
                    if let Some(&child_index) = item_child_indices.get(to) {
                        keys_scroll.scroll_to_item(child_index);
                    }
                }
            })
            .child(surface);
        deferred(
            anchored()
                .position(self.anchor)
                .snap_to_window_with_margin(px(MARGIN))
                .child(menu),
        )
        .with_priority(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Cmd {
        Rename,
        Duplicate,
        Delete,
        Color(u8),
        Item(usize),
    }

    fn sample_menu(anchor: Point<Pixels>, items: usize) -> MenuModel<Cmd> {
        (0..items).fold(MenuModel::new(anchor, "Track 1"), |menu, index| {
            menu.item(format!("Item {index}"), Cmd::Item(index))
        })
    }

    #[test]
    fn arrows_skip_rows_that_cannot_be_pressed_and_wrap() {
        let enabled = [false, true, false, true, true];
        assert_eq!(step(&enabled, None, "down"), Some(1));
        assert_eq!(step(&enabled, None, "up"), Some(4));
        assert_eq!(step(&enabled, Some(1), "down"), Some(3));
        assert_eq!(step(&enabled, Some(4), "down"), Some(1));
        assert_eq!(step(&enabled, Some(1), "up"), Some(4));
        assert_eq!(step(&enabled, Some(3), "up"), Some(1));
        assert_eq!(step(&enabled, Some(3), "home"), Some(1));
        assert_eq!(step(&enabled, Some(1), "end"), Some(4));
        assert_eq!(step(&enabled, Some(1), "left"), None);
        assert_eq!(step(&[false, false], None, "down"), None);
    }

    #[test]
    fn model_keyboard_walks_rows_and_wraps() {
        let mut menu = sample_menu(point(px(0.), px(0.)), 3);
        assert_eq!(menu.highlighted, None);

        menu.step(1);
        assert_eq!(menu.highlighted, Some(0));
        menu.step(1);
        menu.step(1);
        assert_eq!(menu.highlighted, Some(2));
        menu.step(1);
        assert_eq!(menu.highlighted, Some(0));
        menu.step(-1);
        assert_eq!(menu.highlighted, Some(2));
    }

    #[test]
    fn model_first_up_lands_on_last_row() {
        let mut menu = sample_menu(point(px(0.), px(0.)), 3);
        menu.step(-1);
        assert_eq!(menu.highlighted, Some(2));
        assert_eq!(menu.highlighted_command(), Some(&Cmd::Item(2)));
    }

    #[test]
    fn model_skips_separators_headings_and_disabled_rows() {
        let mut menu = MenuModel::new(point(px(0.), px(0.)), "Clip")
            .item("Rename", Cmd::Rename)
            .separator()
            .heading("Danger")
            .item_greyed_unless(false, "Delete", Cmd::Delete)
            .item("Duplicate", Cmd::Duplicate);

        menu.step(1);
        assert_eq!(menu.highlighted_command(), Some(&Cmd::Rename));
        menu.step(1);
        assert_eq!(menu.highlighted_command(), Some(&Cmd::Duplicate));
        menu.step_to_start();
        assert_eq!(menu.highlighted_command(), Some(&Cmd::Rename));
        menu.step_to_end();
        assert_eq!(menu.highlighted_command(), Some(&Cmd::Duplicate));
    }

    #[test]
    fn model_separators_never_lead_or_double_up() {
        let menu = MenuModel::new(point(px(0.), px(0.)), "Track")
            .separator()
            .item("Rename", Cmd::Rename)
            .separator()
            .separator()
            .item_if(false, "Hidden", Cmd::Delete)
            .separator()
            .item("Duplicate", Cmd::Duplicate)
            .separator();

        assert_eq!(menu.commands(), vec![&Cmd::Rename, &Cmd::Duplicate]);
        assert_eq!(menu.trimmed_entries().len(), 3);
        assert!(matches!(menu.trimmed_entries()[1], MenuRow::Separator));
    }

    #[test]
    fn model_of_separators_alone_is_empty() {
        let empty: MenuModel<Cmd> = MenuModel::new(point(px(0.), px(0.)), "Empty")
            .separator()
            .heading("Group");
        assert!(empty.is_empty());
        assert!(!sample_menu(point(px(0.), px(0.)), 1).is_empty());
    }

    #[test]
    fn japanese_labels_are_measured_as_full_width_text() {
        assert_eq!(estimated_label_width("保存"), estimated_label_width("save"));
        let japanese = MenuModel::new(point(px(0.), px(0.)), "Menu")
            .item("長い日本語メニュー項目", Cmd::Rename);
        let latin = MenuModel::new(point(px(0.), px(0.)), "Menu")
            .item("xxxxxxxxxxxxxxxxxxxxxx", Cmd::Rename);
        assert!((f32::from(japanese.size().width - latin.size().width)).abs() < 0.001);
    }

    #[test]
    fn model_fits_at_pointer_and_flips_near_edges() {
        let viewport = size(px(800.), px(600.));
        let open = sample_menu(point(px(100.), px(80.)), 4);
        assert_eq!(open.origin(viewport), point(px(100.), px(80.)));

        let edge = sample_menu(point(px(790.), px(590.)), 6);
        let visible = edge.visible_size(viewport);
        let origin = edge.origin(viewport);
        assert_eq!(origin.x, px(790.) - visible.width);
        assert_eq!(origin.y, px(590.) - visible.height);
        assert!(origin.x + visible.width <= px(790.));
        assert!(origin.y + visible.height <= px(590.));
    }

    #[test]
    fn tall_model_scrolls_inside_viewport() {
        let menu = sample_menu(point(px(20.), px(20.)), 40);
        let viewport = size(px(400.), px(240.));
        let visible = menu.visible_size(viewport);
        let origin = menu.origin(viewport);
        assert_eq!(visible.height, viewport.height - px(MARGIN * 2.));
        assert_eq!(origin.y, px(MARGIN));
        assert!(menu.size().height > visible.height);
    }

    #[test]
    fn with_shortcuts_fills_missing_bindings_without_overwriting() {
        let menu = MenuModel::new(point(px(0.), px(0.)), "Clip")
            .item("Rename", Cmd::Rename)
            .action(MenuAction::new("Duplicate", Cmd::Duplicate).shortcut("Custom"))
            .color("Coral", Cmd::Color(1), gpui::rgb(0xE06040), true)
            .with_shortcuts(|cmd| match cmd {
                Cmd::Rename => Some("F2".into()),
                Cmd::Duplicate => Some("Ctrl+D".into()),
                _ => None,
            });
        let shortcuts: Vec<_> = menu
            .entries
            .iter()
            .filter_map(|row| match row {
                MenuRow::Item(item) => Some(item.shortcut.as_deref()),
                _ => None,
            })
            .collect();
        assert_eq!(shortcuts, vec![Some("F2"), Some("Custom"), None]);
    }
}
