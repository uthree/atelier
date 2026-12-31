//! The agent's side panel and the chrome that opens it.

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder, px, relative,
};

use super::transcript::agent_avatar;
use super::{AgentStatus, AgentStatusLabel};
use crate::button::Button;
use crate::focus::focusable;
use crate::icon::{Icon, IconName, IconSource};
use crate::motion::{lerp, looping};
use crate::strings::ActiveStrings;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

/// How wide the composer stands in an empty conversation.
const CENTRED_WIDTH: f32 = 640.;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// The side panel: a header with the conversation's title and status, a scrolling transcript,
/// and the composer pinned to the bottom.
///
/// While the agent works, a thin gradient runs along the panel's top edge — the one ambient
/// signal that something is happening off-screen in the transcript.
#[derive(IntoElement)]
pub struct AgentPanel {
    id: ElementId,
    title: SharedString,
    status: AgentStatus,
    status_detail: Option<SharedString>,
    logo: Option<IconSource>,
    actions: Vec<AnyElement>,
    transcript: Vec<AnyElement>,
    chat: Option<AnyElement>,
    composer: Option<AnyElement>,
    empty: Option<AnyElement>,
    centred: bool,
    heading: Option<SharedString>,
    hint: Option<SharedString>,
    on_close: Option<ClickHandler>,
}

