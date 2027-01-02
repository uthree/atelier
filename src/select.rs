//! Single-selection dropdown (`Select`): a form control for choosing one value from a list that
//! is too long for a [`crate::SegmentedControl`].
//!
//! Supports optional per-option detail lines, keyboard navigation (`Enter`/`Space` to open and
//! confirm, `Up`/`Down`/`Home`/`End` to move, `Escape`/`Tab` to close), automatic scroll-to-item,
//! and 900 ms resetting type-ahead search with cycling.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Pixels, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window, anchored, canvas, deferred, div, point,
    prelude::FluentBuilder, px,
};

use crate::button::{Button, ControlSize};
use crate::icon::{Icon, IconName};
use crate::overlay::Popover;
use crate::scrollbar::Scrollbar;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

/// Type-ahead buffer reset window (matches Auris Studio's dropdown behaviour).
pub const TYPEAHEAD_RESET: Duration = Duration::from_millis(900);

/// Key context of an open [`Select`] popup.
pub const SELECT_CONTEXT: &str = "AtelierSelect";

/// One option inside a [`Select`] dropdown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectOption<T> {
    /// Value handed back when chosen.
    pub value: T,
    /// Primary label shown in the trigger and popup list.
    pub label: SharedString,
    /// Optional secondary detail line shown below `label` in the popup.
    pub detail: Option<SharedString>,
    /// Whether this option can be selected.
    pub enabled: bool,
}

impl<T> SelectOption<T> {
    /// Creates an enabled option with `value` and `label`.
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            detail: None,
            enabled: true,
        }
    }

    /// Adds a muted detail line beneath the label inside the dropdown popup.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let detail = detail.into();
        self.detail = (!detail.is_empty()).then_some(detail);
        self
    }

    /// Disables this option so it cannot be selected or stepped onto.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.enabled = !disabled;
        self
    }
}

/// Pure type-ahead matcher: finds the next enabled option whose label starts with `query`
/// (case-insensitive), starting after `after` and wrapping around. Falls back to substring match
/// if no prefix matches.
pub fn typeahead_match<T>(
    options: &[SelectOption<T>],
    query: &str,
    after: Option<usize>,
) -> Option<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() || options.is_empty() {
        return None;
    }
    let len = options.len();
    let start = after.map(|i| (i + 1) % len).unwrap_or(0);

    for offset in 0..len {
        let idx = (start + offset) % len;
        if options[idx].enabled && options[idx].label.to_lowercase().starts_with(&q) {
            return Some(idx);
        }
    }
    for offset in 0..len {
        let idx = (start + offset) % len;
        if options[idx].enabled && options[idx].label.to_lowercase().contains(&q) {
            return Some(idx);
        }
    }
    None
}

/// Steps to the next enabled option index in `options`.
pub fn step_option<T>(
    options: &[SelectOption<T>],
    current: Option<usize>,
    delta: isize,
) -> Option<usize> {
    let enabled: Vec<usize> = options
        .iter()
        .enumerate()
        .filter_map(|(i, opt)| opt.enabled.then_some(i))
        .collect();
    if enabled.is_empty() {
        return None;
    }
    let Some(cur) = current else {
        return if delta >= 0 {
            enabled.first().copied()
        } else {
            enabled.last().copied()
        };
    };
    let pos = enabled.iter().position(|&i| i == cur).unwrap_or(0);
    let next = ((pos as isize + delta).rem_euclid(enabled.len() as isize)) as usize;
    enabled.get(next).copied()
}

struct SelectState {
    open: bool,
    highlighted: Option<usize>,
    trigger_bounds: Option<Bounds<Pixels>>,
    scroll: ScrollHandle,
    popup_focus: FocusHandle,
    trigger_focus: FocusHandle,
    typeahead: String,
    last_typed: Option<Instant>,
}

impl SelectState {
    fn new(cx: &mut App) -> Self {
        Self {
            open: false,
            highlighted: None,
            trigger_bounds: None,
            scroll: ScrollHandle::new(),
            popup_focus: cx.focus_handle(),
            trigger_focus: cx.focus_handle(),
            typeahead: String::new(),
            last_typed: None,
        }
    }

