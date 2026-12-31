//! Ordered processing chains: slots that can be bypassed, reordered by drag and drop, and
//! disclosed inline to edit their parameters in place.
//!
//! Designed for effect chains, performance transform stacks, filter layers and similar pipelines
//! where order matters and inspecting one slot should not require leaving the inspector.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, ClickEvent, ElementId, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::button::{Button, ButtonVariant, ControlSize};
use crate::display::StatusDot;
use crate::focus::{focusable, selector};
use crate::icon::IconName;
use crate::motion::chevron;
use crate::strings::ActiveStrings;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

type ToggleHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type ReorderHandler = Rc<dyn Fn(&(usize, isize), &mut Window, &mut App) + 'static>;

/// Payload carried by a dragged [`ChainSlot`] inside one [`ChainList`].
#[derive(Clone, Debug, PartialEq, Eq)]
struct DraggedSlot {
    chain_id: ElementId,
    from: usize,
    label: SharedString,
}

/// Computes the signed index delta required to move `held` onto `over` (or to the end of `chain`
/// when `over` is `None`).
///
/// Returns `None` when nothing should move: `held` is not in `chain`, `over` belongs to another
/// chain, or the destination equals the starting position.
pub fn reorder_delta<T: PartialEq>(chain: &[T], held: T, over: Option<T>) -> Option<isize> {
    let from = chain.iter().position(|slot| *slot == held)?;
    let to = match over {
        Some(slot) => chain.iter().position(|candidate| *candidate == slot)?,
        None => chain.len().checked_sub(1)?,
    };
    (to != from).then(|| to as isize - from as isize)
}

/// One processing slot in a [`ChainList`]: a header with disclosure chevron, bypass toggle,
/// name and optional trailing actions, plus an inline body shown while open.
pub struct ChainSlot {
    id: ElementId,
    label: SharedString,
    enabled: bool,
    open: bool,
    body: Option<AnyElement>,
    actions: Vec<AnyElement>,
    on_toggle_open: Option<ToggleHandler>,
    on_toggle_enabled: Option<ToggleHandler>,
}

impl ChainSlot {
    /// A slot named `label`, enabled and closed by default.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            enabled: true,
            open: false,
            body: None,
            actions: Vec::new(),
            on_toggle_open: None,
            on_toggle_enabled: None,
        }
    }

    /// Whether the slot is active in the signal path (`false` draws it bypassed/muted).
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Whether the slot's inline parameter body is expanded.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Inline controls shown under the header while [`ChainSlot::open`] is true.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// A trailing button in the slot's header (for example pop-out window or context menu).
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Called when the person presses the chevron or slot name to expand or collapse inline
    /// parameters.
    pub fn on_toggle_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_open = Some(Rc::new(handler));
        self
    }

    /// Gives the slot a bypass button before its name, called when pressed.
    pub fn on_toggle_enabled(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_enabled = Some(Rc::new(handler));
        self
    }
}

/// An ordered stack of [`ChainSlot`]s with drag-and-drop reordering, per-slot bypass, inline
/// parameter disclosure and an optional trailing add slot.
///
/// ```ignore
/// ChainList::new("effects")
///     .slots(self.effects.iter().enumerate().map(|(i, fx)| {
///         ChainSlot::new(("fx", fx.id), &fx.name)
///             .enabled(fx.enabled)
///             .open(self.expanded.contains(&fx.id))
///             .on_toggle_enabled(cx.listener(move |this, _, _, cx| this.toggle_fx(fx.id, cx)))
///             .on_toggle_open(cx.listener(move |this, _, _, cx| this.toggle_open(fx.id, cx)))
///             .body(fx.controls())
///     }))
///     .add_label("Add effect…")
///     .on_add(cx.listener(|this, _, window, cx| this.open_effect_menu(window, cx)))
///     .on_reorder(cx.listener(|this, &(from, delta), _, cx| this.move_fx(from, delta, cx)))
/// ```
#[derive(IntoElement)]
pub struct ChainList {
    id: ElementId,
    slots: Vec<ChainSlot>,
    add_label: Option<SharedString>,
    empty: Option<SharedString>,
    on_add: Option<ToggleHandler>,
    on_reorder: Option<ReorderHandler>,
}

