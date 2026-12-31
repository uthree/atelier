//! Settings rows for the programs an application works with but does not contain: a speech
//! engine it can start, a coding-agent CLI it can update, a tool it runs by path.
//!
//! Each such program needs the same few things said and done: whether it answers and which
//! version, the buttons that start, stop or restart it, what the last of those did, where its
//! executable is, and whether a newer release can be installed. [`ServiceRow`] lays those out,
//! [`PathField`] holds the executable's path with Choose and Clear, and [`UpdateNotice`] offers an
//! update and follows it to its end.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::button::{Button, ButtonVariant, ControlSize};
use crate::display::{Badge, Spinner, StatusDot, Tone};
use crate::icon::IconName;
use crate::strings::ActiveStrings;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One outside program in a settings page: its name, whether it answers, its version, the
/// buttons that act on it and what the last of them did.
///
/// ```ignore
/// ServiceRow::new("voicevox", "VOICEVOX Engine")
///     .state("Running · started by this app", Tone::Success)
///     .version("0.21.1")
///     .action(Button::new("engine-stop", "Stop").size(ControlSize::Small).disabled(!ours))
///     .action(Button::new("engine-restart", "Restart").size(ControlSize::Small).disabled(!ours))
///     .child(PathField::new("engine-path", path).on_choose(..).on_clear(..))
///     .message("Restarted in 2.4 s", false)
/// ```
///
/// Offer Stop and Restart only for a program this application started: one started elsewhere
/// belongs to whoever started it. While an action runs, say so with [`ServiceRow::busy`] and
/// disable the buttons.
#[derive(IntoElement)]
pub struct ServiceRow {
    id: ElementId,
    name: SharedString,
    description: Option<SharedString>,
    state: Option<(SharedString, Tone)>,
    version: Option<SharedString>,
    busy: bool,
    actions: Vec<AnyElement>,
    trailing: Vec<AnyElement>,
    content: Vec<AnyElement>,
    message: Option<(SharedString, bool)>,
    problems: Vec<(SharedString, SharedString)>,
}

impl ServiceRow {
    /// A row for the program called `name`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: None,
            state: None,
            version: None,
            busy: false,
            actions: Vec::new(),
            trailing: Vec::new(),
            content: Vec::new(),
            message: None,
            problems: Vec::new(),
        }
    }

    /// What it is for, under its name.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Whether it answers, worded ("Running", "Stopped", "Not installed"), and the tone of its
    /// dot: [`Tone::Success`] running, [`Tone::Neutral`] stopped, [`Tone::Warning`] unreachable.
    pub fn state(mut self, state: impl Into<SharedString>, tone: Tone) -> Self {
        self.state = Some((state.into(), tone));
        self
    }

    /// The version that answered, set beside the state.
    pub fn version(mut self, version: impl Into<SharedString>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// A check, a start, a stop or a restart is under way: a spinner takes the dot's place.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// A button in the row of actions under the state: Start, Stop, Restart, Check.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Something at the end of the name's line, usually an [`UpdateNotice`].
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing.push(element.into_any_element());
        self
    }

    /// Anything else under the state, such as a [`PathField`].
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.content.push(child.into_any_element());
        self
    }

    /// What the last action said, muted, or in the danger colour when it `failed`.
    pub fn message(mut self, message: impl Into<SharedString>, failed: bool) -> Self {
        self.message = Some((message.into(), failed));
        self
    }

    /// A problem worth reading in full: a title and the program's own words, set as code.
    pub fn problem(
        mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Self {
        self.problems.push((title.into(), detail.into()));
        self
    }
}