impl AgentPanel {
    /// A panel.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status: AgentStatus::Idle,
            status_detail: None,
            logo: None,
            actions: Vec::new(),
            transcript: Vec::new(),
            chat: None,
            composer: None,
            empty: None,
            centred: false,
            heading: None,
            hint: None,
            on_close: None,
        }
    }

    /// The agent's state.
    pub fn status(mut self, status: AgentStatus) -> Self {
        self.status = status;
        self
    }

    /// Words after the state.
    pub fn status_detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.status_detail = Some(detail.into());
        self
    }

    /// The header's avatar as the provider's mark — a [`crate::ProviderLogo`] — instead of the
    /// agent's gradient.
    pub fn logo(mut self, logo: impl Into<IconSource>) -> Self {
        self.logo = Some(logo.into());
        self
    }

    /// A header action: new conversation, history.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// One transcript row.
    pub fn entry(mut self, entry: impl IntoElement) -> Self {
        self.transcript.push(entry.into_any_element());
        self
    }

    /// Put a conversation view — usually an `Entity<`[`super::ChatView`]`>` — where the
    /// transcript goes. It scrolls itself and follows the conversation, so rows given with
    /// [`AgentPanel::entry`] and the empty state are left out.
    pub fn chat(mut self, chat: impl IntoElement) -> Self {
        self.chat = Some(chat.into_any_element());
        self
    }

    /// What to show when the transcript is empty: suggestions, or a notice while it loads.
    pub fn empty_state(mut self, empty: impl IntoElement) -> Self {
        self.empty = Some(empty.into_any_element());
        self
    }

    /// Say the conversation has no messages yet: the composer stands in the middle of the panel,
    /// under [`AgentPanel::heading`] if there is one, with the empty state (suggestions, a
    /// loading or error notice) below it. Pass `false` once the first message is sent and the
    /// composer goes back to the foot of the transcript.
    ///
    /// Only the application knows when a [`super::ChatView`] is empty, so this is not inferred.
    pub fn centred(mut self, empty: bool) -> Self {
        self.centred = empty;
        self
    }

    /// A heading over the centred composer: what this conversation is for ("Arrange this
    /// song"), never a greeting. Shown only while [`AgentPanel::centred`].
    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// A line under the heading: what the agent can do here.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// The composer, usually [`super::Composer`].
    pub fn composer(mut self, composer: impl IntoElement) -> Self {
        self.composer = Some(composer.into_any_element());
        self
    }

    /// Show a close button and call this on it.
    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for AgentPanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let running = self.status == AgentStatus::Running;
        let [from, middle, to] = colors.agent_gradient;
        let close = self.on_close.map(|handler| {
            Button::icon_only((self.id.clone(), "close"), IconName::SidebarRight)
                .tooltip(cx.strings().hide_assistant.clone())
                .on_click(handler)
        });
        let mut status = AgentStatusLabel::new(self.status);
        if let Some(detail) = self.status_detail {
            status = status.detail(detail);
        }
        let empty = self.transcript.is_empty();
        // An empty conversation is a question waiting to be asked: the composer stands in the
        // middle, under its heading, and the transcript's place (with the empty state) is below.
        let centred = self.centred;
        let heading = (centred && (self.heading.is_some() || self.hint.is_some())).then(|| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .text_center()
                .gap(theme.spacing.xs)
                .px(theme.spacing.lg)
                .pb(theme.spacing.lg)
                .children(
                    self.heading
                        .map(|heading| Label::new(heading).size(TextSize::XLarge).heading_weight()),
                )
                .children(self.hint.map(|hint| {
                    Label::new(hint)
                        .size(TextSize::Small)
                        .color(TextColor::Muted)
                }))
        });
        let mut composer = self.composer;
        let centred_composer = centred.then(|| composer.take()).flatten().map(|composer| {
            div()
                .flex_none()
                .w_full()
                .max_w(px(CENTRED_WIDTH))
                .mx_auto()
                .px(theme.spacing.lg)
                .child(composer)
        });

        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(colors.surface)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(theme.spacing.sm)
                    .h(theme.density.toolbar)
                    .px(theme.spacing.md)
                    .border_b_1()
                    .border_color(colors.border)
                    .child(agent_avatar(self.logo).size(px(22.)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Label::new(self.title)
                                    .weight(theme.typography.label_weight)
                                    .truncate(),
                            )
                            .child(status),
                    )
                    .children(self.actions)
                    .children(close),
            )
            .when(running, |panel| {
                panel.child(
                    div()
                        .absolute()
                        .top(theme.density.toolbar - px(1.))
                        .left_0()
                        .right_0()
                        .h(px(2.))
                        .flex()
                        .child(div().flex_1().h_full().bg(linear_gradient(
                            90.,
                            linear_color_stop(from, 0.),
                            linear_color_stop(middle, 1.),
                        )))
                        .child(div().flex_1().h_full().bg(linear_gradient(
                            90.,
                            linear_color_stop(middle, 0.),
                            linear_color_stop(to, 1.),
                        )))
                        .overflow_hidden()
                        // A light passes along the edge, so "working" reads even from the
                        // corner of the eye.
                        .child(looping(
                            div().absolute().top_0().bottom_0().w(relative(0.25)).bg(
                                linear_gradient(
                                    90.,
                                    linear_color_stop(gpui::white().opacity(0.), 0.),
                                    linear_color_stop(gpui::white().opacity(0.85), 1.),
                                ),
                            ),
                            (self.id.clone(), "sheen"),
                            theme.motion.slow,
                            -1.,
                            cx,
                            |band, delta| band.left(relative(lerp(-0.25, 1., delta))),
                        )),
                )
            })
            .when(centred, |panel| {
                panel
                    .child(div().flex_1().min_h(theme.spacing.xl))
                    .children(heading)
                    .children(centred_composer)
            })
            .map(|panel| match self.chat {
                Some(chat) => panel.child(div().flex().flex_col().flex_1().min_h_0().child(chat)),
                None => panel.child(
                    div()
                        .id((self.id.clone(), "transcript"))
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(theme.density.panel_padding)
                        .py(theme.spacing.lg)
                        .gap(theme.spacing.lg)
                        .children(self.transcript)
                        .when(empty, |body| body.children(self.empty)),
                ),
            })
            .children(composer.map(|composer| {
                div()
                    .flex_none()
                    .px(theme.spacing.sm)
                    .pb(theme.spacing.sm)
                    .child(composer)
            }))
    }
}

/// The title-bar switch that shows or hides the agent panel, and reports its state while hidden.
#[derive(IntoElement)]
pub struct AgentToggle {
    id: ElementId,
    open: bool,
    status: AgentStatus,
    on_click: Option<ClickHandler>,
}

impl AgentToggle {
    /// A toggle.
    pub fn new(id: impl Into<ElementId>, open: bool, status: AgentStatus) -> Self {
        Self {
            id: id.into(),
            open,
            status,
            on_click: None,
        }
    }