impl ChainList {
    /// An empty processing chain.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            slots: Vec::new(),
            add_label: None,
            empty: None,
            on_add: None,
            on_reorder: None,
        }
    }

    /// Appends one slot.
    pub fn slot(mut self, slot: ChainSlot) -> Self {
        self.slots.push(slot);
        self
    }

    /// Appends several slots in processing order.
    pub fn slots(mut self, slots: impl IntoIterator<Item = ChainSlot>) -> Self {
        self.slots.extend(slots);
        self
    }

    /// Label for the trailing empty slot that adds an item. Defaults to [`crate::Strings::add`].
    pub fn add_label(mut self, label: impl Into<SharedString>) -> Self {
        self.add_label = Some(label.into());
        self
    }

    /// Message shown when the chain has no slots.
    pub fn empty(mut self, empty: impl Into<SharedString>) -> Self {
        self.empty = Some(empty.into());
        self
    }

    /// Shows the trailing empty add slot and calls `handler` when pressed.
    pub fn on_add(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }

    /// Enables drag-and-drop reordering across this chain's slots. Called with `(from_index,
    /// signed_delta)` as computed by [`reorder_delta`].
    pub fn on_reorder(
        mut self,
        handler: impl Fn(&(usize, isize), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ChainList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let strings = cx.strings().clone();
        let colors = &theme.colors;
        let chain_id = self.id.clone();
        let slot_count = self.slots.len();
        let reorder = self.on_reorder.clone();
        let indices: Vec<usize> = (0..slot_count).collect();

        let rows = self
            .slots
            .into_iter()
            .enumerate()
            .map(|(index, slot)| {
                let open = slot.open;
                let enabled = slot.enabled;
                let can_open = slot.on_toggle_open.is_some() || slot.body.is_some();
                let toggle_open = slot.on_toggle_open;
                let toggle_enabled = slot.on_toggle_enabled;
                let label_for_drag = slot.label.clone();

                let bypass = toggle_enabled.map(|handler| {
                    let tip = if enabled {
                        strings.bypass.clone()
                    } else {
                        strings.enable.clone()
                    };
                    let dot_color = if enabled {
                        colors.accent
                    } else {
                        colors.text_disabled
                    };
                    let bypass_id = ElementId::NamedChild(
                        std::sync::Arc::new(slot.id.clone()),
                        "bypass".into(),
                    );
                    focusable(
                        div().id(bypass_id.clone()),
                        &bypass_id,
                        false,
                        theme.shape.radius_xs,
                        window,
                        cx,
                    )
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(18.))
                    .rounded(theme.shape.radius_xs)
                    .hover({
                        let hover = colors.hover;
                        move |style| style.bg(hover)
                    })
                    .child(StatusDot::new(dot_color).size(px(7.)))
                    .tooltip(move |window, cx| crate::Tooltip::new(tip.clone()).build(window, cx))
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |event, window, cx| handler(event, window, cx))
                });

                let chevron_el = can_open.then(|| {
                    chevron(
                        (slot.id.clone(), "chevron"),
                        open,
                        px(11.),
                        if enabled {
                            colors.text_muted
                        } else {
                            colors.text_disabled
                        },
                        window,
                        cx,
                    )
                });

                let header_id =
                    ElementId::NamedChild(std::sync::Arc::new(slot.id.clone()), "header".into());
                let title_btn = focusable(
                    div().id(header_id.clone()),
                    &header_id,
                    toggle_open.is_none(),
                    theme.shape.radius_xs,
                    window,
                    cx,
                )
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(theme.spacing.xs)
                .h(theme.density.control_sm)
                .px(theme.spacing.xs)
                .rounded(theme.shape.radius_xs)
                .text_size(theme.typography.size_sm)
                .font_weight(theme.typography.label_weight)
                .text_color(if enabled {
                    colors.text
                } else {
                    colors.text_faint
                })
                .children(chevron_el)
                .child(div().flex_1().min_w_0().truncate().child(slot.label))
                .when_some(toggle_open, |el, handler| {
                    let hover = colors.hover;
                    el.hover(move |style| style.bg(hover))
                        .on_click(move |event, window, cx| handler(event, window, cx))
                });

                let header = div()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.xxs)
                    .min_w_0()
                    .px(theme.spacing.xs)
                    .py(theme.spacing.xxs)
                    .children(bypass)
                    .child(title_btn)
                    .children(slot.actions);

                let body = (open && slot.body.is_some()).then(|| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme.spacing.sm)
                        .px(theme.spacing.sm)
                        .pb(theme.spacing.sm)
                        .pt(theme.spacing.xs)
                        .border_t_1()
                        .border_color(colors.separator)
                        .children(slot.body)
                });

                let mut card = selector(div().id(slot.id.clone()), &slot.id)
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .rounded(theme.shape.radius_sm)
                    .bg(if open { colors.sunken } else { colors.elevated })
                    .border_1()
                    .border_color(if open { colors.accent } else { colors.border })
                    .when(!enabled, |card| card.opacity(0.72))
                    .child(header)
                    .children(body);

                if let Some(reorder) = reorder.clone() {
                    let drag_chain = chain_id.clone();
                    let over_chain = chain_id.clone();
                    let drop_chain = chain_id.clone();
                    let drop_indices = indices.clone();
                    let accent = colors.accent;
                    let wash = colors.accent_wash;
                    card = card
                        .on_drag(
                            DraggedSlot {
                                chain_id: drag_chain,
                                from: index,
                                label: label_for_drag,
                            },
                            |dragged, _, _, cx| {
                                let label = dragged.label.clone();
                                cx.new(|_| DragGhost { label })
                            },
                        )
                        .drag_over::<DraggedSlot>(move |style, dragged, _, _| {
                            if dragged.chain_id == over_chain && dragged.from != index {
                                style.border_color(accent).bg(wash)
                            } else {
                                style
                            }
                        })
                        .on_drop(move |dragged: &DraggedSlot, window, cx| {
                            if dragged.chain_id != drop_chain {
                                return;
                            }
                            if let Some(delta) =
                                reorder_delta(&drop_indices, dragged.from, Some(index))
                            {
                                reorder(&(dragged.from, delta), window, cx);
                            }
                        });
                }
                card
            })
            .collect::<Vec<_>>();

        let empty = self.empty.filter(|_| slot_count == 0).map(|empty| {
            Label::new(empty)
                .size(TextSize::Small)
                .color(TextColor::Muted)
        });

        let add_slot = self.on_add.map(|on_add| {
            let label = self.add_label.unwrap_or_else(|| strings.add.clone());
            let mut slot = div()
                .id((chain_id.clone(), "add-slot"))
                .flex()
                .items_center()
                .rounded(theme.shape.radius_sm)
                .border_1()
                .border_dashed()
                .border_color(colors.border)
                .child(
                    Button::new((chain_id.clone(), "add"), label)
                        .icon(IconName::Plus)
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        .full_width()
                        .on_click(move |event, window, cx| on_add(event, window, cx)),
                );
            if let Some(reorder) = reorder {
                let over_chain = chain_id.clone();
                let drop_chain = chain_id.clone();
                let drop_indices = indices;
                let accent = colors.accent;
                let wash = colors.accent_wash;
                slot = slot
                    .drag_over::<DraggedSlot>(move |style, dragged, _, _| {
                        if dragged.chain_id == over_chain {
                            style.border_color(accent).bg(wash)
                        } else {
                            style
                        }
                    })
                    .on_drop(move |dragged: &DraggedSlot, window, cx| {
                        if dragged.chain_id != drop_chain {
                            return;
                        }
                        if let Some(delta) = reorder_delta(&drop_indices, dragged.from, None) {
                            reorder(&(dragged.from, delta), window, cx);
                        }
                    });
            }
            slot
        });

        selector(div().id(self.id.clone()), &self.id)
            .flex()
            .flex_col()
            .gap(theme.spacing.xs)
            .min_w_0()
            .children(rows)
            .children(empty)
            .children(add_slot)
    }
}

