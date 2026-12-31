//! The modal dialog: one question the person answers before going on.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Pixels, RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Window, anchored, deferred, div, point, prelude::FluentBuilder, px,
};

use crate::display::Tone;
use crate::focus::{own_handle, selector};
use crate::form::FormField;
use crate::icon::{Icon, IconName};
use crate::motion::appear;
use crate::scrollbar::Scrollbar;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

type DismissHandler = Rc<dyn Fn(&(), &mut Window, &mut App) + 'static>;

/// The key context a dialog's keys run in.
pub const DIALOG_CONTEXT: &str = "AtelierDialog";

/// A modal dialog: a card over a scrim that dims the whole window, so the question it asks is
/// the one thing to answer.
///
/// Draw it while it is open, from anywhere in the window: it lays itself over everything. It
/// takes focus when it appears — the control given to [`Dialog::initial_focus`], usually the
/// safe choice, or else the dialog itself — and Escape or a press on the scrim calls
/// [`Dialog::on_dismiss`]. Put the focus back where it was when you close it.
///
/// Keep the title a question or a verb and its object ("Delete “Verse 2”?"), the body to what
/// the title cannot say, and the actions to two or three, the safe one first.
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    title: SharedString,
    icon: Option<(IconName, Tone)>,
    body: Option<SharedString>,
    items: Vec<DialogItem>,
    field: Option<(SharedString, AnyElement)>,
    error: Option<SharedString>,
    content: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    leading: Vec<AnyElement>,
    width: Pixels,
    initial_focus: Option<FocusHandle>,
    on_dismiss: Option<DismissHandler>,
}