    fn push_typeahead(&mut self, ch: &str, now: Instant) -> (&str, bool) {
        let expired = self
            .last_typed
            .is_none_or(|prev| now.duration_since(prev) > TYPEAHEAD_RESET);
        let cycle = !expired && self.typeahead.eq_ignore_ascii_case(ch);
        if expired {
            self.typeahead.clear();
        }
        if !cycle {
            self.typeahead.push_str(ch);
        }
        self.last_typed = Some(now);
        (&self.typeahead, cycle)
    }
}

type SelectHandler<T> = Rc<dyn Fn(&T, &mut Window, &mut App) + 'static>;

/// A single-selection dropdown form control with keyboard navigation and type-ahead search.
#[derive(IntoElement)]
pub struct Select<T: Clone + PartialEq + 'static> {
    id: ElementId,
    options: Vec<SelectOption<T>>,
    selected: Option<T>,
    placeholder: SharedString,
    size: ControlSize,
    disabled: bool,
    full_width: bool,
    max_height: Pixels,
    on_change: Option<SelectHandler<T>>,
}

impl<T: Clone + PartialEq + 'static> Select<T> {
    /// Creates a select control with `id` and `options`.
    pub fn new(id: impl Into<ElementId>, options: Vec<SelectOption<T>>) -> Self {
        Self {
            id: id.into(),
            options,
            selected: None,
            placeholder: "Select…".into(),
            size: ControlSize::default(),
            disabled: false,
            full_width: false,
            max_height: px(280.),
            on_change: None,
        }
    }

    /// Sets the currently selected value.
    pub fn selected(mut self, value: T) -> Self {
        self.selected = Some(value);
        self
    }

    /// Sets an optional selected value.
    pub fn maybe_selected(mut self, value: Option<T>) -> Self {
        self.selected = value;
        self
    }

    /// Placeholder shown when no option matches the current value.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Control height tier.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Disables interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Stretches the trigger button to fill its container width.
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Maximum popup list height before scrolling.
    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = height;
        self
    }

    /// Called when the user selects an option.
    pub fn on_change(mut self, handler: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Select<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| SelectState::new(cx));
        let theme = cx.theme().clone();
        let selected_index = self
            .selected
            .as_ref()
            .and_then(|val| self.options.iter().position(|opt| &opt.value == val));
        let trigger_label = selected_index
            .and_then(|idx| self.options.get(idx))
            .map(|opt| opt.label.clone())
            .unwrap_or_else(|| self.placeholder.clone());

        let is_open = state.read(cx).open;
        let highlighted = state.read(cx).highlighted;
        let trigger_focus = state.read(cx).trigger_focus.clone();
        let popup_focus = state.read(cx).popup_focus.clone();
        let scroll = state.read(cx).scroll.clone();
        let trigger_bounds = state.read(cx).trigger_bounds;

        let id_base = self.id.clone();
        let state_click = state.clone();
        let disabled = self.disabled;

        let mut trigger_btn = Button::new(
            ElementId::Name(format!("{id_base}-trigger").into()),
            trigger_label,
        )
        .size(self.size)
        .icon_after(if is_open {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        })
        .disabled(disabled)
        .track_focus(&trigger_focus);

        if self.full_width {
            trigger_btn = trigger_btn.full_width();
        }
        if !disabled {
            trigger_btn = trigger_btn.on_click(move |_, window, cx| {
                state_click.update(cx, |s, cx| {
                    s.open = !s.open;
                    if s.open {
                        s.highlighted = selected_index;
                        s.typeahead.clear();
                        if let Some(idx) = selected_index {
                            s.scroll.scroll_to_item(idx);
                        }
                        window.focus(&s.popup_focus, cx);
                    } else {
                        window.focus(&s.trigger_focus, cx);
                    }
                    cx.notify();
                });
            });
        }

        let state_bounds = state.clone();
        let mut container = div()
            .relative()
            .when(self.full_width, |el| el.w_full())
            .child(trigger_btn)
            .child(
                canvas(
                    move |bounds, _, cx| {
                        state_bounds.update(cx, |s, _| {
                            s.trigger_bounds = Some(bounds);
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );

        if is_open && !disabled {
            let options_rc = Rc::new(self.options);
            let on_change = self.on_change.clone();
            let width = trigger_bounds
                .map(|b| b.size.width.max(px(180.)))
                .unwrap_or(px(220.));
            let origin = trigger_bounds
                .map(|b| {
                    let viewport = window.viewport_size();
                    let below = b.origin.y + b.size.height + px(4.);
                    let space_below = viewport.height - below - px(8.);
                    let y = if space_below >= px(120.) || b.origin.y < self.max_height {
                        below
                    } else {
                        (b.origin.y - self.max_height - px(4.)).max(px(8.))
                    };
                    let x = b
                        .origin
                        .x
                        .max(px(8.))
                        .min((viewport.width - width - px(8.)).max(px(8.)));
                    point(x, y)
                })
                .unwrap_or_else(|| point(px(12.), px(48.)));

            let mut list = div()
                .id(ElementId::Name(format!("{id_base}-list").into()))
                .flex()
                .flex_col()
                .max_h(self.max_height)
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .p(px(4.));

            for (idx, opt) in options_rc.iter().enumerate() {
                let is_selected = selected_index == Some(idx);
                let is_highlighted = highlighted == Some(idx);
                let state_pick = state.clone();
                let on_change_pick = on_change.clone();
                let val = opt.value.clone();

                let row = div()
                    .id(ElementId::Name(format!("{id_base}-opt-{idx}").into()))
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(theme.shape.radius_sm)
                    .bg(if is_highlighted {
                        theme.colors.hover
                    } else if is_selected {
                        theme.colors.selected
                    } else {
                        gpui::transparent_black()
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(opt.enabled, |row| {
                        row.cursor_pointer()
                            .hover(|s| s.bg(theme.colors.hover))
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                cx.stop_propagation();
                                state_pick.update(cx, |s, cx| {
                                    s.open = false;
                                    window.focus(&s.trigger_focus, cx);
                                    cx.notify();
                                });
                                if let Some(cb) = &on_change_pick {
                                    cb(&val, window, cx);
                                }
                            })
                    })
                    .when(!opt.enabled, |row| row.opacity(0.45))
                    .child(
                        div()
                            .w(px(14.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(is_selected, |el| {
                                el.child(
                                    Icon::new(IconName::Check)
                                        .size(px(12.))
                                        .color(theme.colors.accent_text),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .child(Label::new(opt.label.clone()).size(TextSize::Small).color(
                                if opt.enabled {
                                    TextColor::Default
                                } else {
                                    TextColor::Muted
                                },
                            ))
                            .when_some(opt.detail.clone(), |col, detail| {
                                col.child(
                                    Label::new(detail)
                                        .size(TextSize::XSmall)
                                        .color(TextColor::Muted),
                                )
                            }),
                    );
                list = list.child(row);
            }

            let state_dismiss = state.clone();
            let state_key = state.clone();
            let options_key = options_rc.clone();
            let on_change_key = on_change.clone();

            let popup_surface = Popover::new()
                .p(px(0.))
                .w(width)
                .child(
                    div()
                        .relative()
                        .w_full()
                        .child(list)
                        .child(Scrollbar::vertical(
                            ElementId::Name(format!("{id_base}-bar").into()),
                            &scroll,
                        )),
                )
                .into_element();

            let overlay = deferred(
                div()
                    .id(ElementId::Name(format!("{id_base}-overlay").into()))
                    .key_context(SELECT_CONTEXT)
                    .track_focus(&popup_focus)
                    .occlude()
                    .absolute()
                    .inset_0()
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        let key = event.keystroke.key.as_str();
                        match key {
                            "escape" | "tab" => {
                                state_key.update(cx, |s, cx| {
                                    s.open = false;
                                    window.focus(&s.trigger_focus, cx);
                                    cx.notify();
                                });
                            }
                            "down" => {
                                state_key.update(cx, |s, cx| {
                                    s.highlighted = step_option(&options_key, s.highlighted, 1);
                                    if let Some(idx) = s.highlighted {
                                        s.scroll.scroll_to_item(idx);
                                    }
                                    cx.notify();
                                });
                            }
                            "up" => {
                                state_key.update(cx, |s, cx| {
                                    s.highlighted = step_option(&options_key, s.highlighted, -1);
                                    if let Some(idx) = s.highlighted {
                                        s.scroll.scroll_to_item(idx);
                                    }
                                    cx.notify();
                                });
                            }
                            "home" => {
                                state_key.update(cx, |s, cx| {
                                    s.highlighted = step_option(&options_key, None, 1);
                                    if let Some(idx) = s.highlighted {
                                        s.scroll.scroll_to_item(idx);
                                    }
                                    cx.notify();
                                });
                            }
                            "end" => {
                                state_key.update(cx, |s, cx| {
                                    s.highlighted = step_option(&options_key, None, -1);
                                    if let Some(idx) = s.highlighted {
                                        s.scroll.scroll_to_item(idx);
                                    }
                                    cx.notify();
                                });
                            }
                            "enter" | "space" => {
                                let chosen = state_key.read(cx).highlighted.and_then(|idx| {
                                    options_key
                                        .get(idx)
                                        .filter(|opt| opt.enabled)
                                        .map(|opt| opt.value.clone())
                                });
                                state_key.update(cx, |s, cx| {
                                    s.open = false;
                                    window.focus(&s.trigger_focus, cx);
                                    cx.notify();
                                });
                                if let (Some(val), Some(cb)) = (chosen, &on_change_key) {
                                    cb(&val, window, cx);
                                }
                            }
                            _ => {
                                if !event.keystroke.modifiers.control
                                    && !event.keystroke.modifiers.platform
                                    && !event.keystroke.modifiers.alt
                                    && let Some(ch) = event.keystroke.key_char.as_deref()
                                    && ch.chars().any(|c| !c.is_control())
                                {
                                    state_key.update(cx, |s, cx| {
                                        let cur = s.highlighted;
                                        let (query, cycle) = s.push_typeahead(ch, Instant::now());
                                        let after = if cycle { cur } else { None };
                                        if let Some(idx) =
                                            typeahead_match(&options_key, query, after)
                                        {
                                            s.highlighted = Some(idx);
                                            s.scroll.scroll_to_item(idx);
                                        }
                                        cx.notify();
                                    });
                                }
                            }
                        }
                    })
                    .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                        state_dismiss.update(cx, |s, cx| {
                            s.open = false;
                            window.focus(&s.trigger_focus, cx);
                            cx.notify();
                        });
                    })
                    .child(
                        anchored().position(origin).child(
                            div()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .child(popup_surface),
                        ),
                    ),
            )
            .with_priority(2);

            container = container.child(overlay);
        }

        container
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_options() -> Vec<SelectOption<&'static str>> {
        vec![
            SelectOption::new("en", "English"),
            SelectOption::new("fr", "French").disabled(true),
            SelectOption::new("ja", "Japanese").detail("日本語"),
            SelectOption::new("ja2", "Japanese (Kansai)"),
        ]
    }

    #[test]
    fn typeahead_matches_prefix_and_cycles() {
        let opts = sample_options();
        assert_eq!(typeahead_match(&opts, "j", None), Some(2));
        assert_eq!(typeahead_match(&opts, "j", Some(2)), Some(3));
        assert_eq!(typeahead_match(&opts, "j", Some(3)), Some(2));
        // Skips disabled "French".
        assert_eq!(typeahead_match(&opts, "f", None), None);
        // Substring fallback.
        assert_eq!(typeahead_match(&opts, "kansai", None), Some(3));
    }

    #[test]
    fn step_option_skips_disabled_and_wraps() {
        let opts = sample_options();
        assert_eq!(step_option(&opts, Some(0), 1), Some(2));
        assert_eq!(step_option(&opts, Some(3), 1), Some(0));
        assert_eq!(step_option(&opts, Some(0), -1), Some(3));
    }
}