/// Floating pill shown under the pointer while dragging a [`ChainSlot`].
struct DragGhost {
    label: SharedString,
}

impl gpui::Render for DragGhost {
    fn render(&mut self, _window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(theme.spacing.sm)
            .py(theme.spacing.xs)
            .rounded(theme.shape.radius_sm)
            .bg(theme.colors.overlay)
            .border_1()
            .border_color(theme.colors.accent)
            .shadow(theme.elevation.medium.clone())
            .text_size(theme.typography.size_sm)
            .text_color(theme.colors.text)
            .child(self.label.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::reorder_delta;

    #[test]
    fn reorder_delta_computes_moves_and_ignores_noops() {
        let chain = [10, 20, 30, 40];
        assert_eq!(reorder_delta(&chain, 10, Some(30)), Some(2));
        assert_eq!(reorder_delta(&chain, 40, Some(10)), Some(-3));
        assert_eq!(reorder_delta(&chain, 20, None), Some(2));
        assert_eq!(reorder_delta(&chain, 40, None), None);
        assert_eq!(reorder_delta(&chain, 20, Some(20)), None);
        assert_eq!(reorder_delta(&chain, 99, Some(20)), None);
        assert_eq!(reorder_delta(&chain, 10, Some(99)), None);
        assert_eq!(reorder_delta::<usize>(&[], 0, None), None);
    }
}
