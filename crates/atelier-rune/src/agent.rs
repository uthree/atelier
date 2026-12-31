//! Atelier AI agent surface components: [`ContextChip`], [`UserMessage`],
//! [`AssistantMessage`], [`AgentPhase`], [`AgentActivity`], [`StepState`], [`PlanView`],
//! [`ChoiceCard`], and [`Composer`].

use rune::{Cursor, El, IntoPressHandler, TextStyle, Tx, TxHandler, col, el, icon, row, text};
use rune_kit::Kit;

use crate::display::{Avatar, StatusDot, Tone};
use crate::icons::{IconName, ProviderLogo};
use crate::theme::atelier;

/// Compact attachment or context pill (`ContextChip`).
pub struct ContextChip {
    label: String,
    icon: Option<IconName>,
    on_remove: Option<TxHandler>,
}

impl ContextChip {
    /// Creates a context chip.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            on_remove: None,
        }
    }

    /// Sets a leading icon (e.g. `IconName::File`, `IconName::Waveform`).
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Adds a remove affordance wired to `handler`.
    pub fn on_remove<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_remove = Some(handler.into_tx_handler());
        self
    }

    /// Builds the context chip element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut chip = row()
            .center_y()
            .gap(at.spacing.xs)
            .h(24.0)
            .px(at.spacing.sm)
            .radius(at.shape.radius_sm)
            .fill(at.elevated)
            .border(at.hairline, at.border_strong);
        if let Some(ic) = self.icon {
            chip = chip.child(icon(ic.icon(), 12.0).color(at.text_muted));
        }
        chip = chip.child(
            text(self.label)
                .font(TextStyle::new(
                    at.typography.size_xs,
                    at.typography.label_weight,
                ))
                .color(at.text),
        );
        if let Some(handler) = self.on_remove {
            chip = chip.child(
                row()
                    .center()
                    .size(16.0, 16.0)
                    .radius(4.0)
                    .role("button")
                    .label("Remove")
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .hover_fill(at.hover)
                    .on_press(handler)
                    .child(icon(&crate::icons::CLOSE, 10.0).color(at.text_muted)),
            );
        }
        chip
    }
}

/// User message bubble (`UserMessage`), right-aligned in Atelier's `user_bubble` colour.
pub struct UserMessage {
    body: String,
    attachments: Vec<El>,
}

impl UserMessage {
    /// Creates a user message bubble.
    pub fn new(body: impl Into<String>) -> Self {
        Self {
            body: body.into(),
            attachments: Vec::new(),
        }
    }

    /// Adds an attachment chip (e.g. [`ContextChip`]).
    pub fn attachment(mut self, chip: El) -> Self {
        self.attachments.push(chip);
        self
    }

    /// Builds the user message element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut inner = col().gap(at.spacing.xs);
        if !self.attachments.is_empty() {
            let mut chips = row().flex_wrap().gap(at.spacing.xs);
            for a in self.attachments {
                chips = chips.child(a);
            }
            inner = inner.child(chips);
        }
        inner = inner.child(
            text(self.body)
                .wrap()
                .font(TextStyle::new(at.typography.size_md, 400.0).lh(20.0))
                .color(at.on_user_bubble),
        );

        let bubble = inner
            .grow(1.0)
            .min_w(0.0)
            .px(at.spacing.md)
            .py(at.spacing.sm)
            .radius(at.shape.radius_lg)
            .fill(at.user_bubble)
            .max_w(520.0);

        row().w_full().pl(24.0).justify_end().child(bubble)
    }
}

/// Assistant response block (`AssistantMessage`) with optional provider logo and footer.
pub struct AssistantMessage {
    body: String,
    provider: Option<ProviderLogo>,
    sender: Option<String>,
    footer: Vec<El>,
}

impl AssistantMessage {
    /// Creates an assistant message block.
    pub fn new(body: impl Into<String>) -> Self {
        Self {
            body: body.into(),
            provider: None,
            sender: None,
            footer: Vec::new(),
        }
    }

    /// Sets the AI provider brand mark.
    pub fn provider(mut self, logo: ProviderLogo) -> Self {
        self.provider = Some(logo);
        self
    }

