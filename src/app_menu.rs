//! Application menu bar: a two-pane hamburger menu, width-responsive pinned title-bar menus, and
//! macOS native menu export built from one data-driven [`AppMenuModel`].
//!
//! Each category is an [`AppMenuSection`] wrapping an [`crate::MenuModel`], so separator
//! normalization, conditional items, toggles, danger styling, and shortcut filling work identically
//! across right-click context menus and the application menu bar.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    Menu, MenuItem as GpuiMenuItem, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement,
    Pixels, SharedString, Styled, Window, anchored, canvas, deferred, div, point, px,
};

use crate::button::{Button, ControlSize};
use crate::icon::{Icon, IconName};
use crate::menu::{MenuModel, MenuRow};
use crate::overlay::{MenuItem, Popover, menu_separator};
use crate::strings::ActiveStrings;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

/// Key context of an open [`AppMenuHost`].
pub const APP_MENU_CONTEXT: &str = "AtelierAppMenu";

/// Minimum width of the category rail in the two-pane hamburger menu.
const CATEGORY_RAIL_WIDTH: f32 = 152.;
/// Minimum width of the command column.
const COMMAND_MIN_WIDTH: f32 = 240.;
/// Maximum width of the command column.
const COMMAND_MAX_WIDTH: f32 = 380.;

/// Stored paint bounds of pinned title-bar buttons, keyed by section index.
type SectionBounds = Rc<RefCell<HashMap<usize, Bounds<Pixels>>>>;
/// Stored paint bounds of the hamburger button.
type TriggerBounds = Rc<RefCell<Option<Bounds<Pixels>>>>;

/// One top-level category in an [`AppMenuModel`].
#[derive(Clone, Debug)]
pub struct AppMenuSection<C> {
    /// Localized category label (for example `"File"`, `"Edit"`, `"View"`).
    pub label: SharedString,
    /// Whether this category may be pinned directly in the title bar when the window is wide
    /// enough.
    pub pinned: bool,
    /// Rows in this category, reusing [`MenuModel`] for builder helpers and separator cleanup.
    pub menu: MenuModel<C>,
}

impl<C> AppMenuSection<C> {
    /// Creates an unpinned category with `label` and `menu`.
    pub fn new(label: impl Into<SharedString>, menu: MenuModel<C>) -> Self {
        Self {
            label: label.into(),
            pinned: false,
            menu,
        }
    }

    /// Marks this category as eligible to be pinned directly in the title bar.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }
}

/// Complete application menu model shared by the hamburger two-pane menu, pinned title-bar
/// dropdowns, and optional macOS native menus.
#[derive(Clone, Debug, Default)]
pub struct AppMenuModel<C> {
    /// Ordered top-level categories.
    pub sections: Vec<AppMenuSection<C>>,
}

impl<C> AppMenuModel<C> {
    /// Creates an empty application menu model.
    pub fn new() -> Self {
        Self {
            sections: Vec::new(),
        }
    }

    /// Appends a category section.
    pub fn section(mut self, section: AppMenuSection<C>) -> Self {
        self.sections.push(section);
        self
    }

    /// Indices of all sections marked as [`AppMenuSection::pinned`].
    pub fn pinned_indices(&self) -> Vec<usize> {
        self.sections
            .iter()
            .enumerate()
            .filter_map(|(idx, section)| section.pinned.then_some(idx))
            .collect()
    }

    /// Indices of pinned sections that fit in a window of `window_width`.
    pub fn visible_pinned_indices(&self, window_width: Pixels) -> Vec<usize> {
        let pinned = self.pinned_indices();
        let count = visible_pinned_count(window_width, pinned.len());
        pinned.into_iter().take(count).collect()
    }

    /// Converts this model into native [`gpui::Menu`] definitions (primarily for macOS's system
    /// menu bar), building each actionable row via `map_item` (for example calling
    /// `gpui::MenuItem::action(label, MyAction)`).
    pub fn to_gpui_menus(
        &self,
        map_item: impl Fn(&SharedString, &C) -> Option<GpuiMenuItem>,
    ) -> Vec<Menu> {
        self.sections
            .iter()
            .map(|section| {
                let mut items = Vec::new();
                for row in &section.menu.entries {
                    match row {
                        MenuRow::Separator => items.push(GpuiMenuItem::separator()),
                        MenuRow::Heading(_) => {}
                        MenuRow::Item(action) => {
                            if let Some(gpui_item) = map_item(&action.label, &action.command) {
                                items.push(gpui_item);
                            }
                        }
                    }
                }
                Menu {
                    name: section.label.clone(),
                    items,
                    disabled: false,
                }
            })
            .collect()
    }
}

