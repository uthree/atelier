//! A mock coding-agent desktop app in the shape of Claude Code: sessions on the left, the
//! conversation in the middle, the changes it made on the right. Nothing here runs, but the
//! composer takes typing: `:thi` opens emoji suggestions, Up and Down move through them, Tab or
//! Enter puts 🤔 in, and Enter sends the message into the transcript.
//!
//! ```text
//! cargo run --example agent_desktop -- [--direction glass|studio|mono] [--appearance dark|light]
//!     [--draft "いい感じ :thi"] [--permission ask|plan|bypass] [--push-request]
//!     [--activity tool|thinking|compacting] [--ask single|multiple] [--queue]
//!     [--search "piano"] [--short]
//! ```

mod common;

use atelier::agent::{
    AgentActivity, AgentPhase, AgentStatus, ApprovalDialog, ChangeKind, ChangedFiles, ChatEntry,
    ChatEvent, ChatView, Choice, CodeBlock, Composer, ContextChip, Conversation, ConversationList,
    Decision, DiffBlock, DiffLine, FileChange, MessageQueue, PermissionMode, PermissionPicker,
    PlanView, ToolState, UsageLimit, UsageMeter,
};
use atelier::emoji::{self, EmojiMatch};
use atelier::{
    ActiveStrings, ActiveTheme, Appearance, Avatar, Badge, Button, ControlSize, Direction, Divider,
    Edge, FocusNext, IconName, Label, MenuItem, Popover, ProviderLogo, Sidebar, StepList,
    StepState, Tabs, TaskProgress, TextColor, TextField, TextSize, TitleBar, Tone, WindowFrame,
};
use common::Themed;
use gpui::{
    Context, Entity, FocusHandle, IntoElement, KeyDownEvent, ParentElement, Render, Styled, Window,
    div, prelude::*, px,
};
use unicode_segmentation::UnicodeSegmentation;

struct AgentDesktop {
    choice: (Direction, Appearance),
    session: usize,
    pane_tab: usize,
    /// What is typed in the composer. The caret stays at its end: this is a stand-in for the
    /// application's own text input, without selection or an input method.
    draft: String,
    /// The emoji suggestion the keyboard is on.
    emoji_selected: usize,
    /// Escape closed the suggestions; typing opens them again.
    emoji_dismissed: bool,
    input: FocusHandle,
    /// The conversation: its entries, open rows and scrolling.
    chat: Entity<ChatView>,
    /// Focus the composer on the first frame.
    autofocus: bool,
    model: usize,
    model_menu: bool,
    /// How much the agent may do before asking.
    permission: PermissionMode,
    /// The mock agent asked to push the branch and waits for the dialog's answer.
    push_request: bool,
    /// What the running turn is doing, or `None` once it has ended.
    activity: Option<AgentPhase>,
    /// Messages sent while the turn runs, waiting for it to end.
    queue: Vec<String>,
    queue_paused: bool,
    /// The sidebar's search text and whether it shows archived sessions.
    session_query: String,
    archived: bool,
}

impl Themed for AgentDesktop {
    fn choice(&mut self) -> &mut (Direction, Appearance) {
        &mut self.choice
    }
}

/// The sessions in the sidebar: title, when, state, and the start of the last message.
const SESSIONS: [(&str, &str, AgentStatus, &str); 6] = [
    (
        "Fix flaky playback test",
        "now",
        AgentStatus::AwaitingApproval,
        "Run `cargo test --workspace`?",
    ),
    (
        "Add stems export to CLI",
        "4 min",
        AgentStatus::Running,
        "Writing the --stems flag and its help text",
    ),
    (
        "Port mixer graph to Atelier",
        "11:20",
        AgentStatus::Idle,
        "The canvas now draws wires with NodeCanvas.",
    ),
    (
        "Profile physical piano",
        "09:05",
        AgentStatus::Idle,
        "Most of the time goes to the soundboard filter.",
    ),
    (
        "",
        "Yesterday",
        AgentStatus::Idle,
        "How do I add a word to the VOICEVOX dictionary?",
    ),
    (
        "Review CLAP host PR",
        "Yesterday",
        AgentStatus::Idle,
        "Two comments on the parameter flush order.",
    ),
];