    /// Sets an optional sender/model label (e.g. `"Claude"` or `"Auris Agent"`).
    pub fn sender(mut self, sender: impl Into<String>) -> Self {
        self.sender = Some(sender.into());
        self
    }

    /// Appends a footer accessory (e.g. copy button or token cost).
    pub fn footer(mut self, item: El) -> Self {
        self.footer.push(item);
        self
    }

    /// Builds the assistant message element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let avatar = if let Some(logo) = self.provider {
            row()
                .center()
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(at.agent_wash)
                .border(at.hairline, at.agent.alpha(0.35))
                .child(icon(logo.icon(), 13.0).color(at.agent))
        } else {
            Avatar::icon(IconName::Sparkles)
                .tone(Tone::Agent)
                .size(24.0)
                .build(k)
        };

        let mut content = col().grow(1.0).min_w(0.0).gap(at.spacing.xs);
        if let Some(name) = self.sender {
            content = content.child(
                text(name)
                    .font(TextStyle::new(
                        at.typography.size_xs,
                        at.typography.heading_weight,
                    ))
                    .color(at.agent),
            );
        }
        content = content.child(
            text(self.body)
                .wrap()
                .font(TextStyle::new(at.typography.size_md, 400.0).lh(21.0))
                .color(at.text),
        );
        if !self.footer.is_empty() {
            let mut foot = row().center_y().gap(at.spacing.sm);
            for item in self.footer {
                foot = foot.child(item);
            }
            content = content.child(foot);
        }

        row()
            .w_full()
            .gap(at.spacing.sm)
            .child(avatar)
            .child(content)
    }
}

/// Current phase shown by [`AgentActivity`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AgentPhase {
    /// Reasoning / planning.
    #[default]
    Thinking,
    /// Calling a tool.
    Tool,
    /// Streaming a response.
    Streaming,
    /// Waiting on user input or approval.
    Waiting,
    /// Completed cleanly.
    Done,
    /// Failed with an error.
    Error,
}

impl AgentPhase {
    /// Default short label for this phase.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Thinking => "Thinking",
            Self::Tool => "Running tool",
            Self::Streaming => "Responding",
            Self::Waiting => "Waiting for input",
            Self::Done => "Done",
            Self::Error => "Error",
        }
    }

    const fn tone(self) -> Tone {
        match self {
            Self::Thinking | Self::Streaming => Tone::Agent,
            Self::Tool => Tone::Accent,
            Self::Waiting => Tone::Warning,
            Self::Done => Tone::Success,
            Self::Error => Tone::Danger,
        }
    }
}

/// Live agent status bar (`AgentActivity`).
pub struct AgentActivity {
    phase: AgentPhase,
    detail: Option<String>,
    elapsed: Option<String>,
    tokens: Option<String>,
}

impl AgentActivity {
    /// Creates an activity indicator in `phase`.
    pub fn new(phase: AgentPhase) -> Self {
        Self {
            phase,
            detail: None,
            elapsed: None,
            tokens: None,
        }
    }

    /// Sets the current step or tool detail.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Sets formatted elapsed time (e.g. `"4.2s"`).
    pub fn elapsed(mut self, elapsed: impl Into<String>) -> Self {
        self.elapsed = Some(elapsed.into());
        self
    }

    /// Sets formatted token usage (e.g. `"1.4k tok"`).
    pub fn tokens(mut self, tokens: impl Into<String>) -> Self {
        self.tokens = Some(tokens.into());
        self
    }

