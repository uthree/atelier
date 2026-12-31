//! The context menu: a menu that opens where it was asked for and looks after itself while open.
//!
//! [`crate::Popover`] and [`crate::MenuItem`] draw a menu's surface and rows; a context menu adds
//! what every opened menu needs and each application would otherwise write again: it lays itself
//! over the window at a point, stays inside the window and scrolls when it is taller than it, takes
//! focus so the arrow keys move through its rows, and closes on Escape, on a press outside it and
//! after a row is chosen.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Pixels, Point, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    Window, anchored, deferred, div, prelude::FluentBuilder, px,
};

use crate::overlay::{MenuItem, Popover, menu_separator};
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

type DismissHandler = Rc<dyn Fn(&(), &mut Window, &mut App) + 'static>;

/// The key context of an open [`ContextMenu`].
pub const MENU_CONTEXT: &str = "AtelierMenu";

/// The gap kept between a menu and the window's edges.
const MARGIN: f32 = 8.;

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

    /// Rows, in order.
    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Item));
        self
    }

    /// A rule between two groups of rows.
    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rows = self
            .entries
            .iter()
            .filter(|entry| matches!(entry, Entry::Item(_)))
            .count();
        // One handle per row, kept while the menu is open.
        let state = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "rows".into()),
            cx,
            |_, _| Vec::<FocusHandle>::new(),
        );
        let handles = state.update(cx, |handles, cx| {
            while handles.len() < rows {
                handles.push(cx.focus_handle().tab_stop(true));
            }
            handles.clone()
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
        let surface = Popover::new()
            .id((self.id.clone(), "surface"))
            .min_w(self.min_width)
            .when_some(self.width, |surface, width| surface.w(width))
            .max_w(viewport.width - px(MARGIN * 2.))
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
                    .children(children),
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
    use super::step;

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
}