/// The models on offer, grouped by provider in the picker.
const MODELS: [(&str, ProviderLogo); 7] = [
    ("Claude Opus 5.5", ProviderLogo::Anthropic),
    ("Claude Sonnet 5.5", ProviderLogo::Anthropic),
    ("Claude Haiku 5.5", ProviderLogo::Anthropic),
    ("GPT-6-Sol (Codex)", ProviderLogo::OpenAi),
    ("GPT-6-Mini", ProviderLogo::OpenAi),
    ("Gemini 4 Pro", ProviderLogo::Google),
    ("Qwen 4 Coder (Ollama)", ProviderLogo::Local),
];

/// How many emoji suggestions to offer at once.
const EMOJI_LIMIT: usize = 8;

impl AgentDesktop {
    /// The model picker: one group per provider, each row led by the provider's mark.
    fn model_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let mut menu = Popover::new().id("model-menu").w(px(260.));
        let mut provider = None;
        for (index, (name, logo)) in MODELS.into_iter().enumerate() {
            if provider != Some(logo) {
                provider = Some(logo);
                menu = menu.child(
                    div()
                        .px(px(8.))
                        .pt(if index == 0 { px(4.) } else { theme.spacing.sm })
                        .pb(px(2.))
                        .child(Label::caption(logo.label())),
                );
            }
            menu = menu.child(
                MenuItem::new(("model", index), name)
                    .icon(logo)
                    .checked(index == self.model)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model = index;
                        this.model_menu = false;
                        this.chat.update(cx, |chat, cx| {
                            chat.set_logo(Some(MODELS[index].1.into()), cx)
                        });
                        cx.notify();
                    })),
            );
        }
        menu
    }

    /// The emoji the shortcode before the caret could mean, unless Escape closed them.
    fn emoji_matches(&self) -> Vec<EmojiMatch> {
        if self.emoji_dismissed {
            return Vec::new();
        }
        emoji::shortcode_at(&self.draft, self.draft.len())
            .map(|query| emoji::search(&query.query, EMOJI_LIMIT))
            .unwrap_or_default()
    }

    /// Put the suggestion at `index` in place of the shortcode being typed.
    fn accept_emoji(&mut self, index: usize) {
        let matches = self.emoji_matches();
        let query = emoji::shortcode_at(&self.draft, self.draft.len());
        if let (Some(found), Some(query)) = (matches.get(index), query) {
            (self.draft, _) = query.accept(&self.draft, found.emoji);
            self.emoji_selected = 0;
        }
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let text = emoji::replace_shortcodes(self.draft.trim());
        if !text.is_empty() {
            self.chat.update(cx, |chat, cx| {
                // Sending is a request to see the answer: back to the end.
                chat.jump_to_latest(cx);
                chat.push(ChatEntry::user(text), cx);
            });
        }
        self.draft.clear();
        self.emoji_selected = 0;
        self.emoji_dismissed = false;
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return;
        }
        let count = self.emoji_matches().len();
        let open = count > 0;
        match keystroke.key.as_str() {
            "up" if open => self.emoji_selected = (self.emoji_selected + count - 1) % count,
            "down" if open => self.emoji_selected = (self.emoji_selected + 1) % count,
            "enter" if open => self.accept_emoji(self.emoji_selected),
            "escape" if open => self.emoji_dismissed = true,
            "enter" => self.send(cx),
            "backspace" => {
                if let Some((at, _)) = self.draft.grapheme_indices(true).next_back() {
                    self.draft.truncate(at);
                }
                self.emoji_dismissed = false;
            }
            // Tab arrives as an action; see `render`.
            "tab" => return,
            _ => {
                let Some(typed) = keystroke.key_char.as_deref() else {
                    return;
                };
                self.draft.push_str(typed);
                // A shortcode finished by hand becomes its emoji at the closing colon.
                if typed == ":" {
                    self.draft = emoji::replace_shortcodes(&self.draft);
                }
                self.emoji_selected = 0;
                self.emoji_dismissed = false;
            }
        }
        self.emoji_selected = self
            .emoji_selected
            .min(self.emoji_matches().len().saturating_sub(1));
        cx.stop_propagation();
        cx.notify();
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let conversations = SESSIONS.iter().map(|&(title, when, status, preview)| {
            Conversation::new(title)
                .when(when)
                .status(status)
                .preview(preview)
        });
        Sidebar::new(Edge::Left)
            .w(px(288.))
            .child(
                ConversationList::new("sessions")
                    .conversations(conversations)
                    .selected(Some(self.session))
                    .search(
                        self.session_query.clone(),
                        TextField::new()
                            .icon(IconName::Search)
                            .placeholder(cx.strings().search_conversations.clone())
                            .when(!self.session_query.is_empty(), |field| {
                                field.value(self.session_query.clone())
                            }),
                    )
                    .archived(
                        self.archived,
                        cx.listener(|this, archived: &bool, _, cx| {
                            this.archived = *archived;
                            cx.notify();
                        }),
                    )
                    .on_new(|_, _| {})
                    .on_open(cx.listener(|this, index: &usize, _, cx| {
                        this.session = *index;
                        cx.notify();
                    }))
                    .on_more(|_, _, _, _| {}),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.sm)
                    .p(theme.spacing.sm)
                    .border_t_1()
                    .border_color(theme.colors.separator)
                    .child(Avatar::person("UT"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(Label::new("uthree").size(TextSize::Small))
                            .child(
                                Label::new("auris-studio")
                                    .size(TextSize::XSmall)
                                    .color(TextColor::Faint),
                            ),
                    )
                    .child(Button::icon_only("settings", IconName::Settings).tooltip("Settings…")),
            )
    }

    /// The conversation so far, as the session's entries. The diff, the plan and the code
    /// output are rows the app draws itself.
    fn conversation(model: usize, ask: Option<bool>) -> Vec<ChatEntry> {
        let mut entries = vec![
            ChatEntry::user(
                "The playback test fails about one run in ten on Windows. Find out why and fix it.",
            )
            .attachment("engine/tests/playback.rs"),
            ChatEntry::reasoning(
                "Thought for 9 s",
                "One in ten points at a race rather than a logic error. The test starts the transport and reads the position straight away; if the audio thread has not taken the first block yet, the position is still zero.",
            ),
            ChatEntry::tool("bash", "Ran the test 50 times", ToolState::Succeeded)
                .icon(IconName::Code)
                .detail("$ for i in $(seq 50); do cargo test -p auris-engine playback; done\n→ 6 failures in 50 runs"),
            ChatEntry::tool("read", "Read engine/src/transport.rs", ToolState::Succeeded)
                .icon(IconName::Eye),
            ChatEntry::tool("grep", "Searched for position()", ToolState::Succeeded)
                .icon(IconName::Search),
            ChatEntry::tool("edit", "Edited engine/src/transport.rs", ToolState::Succeeded)
                .icon(IconName::File),
            ChatEntry::custom(|_, _| {
                CodeBlock::new(
                    "output",
                    "test playback::starts_from_zero ... FAILED\n\nassertion `left == right` failed\n  left: 0\n right: 512\n\nfailures: 1 of 50 runs",
                )
                .title("cargo test -p auris-engine playback")
                .copyable()
                .into_any_element()
            }),
            ChatEntry::assistant(
                "Found it. `play()` returns **before** the audio thread has taken its first block, so a position read right after it can still be zero.\n\n| Platform | Runs | Failures |\n|---|---|---|\n| Windows | 50 | 6 |\n| macOS | 50 | 0 |\n\nThe fix makes `play()` wait for the first block to be acknowledged, with a timeout so a stalled device cannot hang the UI:\n\n1. Send `Command::Play`\n2. Wait up to *250 ms* for the acknowledgement\n3. Report `DeviceStalled` otherwise ([why a timeout](https://docs.rs/crossbeam-channel))",
            )
            .meta(format!("{} · 41 s", MODELS[model].0)),
            ChatEntry::custom(|_, _| {
                DiffBlock::new("engine/src/transport.rs")
                    .lines([
                        DiffLine::Hunk("@@ -88,7 +88,11 @@ impl Transport".into()),
                        DiffLine::Context(88, "    pub fn play(&mut self) -> Result<()> {".into()),
                        DiffLine::Context(89, "        self.commands.send(Command::Play)?;".into()),
                        DiffLine::Removed(90, "        Ok(())".into()),
                        DiffLine::Added(90, "        // The audio thread acknowledges the first block it renders.".into()),
                        DiffLine::Added(91, "        self.started".into()),
                        DiffLine::Added(92, "            .recv_timeout(START_TIMEOUT)".into()),
                        DiffLine::Added(93, "            .map_err(|_| Error::DeviceStalled)".into()),
                        DiffLine::Context(94, "    }".into()),
                    ])
                    .action(Button::new("open-file", "Open").size(ControlSize::Small).ghost())
                    .into_any_element()
            }),
            ChatEntry::custom(|_, _| {
                StepList::new("tasks")
                    .step("Reproduce the failure", StepState::Done)
                    .step("Find the cause", StepState::Done)
                    .step("Fix the start-up race", StepState::Done)
                    .step_with_detail(
                        "Run the full test suite",
                        "Waiting for your approval",
                        StepState::Running,
                    )
                    .into_any_element()
            }),
        ];
        entries.push(match ask {
            Some(false) => ChatEntry::choices(
                "The same race is in the recorder. Fix it there too?",
                [
                    Choice::new("Fix both").detail("One change, two files"),
                    Choice::new("Only playback").detail("Leave the recorder for a separate change"),
                    Choice::new("Show me the recorder first"),
                ],
            ),
            Some(true) => ChatEntry::choices(
                "Which platforms should the test suite run on?",
                ["Windows", "macOS", "Linux"],
            )
            .multiple(),
            None => ChatEntry::approval("Run `cargo test --workspace`?")
                .body("Runs about 2,400 tests. Nothing is written outside target/.")
                .allow_label("Run")
                .offer_always(),
        });
        entries
    }

    /// What the mock agent does with an approval: say what it would do next.
    fn decided(&mut self, event: &ChatEvent, cx: &mut Context<Self>) {
        let decision = match event {
            ChatEvent::Decided { decision, .. } => decision,
            // A real application opens the file; the mock says so in the transcript.
            ChatEvent::OpenAttachment { attachment, .. } => {
                let opened = format!("Opened {}", attachment.label);
                self.chat.update(cx, |chat, cx| {
                    chat.push(ChatEntry::status(opened), cx);
                });
                return;
            }
            ChatEvent::Chose { picked, .. } => {
                let reply = format!(
                    "Going with option {}.",
                    picked
                        .iter()
                        .map(|index| (index + 1).to_string())
                        .collect::<Vec<_>>()
                        .join(" and ")
                );
                self.chat.update(cx, |chat, cx| {
                    chat.push(ChatEntry::assistant(reply), cx);
                });
                return;
            }
        };
        let reply = match decision {
            Decision::Allow | Decision::AlwaysAllow => {
                "Running the workspace tests now. I will report back when they finish."
            }
            Decision::Deny => "Understood. I will leave the tests for you to run.",
        };
        let model = self.model;
        self.chat.update(cx, |chat, cx| {
            chat.push(
                ChatEntry::assistant(reply).meta(format!("{} · 2 s", MODELS[model].0)),
                cx,
            );
        });
        // Once the tests may run, the mock agent also wants to push, and that leaves the
        // machine, so it asks in a dialog rather than in the transcript.
        if *decision != Decision::Deny && self.permission != PermissionMode::Bypass {
            self.push_request = true;
        }
        self.activity = (*decision != Decision::Deny).then_some(AgentPhase::Tool);
        cx.notify();
    }

    fn changes_pane(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let running = self.activity == Some(AgentPhase::Tool);
        let plan = PlanView::new("plan")
            .step("Reproduce the failure", StepState::Done)
            .step("Find the cause", StepState::Done)
            .step("Fix the start-up race", StepState::Done)
            .step_with_detail(
                "Run the full test suite",
                if running {
                    "cargo test --workspace"
                } else {
                    "Waiting for your approval"
                },
                StepState::Running,
            )
            .step("Push the branch", StepState::Pending);
        let files = ChangedFiles::new("changed")
            .file(FileChange::new("engine/src/transport.rs", 9, 1))
            .file(FileChange::new("engine/tests/playback.rs", 4, 6))
            .file(FileChange::new("engine/src/error.rs", 3, 0).kind(ChangeKind::Added))
            .action(
                Button::new("keep-all", "Keep all")
                    .size(ControlSize::Small)
                    .ghost(),
            )
            .on_open(|_, _, _| {});
        Sidebar::new(Edge::Right)
            .w(px(320.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(theme.density.toolbar)
                    .px(theme.spacing.sm)
                    .border_b_1()
                    .border_color(theme.colors.border)
                    .child(
                        Tabs::new("pane-tabs", ["Changes", "Tasks", "Terminal"], self.pane_tab)
                            .on_select(cx.listener(|this, index: &usize, _, cx| {
                                this.pane_tab = *index;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(theme.spacing.xxs)
                    .p(theme.spacing.sm)
                    .child(plan)
                    .child(div().h(theme.spacing.sm))
                    .child(files)
                    .child(
                        div()
                            .flex()
                            .px(theme.spacing.sm)
                            .py(theme.spacing.xs)
                            .child(Badge::new("claude/fix-playback").icon(IconName::Code)),
                    )
                    .child(div().h(theme.spacing.lg))
                    .child(
                        TaskProgress::new("tests", "Workspace tests")
                            .icon(IconName::Code)
                            .state(atelier::TaskState::Queued)
                            .detail("Starts when you allow it"),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .gap(theme.spacing.sm)
                            .p(theme.spacing.sm)
                            .child(
                                div()
                                    .flex_1()
                                    .child(Button::new("commit", "Commit…").full_width()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(Button::new("pr", "Create PR…").full_width()),
                            ),
                    ),
            )
    }
}

impl Render for AgentDesktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.autofocus) {
            window.focus(&self.input, cx);
        }
        let theme = cx.theme().clone();
        // The session list goes first when the window narrows, so the conversation keeps room
        // to read.
        let sidebar = window.viewport_size().width >= px(SIDEBAR_MIN_WINDOW);
        let switch = common::theme_switch(self, cx);
        let (title, _, status, _) = SESSIONS[self.session];
        let (model, model_logo) = MODELS[self.model];
        let model_menu = self.model_menu.then(|| self.model_menu(cx));
        WindowFrame::new()
            .font(theme.typography.ui.clone())
            .text_color(theme.colors.text)
            .size_full()
            .flex()
            .flex_col()
            .child(
                TitleBar::new()
                    .app_icon(common::app_icon("agent-desktop"))
                    .leading(
                        Button::icon_only("toggle-sidebar", IconName::SidebarLeft)
                            .tooltip("Hide sidebar"),
                    )
                    .leading(Button::icon_only("back", IconName::ChevronLeft).tooltip("Back"))
                    .leading(
                        Button::icon_only("forward", IconName::ChevronRight).tooltip("Forward"),
                    )
                    .title(title)
                    .child(atelier::agent::AgentStatusLabel::new(status))
                    .trailing(switch)
                    .trailing(Divider::vertical())
                    .trailing(Button::icon_only("terminal", IconName::Code).tooltip("Terminal"))
                    .trailing(Button::icon_only("files", IconName::Folder).tooltip("Files"))
                    .trailing(Button::icon_only("more", IconName::More).tooltip("More…")),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(sidebar, |row| row.child(self.sidebar(cx)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .bg(theme.colors.surface)
                            .child(self.chat.clone())
                            .children(self.activity.map(|phase| {
                                div().flex().justify_center().px(theme.spacing.xl).child(
                                    div()
                                        .w_full()
                                        .max_w(px(780.))
                                        .px(theme.spacing.sm)
                                        .pb(theme.spacing.xs)
                                        .child(self.activity_strip(phase)),
                                )
                            }))
                            .child(
                                div()
                                    .flex()
                                    .justify_center()
                                    .px(theme.spacing.xl)
                                    .pb(theme.spacing.lg)
                                    .child(
                                        div()
                                            .relative()
                                            .w_full()
                                            .max_w(px(780.))
                                            .child(self.waiting_messages(cx))
                                            .child(
                                                Composer::new("composer")
                                                    .placeholder(
                                                        "Reply, or describe the next change…",
                                                    )
                                                    .input(self.draft_input(window, cx))
                                                    .empty(self.draft.is_empty())
                                                    .focused(self.input.is_focused(window))
                                                    .when_some(
                                                        self.emoji_list(cx),
                                                        Composer::completions,
                                                    )
                                                    .on_send(cx.listener(|this, _, _, cx| {
                                                        this.send(cx);
                                                        cx.notify();
                                                    }))
                                                    .context(
                                                        ContextChip::new(
                                                            "ctx-file",
                                                            IconName::File,
                                                            "transport.rs",
                                                        )
                                                        .on_remove(|_, _, _| {}),
                                                    )
                                                    .model(model)
                                                    .model_logo(model_logo)
                                                    .control(
                                                        PermissionPicker::new(
                                                            "permission",
                                                            self.permission,
                                                        )
                                                        .on_select(cx.listener(
                                                            |this, mode: &PermissionMode, _, cx| {
                                                                this.permission = *mode;
                                                                cx.notify();
                                                            },
                                                        )),
                                                    )
                                                    .usage(
                                                        UsageMeter::new("usage")
                                                            .limit(
                                                                UsageLimit::new(
                                                                    "5-hour window",
                                                                    0.62,
                                                                )
                                                                .resets("in 1 h 40 min"),
                                                            )
                                                            .limit(
                                                                UsageLimit::new("Weekly", 0.41)
                                                                    .resets("Mon 09:00"),
                                                            )
                                                            .on_click(|_, _, _| {}),
                                                    )
                                                    .on_model(cx.listener(|this, _, _, cx| {
                                                        this.model_menu = !this.model_menu;
                                                        cx.notify();
                                                    })),
                                            )
                                            // The picker opens upward from the composer's
                                            // bottom row, over the transcript.
                                            .children(model_menu.map(|menu| {
                                                div()
                                                    .absolute()
                                                    .bottom(px(52.))
                                                    .left(px(44.))
                                                    .child(menu)
                                            })),
                                    ),
                            ),
                    )
                    .child(self.changes_pane(cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.md)
                    .h(px(24.))
                    .px(theme.spacing.md)
                    .bg(theme.colors.chrome)
                    .border_t_1()
                    .border_color(theme.colors.border)
                    .child(
                        Label::new(self.permission.label(cx))
                            .size(TextSize::XSmall)
                            .color(if self.permission.warns() {
                                TextColor::Danger
                            } else {
                                TextColor::Muted
                            }),
                    )
                    .child(
                        Label::new("Context 38 %")
                            .size(TextSize::XSmall)
                            .color(TextColor::Faint),
                    )
                    .child(div().flex_1())
                    .child(Badge::new("1 waiting").tone(Tone::Warning).dot()),
            )
            .children(self.push_dialog(cx))
    }
}

impl AgentDesktop {
    /// The messages waiting for the turn to end, between the transcript and the composer.
    fn waiting_messages(&self, cx: &mut Context<Self>) -> MessageQueue {
        MessageQueue::new("queue")
            .messages(self.queue.iter().cloned())
            .paused(self.queue_paused)
            .editable(self.draft.is_empty())
            .on_pause(cx.listener(|this, paused: &bool, _, cx| {
                this.queue_paused = *paused;
                cx.notify();
            }))
            .on_send_now(cx.listener(|this, index: &usize, _, cx| {
                let text = this.queue.remove(*index);
                this.chat.update(cx, |chat, cx| {
                    chat.jump_to_latest(cx);
                    chat.push(ChatEntry::user(text), cx);
                });
                cx.notify();
            }))
            .on_edit(cx.listener(|this, index: &usize, _, cx| {
                this.draft = this.queue.remove(*index);
                cx.notify();
            }))
            .on_remove(cx.listener(|this, index: &usize, _, cx| {
                this.queue.remove(*index);
                cx.notify();
            }))
    }

    /// The running turn's line above the composer. The figures are fixed in this mock; an app
    /// passes what its backend reports.
    fn activity_strip(&self, phase: AgentPhase) -> AgentActivity {
        let activity = AgentActivity::new("activity", phase)
            .elapsed(std::time::Duration::from_secs(47))
            .context(0.38);
        match phase {
            AgentPhase::Approval => activity.detail("Run `cargo test --workspace`?"),
            AgentPhase::Tool => activity.detail("cargo test --workspace"),
            AgentPhase::Writing | AgentPhase::Thinking => activity.tokens(1_240).rate(62.),
            AgentPhase::Compacting => activity.progress(0.4).context(0.93),
            _ => activity,
        }
    }

    /// The mock agent's request to push, over the whole window until it is answered.
    fn push_dialog(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        self.push_request.then(|| {
            ApprovalDialog::new("push", "Push claude/fix-playback to origin?")
                .body("Publishes 2 commits to GitHub. Pushing can be undone only by a force-push.")
                .command("git push origin claude/fix-playback")
                .allow_label("Push")
                .offer_always()
                .on_decide(cx.listener(|this, decision: &Decision, window, cx| {
                    this.push_request = false;
                    let reply = match decision {
                        Decision::Deny => ChatEntry::status("Push denied"),
                        _ => ChatEntry::tool(
                            "bash",
                            "Pushed claude/fix-playback",
                            ToolState::Succeeded,
                        )
                        .icon(IconName::Code),
                    };
                    this.chat.update(cx, |chat, cx| {
                        chat.push(reply, cx);
                    });
                    // Back to the composer, where the person was.
                    window.focus(&this.input, cx);
                    cx.notify();
                }))
        })
    }
}

impl AgentDesktop {
    /// The composer's text: what is typed and a caret, taking keys while focused.
    fn draft_input(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let focused = self.input.is_focused(window);
        div()
            .id("draft")
            .key_context("Draft")
            .track_focus(&self.input)
            .on_key_down(cx.listener(Self::key_down))
            // Tab accepts a suggestion while the list is open, and moves focus on otherwise.
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                if this.emoji_matches().is_empty() {
                    window.focus_next(cx);
                } else {
                    this.accept_emoji(this.emoji_selected);
                    cx.notify();
                }
            }))
            .flex()
            .flex_wrap()
            .items_start()
            .min_h(theme.typography.size_md * 3.)
            .text_color(theme.colors.text)
            .cursor_text()
            .child(self.draft.clone())
            .when(focused, |input| {
                input.child(
                    div()
                        .w(px(1.5))
                        .h(theme.typography.size_md * 1.3)
                        .bg(theme.colors.accent),
                )
            })
    }

    /// The emoji suggestions for the shortcode being typed, while there are any.
    fn emoji_list(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let matches = self.emoji_matches();
        (!matches.is_empty()).then(|| {
            emoji::completions("emoji", &matches)
                .selected(Some(self.emoji_selected))
                .on_select(cx.listener(|this, index: &usize, window, cx| {
                    this.accept_emoji(*index);
                    window.focus(&this.input, cx);
                    cx.notify();
                }))
        })
    }
}

/// Narrowest window that still shows the session list.
const SIDEBAR_MIN_WINDOW: f32 = 1080.;

fn main() {
    common::run("Agent", 1500., 940., |choice, cx| {
        let chat = cx.new(|_| {
            ChatView::new("chat")
                .reading_width(px(780.))
                .open_attachments()
        });
        chat.update(cx, |chat, cx| {
            let ask = common::argument("--ask").map(|kind| kind == "multiple");
            chat.replace(AgentDesktop::conversation(0, ask), cx);
            // `--short` keeps only what the two speakers said, to see an answer whole.
            if std::env::args().any(|arg| arg == "--short") {
                let rows: Vec<_> = chat
                    .entries()
                    .filter(|(_, entry)| {
                        matches!(
                            entry,
                            ChatEntry::Tool { .. }
                                | ChatEntry::Custom(_)
                                | ChatEntry::Reasoning { .. }
                        )
                    })
                    .map(|(id, _)| id)
                    .collect();
                for id in rows {
                    chat.remove(id, cx);
                }
            }
            chat.set_logo(Some(MODELS[0].1.into()), cx);
            // The bash call starts open, to show what a tool row holds.
            let bash = chat.entries().nth(2).map(|(id, _)| id);
            if let Some(id) = bash {
                chat.set_open(id, true, cx);
            }
        });
        cx.subscribe(
            &chat,
            |this: &mut AgentDesktop, _, event: &ChatEvent, cx| this.decided(event, cx),
        )
        .detach();
        AgentDesktop {
            choice,
            session: 0,
            pane_tab: 0,
            draft: common::argument("--draft").unwrap_or_default(),
            emoji_selected: 0,
            emoji_dismissed: false,
            input: cx.focus_handle(),
            chat,
            autofocus: true,
            model: 0,
            model_menu: false,
            permission: match common::argument("--permission").as_deref() {
                Some("bypass") => PermissionMode::Bypass,
                Some("plan") => PermissionMode::Plan,
                _ => PermissionMode::Ask,
            },
            push_request: std::env::args().any(|arg| arg == "--push-request"),
            activity: Some(match common::argument("--activity").as_deref() {
                Some("tool") => AgentPhase::Tool,
                Some("thinking") => AgentPhase::Thinking,
                Some("writing") => AgentPhase::Writing,
                Some("compacting") => AgentPhase::Compacting,
                _ => AgentPhase::Approval,
            }),
            queue: if std::env::args().any(|arg| arg == "--queue") {
                vec![
                    "Also check the recorder for the same race".into(),
                    "Then update the CHANGELOG\nunder Fixed".into(),
                ]
            } else {
                Vec::new()
            },
            queue_paused: false,
            session_query: common::argument("--search").unwrap_or_default(),
            archived: false,
        }
    });
}