impl RenderOnce for ServiceRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let name_line = div()
            .flex()
            .items_center()
            .gap(theme.spacing.sm)
            .min_w_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.typography.size_md)
                    .font_weight(theme.typography.label_weight)
                    .text_color(colors.text)
                    .child(self.name),
            )
            .children(self.trailing);
        let state = self.state.map(|(state, tone)| {
            let (color, _) = tone.colors(theme);
            let mark = if self.busy {
                Spinner::new((self.id.clone(), "busy"))
                    .size(px(12.))
                    .into_any_element()
            } else {
                StatusDot::new(match tone {
                    Tone::Neutral => colors.text_faint,
                    _ => color,
                })
                .into_any_element()
            };
            div()
                .flex()
                .items_center()
                .gap(theme.spacing.sm)
                .min_w_0()
                .child(mark)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(theme.typography.size_sm)
                        .text_color(colors.text_muted)
                        .child(state),
                )
                .children(self.version.map(|version| {
                    Label::new(version)
                        .size(TextSize::Small)
                        .color(TextColor::Faint)
                        .mono()
                }))
        });
        let actions = (!self.actions.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(theme.spacing.sm)
                .children(self.actions)
        });
        let problems = self.problems.into_iter().map(|(title, detail)| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    Label::new(title)
                        .size(TextSize::Small)
                        .color(TextColor::Danger),
                )
                .child(
                    div()
                        .p(theme.spacing.sm)
                        .rounded(theme.shape.radius_sm)
                        .bg(colors.background)
                        .font(theme.typography.mono.clone())
                        .text_size(theme.typography.size_xs)
                        .text_color(colors.text_muted)
                        .child(detail),
                )
        });
        crate::focus::selector(div().id(self.id.clone()), &self.id)
            .flex()
            .flex_col()
            .gap(theme.spacing.sm)
            .py(theme.spacing.sm)
            .min_w_0()
            .child(name_line)
            .children(self.description.map(|description| {
                Label::new(description)
                    .size(TextSize::Small)
                    .color(TextColor::Muted)
            }))
            .children(state)
            .children(self.content)
            .children(actions)
            .children(self.message.map(|(message, failed)| {
                Label::new(message).size(TextSize::Small).color(if failed {
                    TextColor::Danger
                } else {
                    TextColor::Muted
                })
            }))
            .children(problems)
    }
}

/// The path of an executable or a folder, with Choose (open a file dialog) and Clear.
///
/// A path too long for its line keeps its end, where the file's name is. With no path it says
/// [`crate::Strings::not_set`], or what [`PathField::placeholder`] gives ("Not found").
#[derive(IntoElement)]
pub struct PathField {
    id: ElementId,
    path: Option<SharedString>,
    placeholder: Option<SharedString>,
    on_choose: Option<ClickHandler>,
    on_clear: Option<ClickHandler>,
}

impl PathField {
    /// A field holding `path`, or nothing.
    pub fn new(id: impl Into<ElementId>, path: Option<impl Into<SharedString>>) -> Self {
        Self {
            id: id.into(),
            path: path.map(Into::into),
            placeholder: None,
            on_choose: None,
            on_clear: None,
        }
    }

    /// What to say with no path: "Not found", "Found on PATH".
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Show Choose and call this on it: open a file dialog there.
    pub fn on_choose(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choose = Some(Rc::new(handler));
        self
    }

    /// Show Clear while there is a path, and call this on it.
    pub fn on_clear(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }
}

/// `path` cut to its last `keep` characters behind an ellipsis, so its file name shows.
pub fn path_tail(path: &str, keep: usize) -> String {
    let count = path.chars().count();
    if count <= keep {
        return path.to_owned();
    }
    let tail: String = path.chars().skip(count - keep.saturating_sub(1)).collect();
    format!("…{tail}")
}