/// How many pinned title-bar categories to show for `window_width`.
///
/// Mirrors Auris Studio and Montage's responsive thresholds so narrow windows collapse gracefully
/// to the hamburger button without crowding the window title.
pub fn visible_pinned_count(window_width: Pixels, pinned_total: usize) -> usize {
    let width: f32 = window_width.into();
    let max_visible = if width >= 900. {
        pinned_total
    } else if width >= 760. {
        2
    } else if width >= 640. {
        1
    } else {
        0
    };
    pinned_total.min(max_visible)
}

/// Moves a section index by `delta` with wrap-around.
pub fn stepped_section(current: usize, len: usize, delta: isize) -> usize {
    if len == 0 {
        return 0;
    }
    ((current as isize + delta).rem_euclid(len as isize)) as usize
}

/// Steps to the next enabled action row in `rows`, skipping separators, headings, and disabled
/// items.
pub fn stepped_row<C>(rows: &[MenuRow<C>], current: Option<usize>, delta: isize) -> Option<usize> {
    let enabled_indices: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter_map(|(idx, row)| match row {
            MenuRow::Item(action) if action.enabled => Some(idx),
            _ => None,
        })
        .collect();
    if enabled_indices.is_empty() {
        return None;
    }
    let Some(cur) = current else {
        return if delta >= 0 {
            enabled_indices.first().copied()
        } else {
            enabled_indices.last().copied()
        };
    };
    let pos = enabled_indices
        .iter()
        .position(|&idx| idx == cur)
        .unwrap_or(0);
    let next_pos = ((pos as isize + delta).rem_euclid(enabled_indices.len() as isize)) as usize;
    enabled_indices.get(next_pos).copied()
}

/// Open state of an [`AppMenuHost`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenAppMenu {
    /// `true` when opened from a pinned title-bar category button (single-pane dropdown),
    /// `false` when opened from the hamburger button (full two-pane menu).
    pub from_titlebar: bool,
    /// Active section index into [`AppMenuModel::sections`].
    pub section: usize,
    /// Highlighted row index inside the active section, if any.
    pub highlighted: Option<usize>,
}

impl OpenAppMenu {
    /// Opens the full two-pane menu at the first category.
    pub fn hamburger() -> Self {
        Self {
            from_titlebar: false,
            section: 0,
            highlighted: None,
        }
    }

    /// Opens a single-category dropdown anchored beneath a pinned title-bar button.
    pub fn titlebar(section: usize) -> Self {
        Self {
            from_titlebar: true,
            section,
            highlighted: None,
        }
    }
}

/// Stateful host for the application menu bar and its open overlay.
pub struct AppMenuHost<C> {
    open: Option<OpenAppMenu>,
    section_bounds: SectionBounds,
    hamburger_bounds: TriggerBounds,
    focus_handle: FocusHandle,
    previous_focus: Option<FocusHandle>,
    _marker: std::marker::PhantomData<C>,
}

