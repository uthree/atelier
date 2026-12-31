//! A row of stars a person gives to one of several takes, drafts or results.

use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::controls::{Setter, held};
use crate::focus::{
    CONTROL_CONTEXT, StepBackward, StepForward, StepToEnd, StepToStart, TRACK_CONTEXT, focusable,
};
use crate::icon::{Icon, IconName};
use crate::theme::ActiveTheme;

/// What a press on star `star` (counted from 1) makes the rating, given the rating `current`:
/// that many stars, or none when the press lands on the star the rating already ends at.
pub fn rating_after_press(current: u8, star: u8) -> u8 {
    if current == star { 0 } else { star }
}

/// Stars from none to [`Rating::max`] (5). A press sets the rating at once, with nothing to
/// confirm: pressing the star it already ends at clears it. Once Tab reaches it the arrows step
/// it, Home clears it and End fills it. The stars under the pointer preview what a press gives.
///
/// Listen with [`Rating::on_change`], or leave it to keep its own value:
///
/// ```ignore
/// Rating::new(("take-rating", index), take.stars)
///     .on_change(cx.listener(move |this, stars: &u8, _, cx| {
///         this.takes[index].stars = *stars;
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
pub struct Rating {
    id: ElementId,
    value: u8,
    max: u8,
    size: Pixels,
    label: Option<SharedString>,
    disabled: bool,
    on_change: Option<Setter<u8>>,
}

impl Rating {
    /// A rating of `value` stars.
    pub fn new(id: impl Into<ElementId>, value: u8) -> Self {
        Self {
            id: id.into(),
            value,
            max: 5,
            size: px(16.),
            label: None,
            disabled: false,
            on_change: None,
        }
    }

    /// How many stars there are. Defaults to 5.
    pub fn max(mut self, max: u8) -> Self {
        self.max = max.max(1);
        self
    }

    /// The size of each star. Defaults to 16 px.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    /// What is rated, for the tooltip: "Rate take 2".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show the rating without letting it change.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new number of stars.
    pub fn on_change(mut self, handler: impl Fn(&u8, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Rating {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let max = self.max;
        let given = self.value.min(max);
        let (value, set) = match self.on_change {
            Some(handler) => (given, handler),
            None => held(&self.id, given, window, cx),
        };
        let hovered = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "hovered".into()),
            cx,
            |_, _| None::<u8>,
        );
        let preview = if self.disabled {
            None
        } else {
            *hovered.read(cx)
        };
        let shown = preview.unwrap_or(value);
        let theme = cx.theme().clone();
        let on = theme.colors.warning;
        let off = theme.colors.text_faint;
        let size = self.size;
        let step = move |to: u8| {
            let set = set.clone();
            move |window: &mut Window, cx: &mut App| set(&to.min(max), window, cx)
        };
        let stars = (1..=max).map(|star| {
            let filled = star <= shown;
            let press = step(rating_after_press(value, star));
            let hovered = hovered.clone();
            div()
                .id(ElementId::NamedChild(
                    std::sync::Arc::new(self.id.clone()),
                    format!("star-{star}").into(),
                ))
                .flex_none()
                .when(!self.disabled, |cell| {
                    cell.cursor_pointer()
                        .on_hover(move |inside, _, cx| {
                            hovered.update(cx, |hovered, cx| {
                                if *inside {
                                    *hovered = Some(star);
                                } else if *hovered == Some(star) {
                                    *hovered = None;
                                }
                                cx.notify();
                            })
                        })
                        .on_click(move |_, window, cx| press(window, cx))
                })
                .child(
                    Icon::new(if filled {
                        IconName::Star
                    } else {
                        IconName::StarOutline
                    })
                    .size(size)
                    .color(if filled { on } else { off }),
                )
        });
        let (back, forward, start, end) = (
            step(value.saturating_sub(1)),
            step(value.saturating_add(1)),
            step(0),
            step(max),
        );
        let label = self.label.clone();
        focusable(
            div().id(self.id.clone()),
            &self.id,
            self.disabled,
            theme.shape.radius_sm,
            window,
            cx,
        )
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .when(self.disabled, |row| row.opacity(0.6))
        .when(!self.disabled, |row| {
            row.key_context(format!("{CONTROL_CONTEXT} {TRACK_CONTEXT}").as_str())
                .on_action(move |_: &StepBackward, window, cx| back(window, cx))
                .on_action(move |_: &StepForward, window, cx| forward(window, cx))
                .on_action(move |_: &StepToStart, window, cx| start(window, cx))
                .on_action(move |_: &StepToEnd, window, cx| end(window, cx))
        })
        .when_some(label, |row, label| {
            let text: SharedString = format!("{label}: {value}/{max}").into();
            row.tooltip(move |window, cx| crate::Tooltip::new(text.clone()).build(window, cx))
        })
        .children(stars)
    }
}

#[cfg(test)]
mod tests {
    use super::rating_after_press;

    #[test]
    fn pressing_the_last_lit_star_clears_the_rating() {
        assert_eq!(rating_after_press(0, 3), 3);
        assert_eq!(rating_after_press(3, 5), 5);
        assert_eq!(rating_after_press(3, 1), 1);
        assert_eq!(rating_after_press(3, 3), 0);
    }
}