impl RenderOnce for PathField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let strings = cx.strings();
        let colors = &theme.colors;
        let has_path = self.path.is_some();
        let text: SharedString = match &self.path {
            Some(path) => path_tail(path, 64).into(),
            None => self.placeholder.unwrap_or_else(|| strings.not_set.clone()),
        };
        let full = self.path.clone();
        let choose = self.on_choose.map(|handler| {
            Button::new((self.id.clone(), "choose"), strings.choose.clone())
                .size(ControlSize::Small)
                .on_click(move |event, window, cx| handler(event, window, cx))
        });
        let clear = self.on_clear.filter(|_| has_path).map(|handler| {
            Button::new((self.id.clone(), "clear"), strings.clear.clone())
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                .on_click(move |event, window, cx| handler(event, window, cx))
        });
        crate::focus::selector(div().id(self.id.clone()), &self.id)
            .flex()
            .items_center()
            .gap(theme.spacing.sm)
            .min_w_0()
            .child(
                div()
                    .id((self.id.clone(), "path"))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font(if has_path {
                        theme.typography.mono.clone()
                    } else {
                        theme.typography.ui.clone()
                    })
                    .text_size(theme.typography.size_sm)
                    .text_color(if has_path {
                        colors.text
                    } else {
                        colors.text_muted
                    })
                    .child(text)
                    .when_some(full, |path, full| {
                        path.tooltip(move |window, cx| {
                            crate::Tooltip::new(full.clone()).build(window, cx)
                        })
                    }),
            )
            .children(choose)
            .children(clear)
    }
}

/// Where an update offered by an [`UpdateNotice`] has got to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateState {
    /// Offered and not started.
    #[default]
    Available,
    /// Installing.
    Running,
    /// Installed.
    Done,
    /// Did not install; say why in the row's message or problem.
    Failed,
}

/// A newer release on offer, and the button that installs it: an accent badge naming the
/// version and a primary Update, whose tooltip names the command it runs. While it runs it is a
/// spinner and "Updating…", then a badge saying how it ended.
#[derive(IntoElement)]
pub struct UpdateNotice {
    id: ElementId,
    version: SharedString,
    state: UpdateState,
    command: Option<SharedString>,
    on_update: Option<ClickHandler>,
}

impl UpdateNotice {
    /// An update to `version`.
    pub fn new(id: impl Into<ElementId>, version: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            version: version.into(),
            state: UpdateState::Available,
            command: None,
            on_update: None,
        }
    }

    /// Where the update has got to.
    pub fn state(mut self, state: UpdateState) -> Self {
        self.state = state;
        self
    }

    /// The command Update runs, shown in its tooltip so nothing runs unseen.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Called on Update.
    pub fn on_update(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_update = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for UpdateNotice {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let strings = cx.strings();
        let row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.spacing.sm);
        match self.state {
            UpdateState::Running => row
                .child(Spinner::new((self.id.clone(), "running")).size(px(12.)))
                .child(
                    Label::new(strings.updating.clone())
                        .size(TextSize::Small)
                        .color(TextColor::Muted),
                ),
            UpdateState::Done => row.child(Badge::new(strings.updated.clone()).tone(Tone::Success)),
            UpdateState::Failed => {
                row.child(Badge::new(strings.update_failed.clone()).tone(Tone::Danger))
            }
            UpdateState::Available => {
                let label: SharedString =
                    strings.update_available.replace("{}", &self.version).into();
                let mut button = Button::new((self.id.clone(), "update"), strings.update.clone())
                    .primary()
                    .icon(IconName::ArrowUp)
                    .size(ControlSize::Small);
                if let Some(command) = self.command {
                    button = button.tooltip(command);
                }
                if let Some(handler) = self.on_update {
                    button = button.on_click(move |event, window, cx| handler(event, window, cx));
                }
                row.child(Badge::new(label).tone(Tone::Accent))
                    .child(button)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::path_tail;

    #[test]
    fn a_long_path_keeps_its_file_name() {
        assert_eq!(path_tail("/usr/bin/run", 64), "/usr/bin/run");
        assert_eq!(path_tail("/opt/voicevox/engine/run", 10), "…ngine/run");
        assert_eq!(
            path_tail("/opt/voicevox/engine/run", 10).chars().count(),
            10
        );
    }
}