impl<C: Clone + 'static> AppMenuHost<C> {
    /// Creates a closed host with its own focus handle.
    pub fn new(cx: &mut App) -> Self {
        Self {
            open: None,
            section_bounds: Rc::new(RefCell::new(HashMap::new())),
            hamburger_bounds: Rc::new(RefCell::new(None)),
            focus_handle: cx.focus_handle(),
            previous_focus: None,
            _marker: std::marker::PhantomData,
        }
    }

    /// Whether any application menu surface is currently open.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Current open state, if open.
    pub fn open_state(&self) -> Option<OpenAppMenu> {
        self.open
    }

    /// Toggles the full two-pane hamburger menu.
    pub fn toggle_hamburger(&mut self, window: &mut Window, cx: &mut App) {
        if matches!(self.open, Some(state) if !state.from_titlebar) {
            self.close(window, cx);
        } else {
            self.open_with(OpenAppMenu::hamburger(), window, cx);
        }
    }

    /// Toggles the dropdown for a pinned title-bar `section`.
    pub fn toggle_titlebar(&mut self, section: usize, window: &mut Window, cx: &mut App) {
        if matches!(
            self.open,
            Some(state) if state.from_titlebar && state.section == section
        ) {
            self.close(window, cx);
        } else {
            self.open_with(OpenAppMenu::titlebar(section), window, cx);
        }
    }

    /// Switches to `section` when the pointer hovers another pinned title-bar button while a
    /// title-bar menu is already open. Returns `true` if the active section changed.
    pub fn hover_titlebar(&mut self, section: usize) -> bool {
        if let Some(state) = &mut self.open
            && state.from_titlebar
            && state.section != section
        {
            state.section = section;
            state.highlighted = None;
            return true;
        }
        false
    }

    /// Selects a category inside the open two-pane hamburger menu.
    pub fn select_section(&mut self, section: usize) {
        if let Some(state) = &mut self.open
            && state.section != section
        {
            state.section = section;
            state.highlighted = None;
        }
    }

    fn open_with(&mut self, state: OpenAppMenu, window: &mut Window, cx: &mut App) {
        if self.open.is_none() {
            self.previous_focus = window.focused(cx);
        }
        self.open = Some(state);
        window.focus(&self.focus_handle, cx);
    }

    /// Closes the menu and restores focus to whatever was focused before opening.
    pub fn close(&mut self, window: &mut Window, cx: &mut App) {
        if self.open.take().is_some()
            && let Some(prev) = self.previous_focus.take()
        {
            window.focus(&prev, cx);
        }
    }

    /// Handles keyboard navigation while the menu is open. Returns `Some(command)` when an enabled
    /// item is activated with Enter or Space (closing the menu).
    pub fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        model: &AppMenuModel<C>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<C> {
        let mut state = self.open?;
        if model.sections.is_empty() {
            self.close(window, cx);
            return None;
        }
        state.section = state.section.min(model.sections.len() - 1);

        match event.keystroke.key.as_str() {
            "escape" => {
                self.close(window, cx);
                None
            }
            "left" => {
                state.section = stepped_section(state.section, model.sections.len(), -1);
                state.highlighted = None;
                self.open = Some(state);
                None
            }
            "right" => {
                state.section = stepped_section(state.section, model.sections.len(), 1);
                state.highlighted = None;
                self.open = Some(state);
                None
            }
            "up" => {
                let rows = &model.sections[state.section].menu.entries;
                state.highlighted = stepped_row(rows, state.highlighted, -1);
                self.open = Some(state);
                None
            }
            "down" => {
                let rows = &model.sections[state.section].menu.entries;
                state.highlighted = stepped_row(rows, state.highlighted, 1);
                self.open = Some(state);
                None
            }
            "home" => {
                let rows = &model.sections[state.section].menu.entries;
                state.highlighted = stepped_row(rows, None, 1);
                self.open = Some(state);
                None
            }
            "end" => {
                let rows = &model.sections[state.section].menu.entries;
                state.highlighted = stepped_row(rows, None, -1);
                self.open = Some(state);
                None
            }
            "enter" | "space" => {
                let rows = &model.sections[state.section].menu.entries;
                let chosen = state.highlighted.and_then(|idx| match rows.get(idx) {
                    Some(MenuRow::Item(action)) if action.enabled => Some(action.command.clone()),
                    _ => None,
                });
                if chosen.is_some() {
                    self.close(window, cx);
                }
                chosen
            }
            _ => None,
        }
    }

    /// Renders the hamburger trigger and width-responsive pinned category buttons for placement in
    /// a [`crate::TitleBar`].
    #[allow(clippy::too_many_arguments)]
    pub fn render_titlebar_controls<FHamburger, FPinClick, FPinHover>(
        &self,
        id: impl Into<ElementId>,
        model: &AppMenuModel<C>,
        window: &Window,
        cx: &App,
        on_hamburger: FHamburger,
        on_pin_click: FPinClick,
        on_pin_hover: FPinHover,
    ) -> AnyElement
    where
        FHamburger: Fn(&mut Window, &mut App) + 'static,
        FPinClick: Fn(usize, &mut Window, &mut App) + 'static,
        FPinHover: Fn(usize, &mut Window, &mut App) + 'static,
    {
        let strings = cx.strings();
        let id_base = id.into();
        let hamburger_open = matches!(self.open, Some(s) if !s.from_titlebar);
        let hamburger_bounds = self.hamburger_bounds.clone();

        let hamburger = div()
            .relative()
            .child(
                Button::icon_only(
                    ElementId::Name(format!("{id_base}-hamburger").into()),
                    IconName::Menu,
                )
                .ghost()
                .size(ControlSize::Small)
                .selected(hamburger_open)
                .tooltip(strings.app_menu.clone())
                .on_click(move |_, window, cx| on_hamburger(window, cx)),
            )
            .child(
                canvas(
                    move |bounds, _, _| {
                        *hamburger_bounds.borrow_mut() = Some(bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );

        let visible_pinned = model.visible_pinned_indices(window.viewport_size().width);
        let on_pin_click = Rc::new(on_pin_click);
        let on_pin_hover = Rc::new(on_pin_hover);

        let mut bar = div().flex().items_center().gap(px(2.)).child(hamburger);

        for section_idx in visible_pinned {
            let Some(section) = model.sections.get(section_idx) else {
                continue;
            };
            let is_active = matches!(
                self.open,
                Some(s) if s.from_titlebar && s.section == section_idx
            );
            let bounds_map = self.section_bounds.clone();
            let click_cb = on_pin_click.clone();
            let hover_cb = on_pin_hover.clone();

            let btn = div()
                .relative()
                .on_mouse_move(move |_: &MouseMoveEvent, window, cx| {
                    hover_cb(section_idx, window, cx);
                })
                .child(
                    Button::new(
                        ElementId::Name(format!("{id_base}-pin-{section_idx}").into()),
                        section.label.clone(),
                    )
                    .ghost()
                    .size(ControlSize::Small)
                    .selected(is_active)
                    .on_click(move |_, window, cx| click_cb(section_idx, window, cx)),
                )
                .child(
                    canvas(
                        move |bounds, _, _| {
                            bounds_map.borrow_mut().insert(section_idx, bounds);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                );
            bar = bar.child(btn);
        }

        bar.into_any_element()
    }

    /// Renders the open application menu overlay (either the two-pane hamburger menu or a
    /// single-category dropdown beneath the active pinned title-bar button), or `None` when
    /// closed.
    #[allow(clippy::too_many_arguments)]
    pub fn render_overlay<FRun, FSelect, FDismiss, FKey>(
        &self,
        id: impl Into<ElementId>,
        model: &AppMenuModel<C>,
        window: &Window,
        cx: &App,
        on_run: FRun,
        on_select_section: FSelect,
        on_dismiss: FDismiss,
        on_key_down: FKey,
    ) -> Option<AnyElement>
    where
        FRun: Fn(C, &mut Window, &mut App) + 'static,
        FSelect: Fn(usize, &mut Window, &mut App) + 'static,
        FDismiss: Fn(&mut Window, &mut App) + 'static,
        FKey: Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    {
        let state = self.open?;
        if model.sections.is_empty() {
            return None;
        }
        let section_idx = state.section.min(model.sections.len() - 1);
        let section = &model.sections[section_idx];
        let theme = cx.theme();
        let id_base = id.into();

        let origin = if state.from_titlebar {
            self.section_bounds
                .borrow()
                .get(&section_idx)
                .map(|b| point(b.origin.x, b.origin.y + b.size.height + px(4.)))
                .unwrap_or_else(|| point(px(12.), theme.density.title_bar + px(4.)))
        } else {
            self.hamburger_bounds
                .borrow()
                .map(|b| point(b.origin.x, b.origin.y + b.size.height + px(4.)))
                .unwrap_or_else(|| point(px(12.), theme.density.title_bar + px(4.)))
        };

        let on_run = Rc::new(on_run);
        let on_select_section = Rc::new(on_select_section);
        let on_dismiss = Rc::new(on_dismiss);
        let dismiss_left = on_dismiss.clone();
        let dismiss_right = on_dismiss.clone();

        let mut command_col = div()
            .flex()
            .flex_col()
            .min_w(px(COMMAND_MIN_WIDTH))
            .max_w(px(COMMAND_MAX_WIDTH))
            .p(px(4.));

        for (row_idx, row) in section.menu.entries.iter().enumerate() {
            match row {
                MenuRow::Separator => {
                    command_col = command_col.child(menu_separator(cx));
                }
                MenuRow::Heading(text) => {
                    command_col = command_col.child(
                        div().px(px(8.)).py(px(4.)).child(
                            Label::new(text.clone())
                                .size(TextSize::XSmall)
                                .color(TextColor::Muted),
                        ),
                    );
                }
                MenuRow::Item(action) => {
                    let cmd = action.command.clone();
                    let run_cb = on_run.clone();
                    let is_highlighted = state.highlighted == Some(row_idx);
                    let mut item = MenuItem::new(
                        ElementId::Name(format!("{id_base}-row-{section_idx}-{row_idx}").into()),
                        action.label.clone(),
                    )
                    .checked(action.checked)
                    .disabled(!action.enabled);

                    if let Some(desc) = &action.description {
                        item = item.description(desc.clone());
                    }
                    if let Some(icon) = &action.icon {
                        item = item.icon(icon.clone());
                    }
                    if let Some(shortcut) = &action.shortcut {
                        item = item.shortcut(shortcut.clone());
                    }
                    if let Some(swatch) = action.swatch {
                        item = item.swatch(swatch);
                    }
                    if action.danger {
                        item = item.danger();
                    }
                    if action.enabled {
                        item = item.on_click(move |_, window, cx| {
                            run_cb(cmd.clone(), window, cx);
                        });
                    }
                    let row_el = if is_highlighted {
                        div()
                            .rounded(theme.shape.radius_sm)
                            .bg(theme.colors.hover)
                            .child(item)
                            .into_any_element()
                    } else {
                        item.into_any_element()
                    };
                    command_col = command_col.child(row_el);
                }
            }
        }

        let body = if state.from_titlebar {
            command_col
        } else {
            let mut rail = div()
                .flex()
                .flex_col()
                .w(px(CATEGORY_RAIL_WIDTH))
                .p(px(4.))
                .border_r_1()
                .border_color(theme.colors.separator);

            for (idx, sec) in model.sections.iter().enumerate() {
                let active = idx == section_idx;
                let select_cb = on_select_section.clone();
                let select_hover = on_select_section.clone();
                let row =
                    div()
                        .id(ElementId::Name(format!("{id_base}-cat-{idx}").into()))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(theme.shape.radius_sm)
                        .bg(if active {
                            theme.colors.selected
                        } else {
                            gpui::transparent_black()
                        })
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.colors.hover))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .on_mouse_move(move |_: &MouseMoveEvent, window, cx| {
                            select_hover(idx, window, cx);
                        })
                        .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            select_cb(idx, window, cx);
                        })
                        .child(Label::new(sec.label.clone()).size(TextSize::Small).color(
                            if active {
                                TextColor::Default
                            } else {
                                TextColor::Muted
                            },
                        ))
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .size(px(12.))
                                .color(theme.colors.text_muted),
                        );
                rail = rail.child(row);
            }

            div().flex().flex_row().child(rail).child(command_col)
        };

        let clamped_x = origin
            .x
            .max(px(8.))
            .min((window.viewport_size().width - px(COMMAND_MIN_WIDTH + 16.)).max(px(8.)));
        let clamped_origin = point(clamped_x, origin.y.max(px(8.)));

        let surface = Popover::new().p(px(0.)).child(body).into_element();

        let overlay = deferred(
            div()
                .id(id_base)
                .key_context(APP_MENU_CONTEXT)
                .track_focus(&self.focus_handle)
                .occlude()
                .absolute()
                .inset_0()
                .on_key_down(move |event, window, cx| {
                    on_key_down(event, window, cx);
                })
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    dismiss_left(window, cx);
                })
                .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                    dismiss_right(window, cx);
                })
                .child(
                    anchored().position(clamped_origin).child(
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(surface),
                    ),
                ),
        )
        .with_priority(2);

        Some(overlay.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_pinned_count_collapses_on_narrow_windows() {
        assert_eq!(visible_pinned_count(px(1200.), 3), 3);
        assert_eq!(visible_pinned_count(px(800.), 3), 2);
        assert_eq!(visible_pinned_count(px(680.), 3), 1);
        assert_eq!(visible_pinned_count(px(500.), 3), 0);
        assert_eq!(visible_pinned_count(px(1200.), 1), 1);
    }

    #[test]
    fn stepped_row_skips_separators_headings_and_disabled() {
        let model = MenuModel::untitled(point(px(0.), px(0.)))
            .heading("Section")
            .item("First", 1)
            .separator()
            .item_greyed_unless(false, "Disabled", 2)
            .item("Last", 3);

        assert_eq!(stepped_row(&model.entries, None, 1), Some(1));
        assert_eq!(stepped_row(&model.entries, Some(1), 1), Some(4));
        assert_eq!(stepped_row(&model.entries, Some(4), 1), Some(1));
        assert_eq!(stepped_row(&model.entries, None, -1), Some(4));
        assert_eq!(stepped_row(&model.entries, Some(4), -1), Some(1));
    }

    #[test]
    fn stepped_section_wraps() {
        assert_eq!(stepped_section(0, 4, -1), 3);
        assert_eq!(stepped_section(3, 4, 1), 0);
        assert_eq!(stepped_section(0, 0, 1), 0);
    }
}