    /// Called on click.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for AgentToggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let height = theme.density.control_md;
        let color = self.status.color(theme);
        let hover = colors.hover;
        let mark = self.status.mark();
        let mut toggle = focusable(
            div().id(self.id.clone()),
            &self.id,
            self.on_click.is_none(),
            theme.control_radius(height),
            window,
            cx,
        )
        .relative()
        .flex()
        .items_center()
        .gap(theme.spacing.xs)
        .h(height)
        .px(theme.spacing.sm)
        .rounded(theme.control_radius(height))
        .text_size(theme.typography.size_sm)
        .font_weight(theme.typography.label_weight)
        .when(self.open, |toggle| {
            toggle.bg(colors.agent_wash).text_color(colors.agent)
        })
        .when(!self.open, |toggle| {
            toggle
                .text_color(colors.text_muted)
                .hover(move |style| style.bg(hover))
        })
        .child(
            Icon::new(IconName::Sparkles)
                .size(px(15.))
                .color(colors.agent),
        )
        .child(cx.strings().assistant.clone())
        // The state badge only matters while the panel cannot show it itself.
        .when(!self.open && !mark.is_empty(), |toggle| {
            toggle.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(14.))
                    .rounded(px(7.))
                    .bg(color)
                    .text_size(px(9.))
                    .text_color(theme.text_on(color))
                    .child(mark),
            )
        });
        if let Some(handler) = self.on_click {
            toggle = toggle.on_click(handler);
        }
        toggle
    }
}

/// A row in the conversation history: the title and when it was last used, and with
/// [`ConversationRow::preview`] a second line from the conversation. [`super::ConversationList`]
/// draws a list of them with search and a new-conversation button.
#[derive(IntoElement)]
pub struct ConversationRow {
    id: ElementId,
    title: SharedString,
    time: SharedString,
    preview: Option<SharedString>,
    selected: bool,
    status: AgentStatus,
    on_click: Option<ClickHandler>,
    on_more: Option<ClickHandler>,
}

impl ConversationRow {
    /// A row.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        time: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            time: time.into(),
            preview: None,
            selected: false,
            status: AgentStatus::Idle,
            on_click: None,
            on_more: None,
        }
    }

    /// A second, muted line: the start of the last message.
    pub fn preview(mut self, preview: impl Into<SharedString>) -> Self {
        self.preview = Some(preview.into());
        self
    }

    /// A "More actions" button at the trailing end, for a menu of rename, archive and delete.
    /// The click event carries the position to open the menu at.
    pub fn on_more(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_more = Some(Box::new(handler));
        self
    }

    /// Selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The conversation's state, if it is still running or waiting.
    pub fn status(mut self, status: AgentStatus) -> Self {
        self.status = status;
        self
    }

    /// Called on click.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ConversationRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let hover = colors.hover;
        let live = matches!(
            self.status,
            AgentStatus::Running | AgentStatus::AwaitingApproval
        );
        let more = self.on_more.map(|handler| {
            Button::icon_only((self.id.clone(), "more"), IconName::More)
                .variant(crate::button::ButtonVariant::Ghost)
                .size(crate::button::ControlSize::Small)
                .tooltip(cx.strings().more_actions.clone())
                .on_click(handler)
        });
        let two_lines = self.preview.is_some();
        // The row is a button too: a press on "More" stays with it.
        let more = more.map(|more| {
            div()
                .flex_none()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(more)
        });
        let first = div()
            .flex()
            .items_center()
            .gap(theme.spacing.sm)
            .w_full()
            .min_w_0()
            .when(!two_lines, |line| line.h_full())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.typography.size_md)
                    .text_color(colors.text)
                    .when(two_lines, |title| {
                        title.font_weight(theme.typography.label_weight)
                    })
                    .child(self.title),
            )
            .when(live, |line| line.child(AgentStatusLabel::new(self.status)))
            .when(!live, |line| {
                line.child(
                    Label::new(self.time)
                        .size(TextSize::XSmall)
                        .color(TextColor::Faint),
                )
            })
            .children(more);
        // Each line is a row of the row's own width, so both truncate at its end.
        let second = self.preview.map(|preview| {
            div().flex().w_full().min_w_0().overflow_hidden().child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.typography.size_sm)
                    .text_color(colors.text_muted)
                    .child(preview.split_whitespace().collect::<Vec<_>>().join(" ")),
            )
        });
        let mut row = focusable(
            div().id(self.id.clone()),
            &self.id,
            self.on_click.is_none(),
            theme.shape.radius_sm,
            window,
            cx,
        )
        .flex()
        .flex_col()
        .justify_center()
        .gap(theme.spacing.xxs)
        .when(two_lines, |row| row.py(theme.spacing.xs))
        .when(!two_lines, |row| row.h(theme.density.row))
        .min_w_0()
        .px(theme.spacing.sm)
        .rounded(theme.shape.radius_sm)
        .when(self.selected, |row| row.bg(colors.selected))
        .when(!self.selected, |row| {
            row.hover(move |style| style.bg(hover))
        })
        .child(first)
        .children(second);
        if let Some(handler) = self.on_click {
            row = row.on_click(handler);
        }
        row
    }
}