    /// Builds the agent activity row element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let tone = self.phase.tone();
        let (ink, wash) = tone.colors(&at);
        let mut bar = row()
            .w_full()
            .center_y()
            .gap(at.spacing.sm)
            .px(at.spacing.sm)
            .py(at.spacing.xs)
            .radius(at.shape.radius_md)
            .fill(wash)
            .border(at.hairline, ink.alpha(0.3))
            .child(StatusDot::new(tone).size(7.0).build(k))
            .child(
                text(self.phase.label())
                    .font(TextStyle::new(
                        at.typography.size_xs,
                        at.typography.heading_weight,
                    ))
                    .color(ink),
            );
        if let Some(detail) = self.detail {
            bar = bar.child(
                text(detail)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .font(TextStyle::new(at.typography.size_xs, 400.0))
                    .color(at.text_muted),
            );
        } else {
            bar = bar.child(el().grow(1.0));
        }
        if let Some(tok) = self.tokens {
            bar = bar.child(
                text(tok)
                    .font(TextStyle::new(at.typography.size_xs, 400.0).mono())
                    .color(at.text_faint),
            );
        }
        if let Some(elap) = self.elapsed {
            bar = bar.child(
                text(elap)
                    .font(TextStyle::new(at.typography.size_xs, 400.0).mono())
                    .color(at.text_faint),
            );
        }
        bar
    }
}

/// Execution state of one step in [`PlanView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepState {
    /// Not started yet.
    #[default]
    Pending,
    /// Currently running.
    Running,
    /// Completed successfully.
    Done,
    /// Failed.
    Failed,
    /// Skipped.
    Skipped,
}

/// Structured agent plan checklist (`PlanView`).
pub struct PlanView {
    title: String,
    steps: Vec<(String, StepState)>,
}

impl PlanView {
    /// Creates a plan view with a title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            steps: Vec::new(),
        }
    }

    /// Adds a step to the checklist.
    pub fn step(mut self, label: impl Into<String>, state: StepState) -> Self {
        self.steps.push((label.into(), state));
        self
    }

    /// Builds the plan view element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let done_count = self
            .steps
            .iter()
            .filter(|(_, s)| matches!(s, StepState::Done))
            .count();
        let total = self.steps.len();

        let mut list = col()
            .w_full()
            .padding(at.spacing.md)
            .gap(at.spacing.xs)
            .radius(at.shape.radius_md)
            .fill(at.elevated)
            .border(at.hairline, at.border)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(at.spacing.sm)
                    .child(icon(&crate::icons::SPARKLES, 14.0).color(at.agent))
                    .child(
                        text(self.title)
                            .grow(1.0)
                            .font(TextStyle::new(
                                at.typography.size_sm,
                                at.typography.heading_weight,
                            ))
                            .color(at.text),
                    )
                    .child(
                        text(format!("{done_count}/{total}"))
                            .font(TextStyle::new(at.typography.size_xs, 400.0).mono())
                            .color(at.text_faint),
                    ),
            );

        for (label, state) in self.steps {
            let (tone, ic, text_color) = match state {
                StepState::Done => (Tone::Success, IconName::Check, at.text_muted),
                StepState::Running => (Tone::Agent, IconName::Bolt, at.text),
                StepState::Pending => (Tone::Neutral, IconName::Dot, at.text_muted),
                StepState::Failed => (Tone::Danger, IconName::Alert, at.danger),
                StepState::Skipped => (Tone::Neutral, IconName::Minus, at.text_faint),
            };
            let (ink, _) = tone.colors(&at);
            list = list.child(
                row()
                    .center_y()
                    .gap(at.spacing.sm)
                    .py(2.0)
                    .child(icon(ic.icon(), 13.0).color(ink))
                    .child(
                        text(label)
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap()
                            .font(TextStyle::new(
                                at.typography.size_sm,
                                if matches!(state, StepState::Running) {
                                    at.typography.label_weight
                                } else {
                                    400.0
                                },
                            ))
                            .color(text_color),
                    ),
            );
        }
        list
    }
}

type ChoiceHandler<S> = std::rc::Rc<dyn Fn(&mut S, usize, &mut Tx)>;

/// Interactive choice card presented by an AI agent (`ChoiceCard`).
pub struct ChoiceCard<S: 'static> {
    question: String,
    options: Vec<String>,
    picked: Option<usize>,
    on_choose: Option<ChoiceHandler<S>>,
}