impl Dialog {
    /// A dialog asking `title`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            body: None,
            items: Vec::new(),
            field: None,
            error: None,
            content: Vec::new(),
            actions: Vec::new(),
            leading: Vec::new(),
            width: px(440.),
            initial_focus: None,
            on_dismiss: None,
        }
    }

    /// An icon before the title, in a tone's colour: [`Tone::Warning`] for an approval,
    /// [`Tone::Danger`] for a loss.
    pub fn icon(mut self, icon: IconName, tone: Tone) -> Self {
        self.icon = Some((icon, tone));
        self
    }

    /// What the title cannot say: scope, and whether it can be undone.
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// One line of a list under the body: a part with no sound, a file that is missing. The
    /// list scrolls once it is taller than about eight lines, so a long one never pushes the
    /// actions off the window.
    pub fn item(mut self, item: impl Into<DialogItem>) -> Self {
        self.items.push(item.into());
        self
    }

    /// Several lines of the list; see [`Dialog::item`].
    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<DialogItem>>) -> Self {
        self.items.extend(items.into_iter().map(Into::into));
        self
    }

    /// A labelled field the answer is typed into, usually a [`crate::TextInput`] entity: a name
    /// for a version, a new title. Focus it with [`Dialog::initial_focus`].
    pub fn field(mut self, label: impl Into<SharedString>, field: impl IntoElement) -> Self {
        self.field = Some((label.into(), field.into_any_element()));
        self
    }

    /// What is wrong with what was typed ("A version is already called “Mix 2”"), under the
    /// field. Keep the dialog open and show this instead of closing it on a bad answer.
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Anything else under the body: a command, a diff, a form.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.content.push(child.into_any_element());
        self
    }

    /// A button on the trailing end of the footer. Add the safe choice first and the one the
    /// dialog exists for last, so the last sits in the corner.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// A quieter control on the leading end of the footer, such as "Always allow".
    pub fn leading_action(mut self, action: impl IntoElement) -> Self {
        self.leading.push(action.into_any_element());
        self
    }

    /// The card's width; 440 px by default. It never grows past the window.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    /// Focus this control when the dialog appears, usually the safe choice, so Enter answers
    /// the way that loses nothing.
    pub fn initial_focus(mut self, handle: &FocusHandle) -> Self {
        self.initial_focus = Some(handle.clone());
        self
    }

    /// Called on Escape and on a press outside the card. Without it, the dialog can only be
    /// answered with its actions. It takes `&()` so that `cx.listener(|this, _: &(), window, cx|
    /// ..)` fits.
    pub fn on_dismiss(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let own = own_handle(&self.id, window, cx);
        // Once per appearance: the flag lives in element state, which gpui drops in the first
        // frame the dialog is not drawn, so the next opening takes focus again.
        let first = window.with_global_id(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "opened".into()),
            |global_id, window| {
                window.with_element_state(global_id, |done: Option<bool>, _| (done.is_none(), true))
            },
        );
        if first {
            // After the frame's own start-up focus, which the window root defers the same way.
            let handle = self.initial_focus.clone().unwrap_or_else(|| own.clone());
            window.defer(cx, move |window, cx| window.focus(&handle, cx));
        }

        let scroll = window.with_global_id(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "body-scroll".into()),
            |global_id, window| {
                window.with_element_state(global_id, |handle: Option<ScrollHandle>, _| {
                    let handle = handle.unwrap_or_default();
                    (handle.clone(), handle)
                })
            },
        );

        let theme = cx.theme();
        let colors = &theme.colors;
        let viewport = window.viewport_size();
        // Resolve the width up front before Taffy measures wrapped descriptions: a flex item with
        // only a percentage width and a separate cap can keep the taller height measured at a
        // narrower pass.
        let width = dialog_width(self.width, viewport.width, theme.spacing.xl);
        let max_height = (viewport.height - theme.spacing.xl * 2.).max(px(0.));
        let title = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.spacing.sm)
            .children(
                self.icon
                    .map(|(icon, tone)| Icon::new(icon).size(px(16.)).color(tone.colors(theme).0)),
            )
            .child(
                Label::new(self.title)
                    .size(TextSize::Large)
                    .weight(theme.typography.heading_weight),
            );
        let footer = (!self.actions.is_empty() || !self.leading.is_empty()).then(|| {
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap(theme.spacing.sm)
                .pt(theme.spacing.xs)
                .children(self.leading)
                .child(div().flex_1())
                .children(self.actions)
        });
        let list = (!self.items.is_empty()).then(|| {
            div()
                .id((self.id.clone(), "items"))
                .flex()
                .flex_col()
                .max_h(px(220.))
                .overflow_y_scroll()
                .py(theme.spacing.xs)
                .rounded(theme.shape.radius_md)
                .bg(colors.sunken)
                .border_1()
                .border_color(colors.border)
                .children(self.items.into_iter().map(|item| {
                    let mark = match item.tone {
                        Tone::Neutral => colors.text_faint,
                        tone => tone.colors(theme).0,
                    };
                    div()
                        .flex()
                        .items_start()
                        .gap(theme.spacing.sm)
                        .px(theme.spacing.md)
                        .py(px(3.))
                        .child(
                            div()
                                .flex_none()
                                .mt(px(6.))
                                .size(px(6.))
                                .rounded(px(3.))
                                .bg(mark),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(Label::new(item.text).size(TextSize::Small))
                                .children(item.detail.map(|detail| {
                                    Label::new(detail)
                                        .size(TextSize::XSmall)
                                        .color(TextColor::Faint)
                                })),
                        )
                }))
        });
        let field = self.field.map(|(label, field)| {
            let mut form = FormField::new(label).child(field);
            if let Some(error) = self.error.clone() {
                form = form.error(error);
            }
            form
        });
        let has_body =
            self.body.is_some() || list.is_some() || field.is_some() || !self.content.is_empty();
        // Scroll only the body when a tall form or long copy overflows the viewport, keeping the
        // title and action buttons visible at all times.
        let scroll_body = has_body.then(|| {
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(
                    div()
                        .id((self.id.clone(), "body"))
                        .flex()
                        .flex_col()
                        .gap(theme.spacing.md)
                        .min_h_0()
                        .flex_1()
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .children(self.body.map(|body| {
                            Label::new(body)
                                .size(TextSize::Small)
                                .color(TextColor::Muted)
                        }))
                        .children(list)
                        .children(field)
                        .children(self.content),
                )
                .child(Scrollbar::vertical((self.id.clone(), "scrollbar"), &scroll))
        });
        let card = div()
            .id((self.id.clone(), "card"))
            .track_focus(&own)
            .key_context(DIALOG_CONTEXT)
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(theme.spacing.md)
            .w(width)
            .max_h(max_height)
            .p(theme.spacing.lg)
            .rounded(theme.shape.radius_lg)
            .bg(colors.overlay)
            .border_1()
            .border_color(colors.border)
            .shadow(theme.elevation.high.clone())
            .text_color(colors.text)
            // A press on the card stays on the card.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(title)
            .children(scroll_body)
            .children(footer);
        let card = appear(card, (self.id.clone(), "appear"), cx, |card, delta| {
            card.opacity(delta)
                .mt(px(crate::motion::lerp(8., 0., delta)))
        });

        let dismiss = self.on_dismiss;
        let scrim = selector(div().id(self.id.clone()), &self.id)
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .w(viewport.width)
            .h(viewport.height)
            .bg(colors.scrim)
            .when_some(dismiss.clone(), |scrim, dismiss| {
                scrim.on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                    dismiss(&(), window, cx)
                })
            })
            .when_some(dismiss, |scrim, dismiss| {
                scrim.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        dismiss(&(), window, cx);
                    }
                })
            })
            .child(card);
        deferred(anchored().position(point(px(0.), px(0.))).child(scrim)).with_priority(2)
    }
}

/// One line of a [`Dialog`]'s list: what it is, an optional second line, and a tone for its
/// mark ([`Tone::Warning`] for a part with no sound, [`Tone::Danger`] for a file that is gone).
#[derive(Clone, Debug)]
pub struct DialogItem {
    text: SharedString,
    detail: Option<SharedString>,
    tone: Tone,
}

impl DialogItem {
    /// A line saying `text`.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            detail: None,
            tone: Tone::Neutral,
        }
    }

    /// A quieter second line: a path, a reason.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The colour of the line's mark.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

impl<T: Into<SharedString>> From<T> for DialogItem {
    fn from(text: T) -> Self {
        Self::new(text)
    }
}

/// Resolves a dialog's width against the viewport up front so wrapped text is measured at its
/// final width rather than a narrower intermediate pass.
fn dialog_width(preferred: Pixels, viewport: Pixels, margin: Pixels) -> Pixels {
    let available = (viewport - margin * 2.).max(px(0.));
    preferred.min(available)
}

#[cfg(test)]
mod tests {
    use super::dialog_width;
    use gpui::px;

    #[test]
    fn dialog_width_clamps_to_viewport_margin() {
        assert_eq!(dialog_width(px(440.), px(1200.), px(24.)), px(440.));
        assert_eq!(dialog_width(px(520.), px(480.), px(24.)), px(432.));
        assert_eq!(dialog_width(px(440.), px(32.), px(24.)), px(0.));
    }
}