impl<S: 'static> ChoiceCard<S> {
    /// Creates a choice card with a question and option labels.
    pub fn new(
        question: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            question: question.into(),
            options: options.into_iter().map(Into::into).collect(),
            picked: None,
            on_choose: None,
        }
    }

    /// Marks option `index` as selected.
    pub fn picked(mut self, index: Option<usize>) -> Self {
        self.picked = index;
        self
    }

    /// Installs a selection callback.
    pub fn on_choose(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.on_choose = Some(std::rc::Rc::new(f));
        self
    }

    /// Builds the choice card element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut card = col()
            .w_full()
            .padding(at.spacing.md)
            .gap(at.spacing.sm)
            .radius(at.shape.radius_lg)
            .fill(at.elevated)
            .border(at.hairline, at.agent.alpha(0.35))
            .child(
                text(self.question)
                    .wrap()
                    .font(TextStyle::new(
                        at.typography.size_md,
                        at.typography.heading_weight,
                    ))
                    .color(at.text),
            );

        for (index, label) in self.options.into_iter().enumerate() {
            let selected = self.picked == Some(index);
            let mut opt = row()
                .w_full()
                .min_h(if at.touch { 44.0 } else { 32.0 })
                .center_y()
                .px(at.spacing.sm)
                .gap(at.spacing.sm)
                .radius(at.shape.radius_md)
                .fill(if selected { at.agent_wash } else { at.control })
                .border(at.hairline, if selected { at.agent } else { at.border })
                .hover_fill(if selected { at.agent_wash } else { at.hover })
                .role("option")
                .a11y_selected(selected)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .child(
                    icon(
                        if selected {
                            &crate::icons::CHECK
                        } else {
                            &crate::icons::DOT
                        },
                        13.0,
                    )
                    .color(if selected { at.agent } else { at.text_faint }),
                )
                .child(
                    text(label)
                        .font(TextStyle::new(
                            at.typography.size_sm,
                            if selected {
                                at.typography.label_weight
                            } else {
                                400.0
                            },
                        ))
                        .color(if selected { at.agent } else { at.text }),
                );
            if let Some(cb) = &self.on_choose {
                let cb = std::rc::Rc::clone(cb);
                opt = opt.on_press(move |s: &mut S, tx: &mut Tx| cb(s, index, tx));
            }
            card = card.child(opt);
        }
        card
    }
}

/// Atelier AI prompt composer shell (`Composer`).
///
/// Wraps any Rune text input or `rune_kit::TextArea` with Atelier's attachment row, rounded
/// elevated surface, and footer action bar.
pub struct Composer {
    attachments: Vec<El>,
    input: El,
    leading_actions: Vec<El>,
    trailing_actions: Vec<El>,
}

impl Composer {
    /// Creates a composer around an input element (such as `rune_kit::TextArea::new(...).plain().build(k)`).
    pub fn new(input: El) -> Self {
        Self {
            attachments: Vec::new(),
            input,
            leading_actions: Vec::new(),
            trailing_actions: Vec::new(),
        }
    }

    /// Adds a context/attachment chip above the input.
    pub fn attachment(mut self, chip: El) -> Self {
        self.attachments.push(chip);
        self
    }

    /// Adds a leading footer control (e.g. attach button, model picker).
    pub fn leading_action(mut self, action: El) -> Self {
        self.leading_actions.push(action);
        self
    }

    /// Adds a trailing footer control (e.g. send or stop button).
    pub fn trailing_action(mut self, action: El) -> Self {
        self.trailing_actions.push(action);
        self
    }

    /// Builds the composer element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut box_el = crate::theme::apply_shadows(
            col()
                .w_full()
                .padding(at.spacing.sm)
                .gap(at.spacing.sm)
                .radius(at.shape.radius_lg)
                .fill(at.elevated)
                .border(at.hairline, at.border_strong),
            &k.elevation.raised,
        );

        if !self.attachments.is_empty() {
            let mut chips = row().flex_wrap().gap(at.spacing.xs);
            for a in self.attachments {
                chips = chips.child(a);
            }
            box_el = box_el.child(chips);
        }

        box_el = box_el.child(self.input);

        if !self.leading_actions.is_empty() || !self.trailing_actions.is_empty() {
            let mut foot = row().w_full().center_y().gap(at.spacing.xs);
            for act in self.leading_actions {
                foot = foot.child(act);
            }
            foot = foot.child(el().grow(1.0));
            for act in self.trailing_actions {
                foot = foot.child(act);
            }
            box_el = box_el.child(foot);
        }
        box_el
    }
}
