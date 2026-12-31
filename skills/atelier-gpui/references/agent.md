# Agent surfaces

`use atelier::agent::*;` The pieces take plain values; map your own conversation model onto
them. They know nothing about providers or transport.

## Principles

- **One colour for the AI** (`colors.agent`). Agent avatar, running work, AI drafts, the
  `Agent` button variant, `Tone::Agent` badges. Nothing else.
- **Two voices, two forms.** The person: a bubble on the trailing edge (`UserMessage`). The
  agent: full-width prose (`AssistantMessage`). **When only these two speak, leave out the
  agent's identity line** with `AssistantMessage::anonymous()`: the bubble already says which
  voice is the person, so a name and avatar on every answer only repeat it (Auris's compose
  window does this; its people said the name was noise). Keep the identity line — `.name(..)`,
  with the avatar — only where more than one agent or person speaks. An anonymous message moves
  its `.meta(..)` into the footer.
- **Name a model with its provider's mark.** `ProviderLogo` (`Anthropic`, `OpenAi`, `Google`,
  `Local`) goes in the model picker (one `MenuItem::icon(logo)` per model, grouped under a
  `Label::caption(logo.label())` per provider), on the current model (`Composer::model_logo`) and
  as the agent's avatar (`AssistantMessage::logo`, `ThinkingIndicator::logo`, `AgentPanel::logo`,
  `Avatar::logo`) in place of the gradient sparkle. The marks are simplified, single-colour
  identifiers drawn in the text colour, never in brand colours; to show a provider's official
  logo, pass its file through `IconSource::svg/image` and follow that provider's brand rules.
- **The answer leads; the work folds.** Reasoning and tool calls are collapsed one-liners
  (`ReasoningBlock`, `ToolCall` in a `ToolGroup`) that open on click.
- **Ask before acting on something the person owns.** `ApprovalCard` names the verb and object;
  Deny is always present; destructive approvals use `.destructive()`.
- **Mark the agent's work where it lives** — in the canvas, not only in chat — and let it be kept
  or undone there.
- **Status by shape and colour**: `AgentStatus` has `label()`, `mark()` and `color(theme)`.

## The conversation view

`ChatView` is the conversation as one view you hold: the entries, which rows are open, and
where the person is reading. Use it rather than pushing rows into `AgentPanel::entry` each frame
once the conversation streams or grows.

```rust
let chat = cx.new(|_| ChatView::new("chat"));             // side panel
let chat = cx.new(|_| ChatView::new("chat").reading_width(px(780.)).open_attachments());
cx.subscribe(&chat, |app, _, event: &ChatEvent, cx| match event {
    ChatEvent::Decided { entry, decision } => app.agent.answer(*entry, *decision),
    ChatEvent::Chose { entry, picked } => app.agent.answer_choices(*entry, picked),
    ChatEvent::OpenAttachment { attachment, .. } => app.open(&attachment.label, cx),
}).detach();

chat.update(cx, |chat, cx| {
    chat.push(ChatEntry::user(text).attachment("song.toml")
        .attachment(ChatAttachment::new("Piano · bars 17–24").icon(IconName::Music)), cx);
    chat.set_thinking(Some("Reading the score".into()), cx);   // before the first token
    let call = chat.push(ChatEntry::tool("read_notes", "Read 96 notes", ToolState::Running).icon(IconName::Eye), cx);
    chat.append(call, &json, cx);                              // the call's detail
    chat.set_tool_state(call, ToolState::Succeeded, cx);
    chat.set_thinking(None, cx);
    let answer = chat.push(ChatEntry::streaming().meta("Claude Opus 5.5"), cx);
    chat.append(answer, delta, cx);                            // as tokens arrive
    chat.finish(answer, cx);
    chat.push(ChatEntry::approval("Create “Pad swell” on Strings?").body("Adds one clip.").allow_label("Create").offer_always(), cx);
    chat.push(ChatEntry::custom(|_, _| DiffBlock::new("song.toml").into_any_element()), cx);
});
AgentPanel::new("agent", title).status(status).chat(chat.clone()).composer(composer)
```

- **An empty conversation centres the composer**: `.centred(conversation_is_empty)` stands it in
  the middle of the panel, under `.heading("Arrange this song")` and `.hint(..)` if given, with
  the empty state (suggestions, a loading or error notice) below it. Pass `false` from the first
  message on and it moves to the foot. The heading says what the conversation is for, never a
  greeting. Web: `.at-agent-start` with `.at-agent-start__heading` and `__below`.
- It **follows the end while the person is there** and stays put once they scroll up; what
  arrives meanwhile is counted on a "jump to latest" button (`Strings::new_messages`). Call
  `jump_to_latest` when the person sends, so they see the answer.
- **Consecutive tool calls fold into one `ToolGroup`** titled with `Strings::used_tools`; a call
  with a `.detail(..)` opens on click. Reasoning opens on click too. `set_open` opens one from
  code.
- **An approval answered folds into one line** ("Allowed: Run the tests?") and emits
  `ChatEvent::Decided`; `answer(id, decision)` records one the runtime decided by rule;
  `awaiting_approval()` says whether one waits.
- **Attachments** are chips above the person's bubble: a label is a file, a `ChatAttachment`
  names another kind with its icon. With `open_attachments()` a chip is a tab stop that emits
  `ChatEvent::OpenAttachment { entry, index, attachment }` on a click, Enter or Space; open the
  file or a preview there. Don't rebuild `UserMessage` with chips of your own for this.
- Messages carry a hover copy button (`without_copy_buttons()` to leave them out); answers take
  the provider's mark from `set_logo`; `anonymous()` drops the identity line.
- `replace(entries)` opens another conversation at its end; `capacity(n)` keeps the last n;
  `transcript_text()` gives the whole conversation as text; `entries()`/`entry(id)` read it
  back; `update_entry(id, |entry| ..)` changes anything else.
- **A question with fixed answers** is `ChatEntry::choices(question, [Choice::new("Fix both")
  .detail("One change, two files"), ..])`, or `.multiple()` for checkboxes and Send. Picking
  emits `ChatEvent::Chose` and the card shows the pick; a message the person sends after it
  closes it too (`choices_open(id)`); `choose(id, picked)` records an answer from elsewhere.
- Answers are drawn as `Markdown` (below).
- Rows it has no kind for (diffs, plans) go in as `ChatEntry::custom(..)`.

On the web, `chat(element, { panel, logo, strings })` from `atelier.js` is the same view; see
`web/README.md`.

## Questions, the queue and the conversation list

- `ChoiceCard::new(id, question).options([..]).on_choose(|picked, ..|)` is the card on its own,
  for a transcript you draw yourself: one answer answers on a press (`ListItem`s); `.multiple(true)`
  ticks `Checkbox`es (held by the card unless you pass `.picked(..)` and `.on_toggle(..)`) and
  sends with Send. `.answered(picked)` shows the pick and takes no more input. Options are
  `{id}-option-{i}`, Send `{id}-send`.
- `MessageQueue::new(id).messages(queued).paused(paused).editable(draft_is_empty)` sits between
  the transcript and the composer while messages wait for the turn to end (`Composer::queue`
  sends them there). It counts them (`Strings::queued`), pauses and resumes, and per message
  offers "Send now" (stop the reply, send this next), "Edit" (back into the composer) and remove:
  `.on_send_now`, `.on_edit`, `.on_remove`, `.on_pause`. The application keeps the queue and
  sends the first when a turn ends. It hides itself while empty.
- `ConversationList::new(id).conversations([Conversation::new(title).preview(..).when("2 min")
  .status(AgentStatus::Running)])` is the history page or sidebar: "New conversation"
  (`.on_new`), your search field and its text (`.search(query, field)`, every word must match the
  title or preview), Recent and Archived (`.archived(bool, ..)`), and a `ConversationRow` per
  conversation with a "More actions" button (`.on_more(|index, click, ..|)`, open your menu at
  the click). Untitled ones read `Strings::untitled`; nothing found shows an `EmptyState`.
  `ConversationRow::preview(..)` and `::on_more(..)` give a row of your own the same two lines.

## Markdown

`Markdown::new(id, source)` draws what an agent writes: paragraphs, headings, bullet, numbered
and task lists (nested), quotes, fenced code with its language and a copy button, GitHub tables,
rules, bold, italic, struck text, inline code and links. Every block is a `SelectableText`
(`{id}-block-N` in reading order), all in one `SelectionScope` so a drag runs across blocks,
and a click on a link opens it, or goes to `.on_link(|url, ..|)`
for links into the project. Raw HTML is shown as text. `.plain()` drops selection and links for
text without a stable id. `AssistantMessage` and `ChatView` answers use it already; use it as
well for plans, release notes and tool results that are Markdown. `SelectableText::styles(..)`
and `::link(..)` are the pieces it is built from, for rich text of your own.

## Approvals and permission modes

Ask in the transcript (`ChatEntry::approval`) when the person is reading the conversation. Ask
in a modal when the request must stop everything: the conversation is hidden, or the action
leaves the machine (a push, a payment, an e-mail).

```rust
ApprovalDialog::new("push", "Push claude/fix-playback to origin?")
    .body("Publishes 2 commits. Pushing can be undone only by a force-push.")
    .command("git push origin claude/fix-playback")   // the exact command, as a terminal line
    .allow_label("Push")                                // the verb, never "OK"
    .offer_always()
    .reviewing(auto_review_running)                     // only Deny pressable meanwhile
    .on_decide(cx.listener(|this, decision: &Decision, window, cx| { .. }))
```

Draw it while the request waits; it lays itself over the window. Deny takes focus, Escape and a
press outside deny. Put focus back where the person was when you stop drawing it. Any other
modal question is a `Dialog` (`.icon(IconName::Trash, Tone::Danger)`, `.body(..)`,
`.action(Button)` safe choice first, `.on_dismiss(..)`).

The permission mode sits in the composer row:
`.control(PermissionPicker::new("permission", mode).modes([Plan, Ask, AcceptEdits, Bypass]).on_select(..))`.
Offer only the modes your runtime enforces. `Bypass` stays red while chosen; do not add a
second warning for it. Show the mode in the status bar too (`mode.label(cx)`).

## What the agent is doing, its plan, its changes

While a turn runs, put one `AgentActivity` line above the composer (or in the status bar) and
remove it when the turn ends; `AgentStatusLabel` says how it ended.

```rust
AgentActivity::new("activity", AgentPhase::Tool)
    .detail("cargo test --workspace")      // what the phase is working on
    .elapsed(turn_started.elapsed())
    .rate(tokens_per_second)               // while Writing
    .context(used / window)                // ring: warns past 80 %, alarms past 95 %
```

Pass only the figures your backend reports. `AgentPhase::Approval` is the one phase drawn in the
warning colour; use it while a `ChatEntry::approval` or `ApprovalDialog` waits.

The plan and the files changed go in the side pane, plan first:

```rust
PlanView::new("plan")                      // folds to the step in progress when its header is pressed
    .step("Find the cause", StepState::Done)
    .step_with_detail("Run the tests", "cargo test --workspace", StepState::Running)
ChangedFiles::new("changed")
    .file(FileChange::new("engine/src/transport.rs", 9, 1))
    .file(FileChange::new("engine/src/error.rs", 3, 0).kind(ChangeKind::Added))
    .action(Button::new("keep", "Keep all").size(ControlSize::Small).ghost())
    .on_open(cx.listener(|this, index: &usize, window, cx| this.open_diff(*index, window, cx)))
```

Rebuild both from the agent's latest plan and diff each frame; neither keeps a copy.

## The panel

```rust
AgentPanel::new("agent", conversation_title)
    .logo(ProviderLogo::Anthropic)           // the header avatar: the answering provider's mark
    .status(AgentStatus::Running)            // gradient edge appears while running
    .status_detail("3 tools · 14 s")
    .action(Button::icon_only("history", IconName::History).tooltip("Conversations"))
    .action(Button::icon_only("new", IconName::Plus).tooltip("New conversation"))
    .on_close(cx.listener(|this, _, _, cx| { this.agent_open = false; cx.notify(); }))
    .entry(UserMessage::new(text).attachment(ContextChip::new("c1", IconName::Music, "Piano · bars 17–24")))
    .entry(ReasoningBlock::new("r1", "Thought for 6 s", reasoning).open(open).on_toggle(..))
    .entry(ToolGroup::new("Used 3 tools")
        .call(ToolCall::new("t1", "read_notes", "Read 96 notes", ToolState::Succeeded).icon(IconName::Eye))
        .call(ToolCall::new("t2", "edit_notes", "Revoiced bars 17–24", ToolState::Running).detail(json)))
    .entry(AssistantMessage::new(markdownish).logo(ProviderLogo::Anthropic).meta("Claude Opus 5.5 · 14 s").streaming(false)
        .action(CopyButton::new("copy", markdownish.clone())))
    .entry(ApprovalCard::new("a1", "Create \u{201c}Pad swell\u{201d} on Strings?")
        .body("Adds one clip in bars 17–32. Nothing existing is replaced.")
        .allow_label("Create").on_allow(..).on_deny(..).on_always(..))
    .entry(ChatNotice::status("Context compacted"))
    .empty_state(/* greeting + SuggestionChips */)
    .composer(Composer::new("composer").input(your_input_view)
        .model("Claude Opus 5.5").model_logo(ProviderLogo::Anthropic)
        .context(chip).busy(running).on_send(..).on_stop(..).on_model(..))
```

Put the panel in a fixed-width (≈360–400 px), dismissible region on the trailing edge, with
`border_l_1()` in `colors.border`. The transcript scrolls inside the panel; the composer stays
pinned. Use `ThinkingIndicator::new("Reading the score")` before the first token, and
`AssistantMessage::streaming(true)` while text arrives (it hides footer actions and shows a
caret). Errors: `ChatNotice::error("Couldn't reach the model. Check your connection and try
again.").action(Button::new("retry", "Retry"))`.

`AssistantMessage` renders its text as `Markdown`. Pass a view of your own with
`.body(element)` only for something Markdown cannot say.

The composer's text area is a slot: pass your editable input entity with `.input(...)` and say
whether it holds text with `.empty(bool)` — the composer then shows the placeholder under your
input and disables Send while it is empty. Atelier does not ship a text editor; `.value(..)` is
for mock-ups.

The row under the text holds attach, the model picker (`.model(label)`, `.model_logo(logo)`,
`.on_model(..)`, which opens a `Popover` of `MenuItem`s grouped by provider) and
then your own `.control(..)`s before Send: the reasoning effort and fast mode as one
`EffortButton` (below), a voice picker as a small ghost button with a chevron. Keep them small and unfilled so the row stays one
line and Send is the only filled control in it. Do not rebuild the frame to add a control. Send
and Stop already follow the composer's corner (`Theme::concentric(radius_lg, spacing.sm)`); a
button you place in another rounded surface's corner does the same with `Button::radius(..)`.

### Effort and fast mode

Reasoning effort and fast mode are one control, because they are one trade: speed against
thought. `EffortButton::new(id, level).fast(fast).open(open)` sits in the composer row, showing
the level (and the bolt, latched, while fast mode is on), and opens an
`EffortPicker::new(id, levels, selected)` above it with `anchored` + `deferred`:

```rust
EffortPicker::new("effort", ["Low", "Medium", "High", "Max"], effort)
    .default_level(1)            // reset returns here; disabled while already there
    .fast(fast)                  // the bolt, top left, latches in the accent
    .on_select(cx.listener(|this, level: &usize, _, cx| { this.effort = *level; cx.notify() }))
    .on_fast(cx.listener(|this, _, _, cx| { this.fast = !this.fast; cx.notify() }))
    .on_reset(cx.listener(|this, _, _, cx| { this.effort = 1; this.fast = false; cx.notify() }))
    .autofocus(true)             // the arrows change the level as soon as it opens
```

Give the `EffortButton` a focus handle of the application's (`.track_focus(&handle)`) and close
the picker on Escape with `window.focus(&handle, cx)`, so focus returns to the button the way a
menu's does. `EffortPicker::slider_focus(&handle)` hands the slider one too, for focusing it at
some other moment.

The level reads in the accent at the top. The slider is a wide stepped track: the filled part
sparkles (still when `theme.motion.enabled` is off), a dot marks each step above the thumb, and
a click, a drag or the arrow keys, Home and End move it a step; the thumb glides there. Close the
picker on a press outside it (`on_mouse_down_out`), leaving presses on the button to toggle it.
The top level is a small treat: as the thumb glides onto it the fill runs from the accent into
`colors.agent_gradient`, the sparkles twinkle faster, the thumb glows in the agent's colour, the
level reads in `colors.agent`, and on landing a few sparks fly off the thumb (not when the
picker opens already there, and none with motion off). There is nothing to wire up.
`examples/auris_screens.rs` (`--screen compose --effort`) wires it up.

The model is not in the card. Switching models is its own choice, made with the composer's
model button (`Composer::model`, `.model_logo`, `.on_model`) beside the effort button, as in
Codex; the effort card only says how hard and how fast. `EffortPicker::model`, `model_icon` and
`on_model` are deprecated.

Use `.show_fast(false)` when the application offers reasoning effort without a fast mode.
The header keeps the level centred while leaving out the fast-mode control.
`.note("This model has no effort levels")` adds a muted line under the slider, for a model that
ignores the setting. `EffortButton::disabled(true)` greys the button while the effort cannot
change; close the picker then too. The tooltips come from `Strings` (`effort`, `fast_mode_on`,
`fast_mode_off`, `reset`). A short level name on the button ("Med") is the application's to
pass; the picker keeps the full one.

## Entry points

- `AgentToggle::new(id, open, status)` in the title bar; while the panel is hidden it shows the
  status mark (… ? ✓ !) so running and waiting turns are never invisible.
- `AskBar::new(id, "Ask about this song…").shortcut("⌘K")` where the work is — sidebar foot,
  inspector top — opening the panel or an inline prompt with the selection as context.
- `SuggestionChip` for prompt suggestions in the empty state.
- `ContextChip` for what will be sent: a track, a clip range, a file. `.on_remove(..)` makes it
  removable in the composer.
- `ConversationRow` for history lists; live conversations show their status instead of time.
- `StepList` for the agent's plan inside the transcript, and `TaskProgress::by_agent()` for long
  agent jobs (batch edits, renders) that outlive one message.
- Give transcript rows ids (`UserMessage::id`, `AssistantMessage::id`) so they fade in as
  they arrive; a `UserMessage` with an id also lets its text be selected and copied.

## Message actions

A message's own text is the first way to copy it: give `UserMessage` and `AssistantMessage` an
id and their text is selectable (`SelectableText`; the assistant's built-in Markdown as one
selection across its blocks). `ChatView` makes its whole transcript one `SelectionScope`, so a
drag runs from a question through the answer, its code, reasoning, tool output and errors into
the next message; a transcript of your own gets the same by wrapping its column in
`SelectionScope::new(id).scroll(&handle)`. Reasoning, tool details, `CodeBlock`, `DiffBlock`,
an `ApprovalCard`'s words and a `ChatNotice` with an `.id(..)` are selectable too. With your
own Markdown view in `AssistantMessage::body`, make it selectable there.

Put a message's actions — Copy, Retry, Edit — in its footer with `.action(..)`, on
`AssistantMessage` and `UserMessage` alike: small ghost **icon-only** buttons, Copy first
(`CopyButton::new(id, text)`, which shows a check and says "Copied" in its tooltip). Never a
labelled "Copy message" under every message: the transcript is for reading. The actions show
while the pointer is over the message and whenever the person moves with the keyboard, so Tab
still finds them; the row keeps its height, so nothing moves when they appear. Metadata (model,
time) stays visible. `.pin_actions()` keeps them drawn, for the answer the person is most likely
to act on next. A streaming answer hides its footer until it is done. On a card offering a
candidate (a title, a concept) the copy is the point: give it a label, `CopyButton::new(id,
title).label("Copy title")`.

The composer: `.tone(Tone::Warning)` draws its frame in that colour with a mark in the control
row while a mode needs remembering (approvals skipped); `.notice(ChatNotice::error(..))` puts a
line inside the frame above the controls; `.attach_disabled(true)` greys out attach.
`ContextChip::on_click` opens the attachment (a stop of its own, apart from remove), and
`.remove_label(..)` names the remove button's tooltip. A chip is at most 240 px wide
(`.max_width(..)` to change it) and never wider than the composer: a long file name is cut with
an ellipsis and shows whole on hover. `.remove_disabled(true)` keeps the remove button but turns
it off, for attachments that belong to a queued message.

An agent that takes the next message while a turn runs keeps Send beside Stop:
`.busy(running).queue(true)`. Stop comes first and Send stays in the corner; while busy, Send's
tooltip is `Strings::queue` ("Queue message", 「予約して送る」) and `on_send` is called as usual —
holding the message until the turn ends is yours. Without `.queue(..)`, Send becomes Stop.

What is left of the plan goes in the composer too, at the trailing end of the control row
before Send: `.usage(UsageMeter::new(id).limit(UsageLimit::new("5-hour window", used).resets("in
1 h 40 min")).limit(UsageLimit::new("Weekly", used)))`, with `used` from 0 to 1. The meter shows
the limit closest to running out as a 14 px ring that drains and "28 % left"; hovering lists
every limit with its share used and reset time. It stays faint while there is room and turns to
warning under 20 % left and danger under 5 % (`.warn_below`, `.danger_below`); a spent limit
says when it resets instead of a percentage. `.on_click` opens the plan's usage page. Do not
put usage in the status bar or the panel header as well: one place, where the person sends.

What one run cost goes on the card of what it made (a take, a draft, a generated file), not in
the composer: `RunCost::new(id, elapsed).tokens(input, output)` is a faint mono "1:24 · 14k
tok" whose tooltip splits the tokens (`Strings::tokens_in_out`). While the run goes on, pass the
time so far each frame with `.running(true)`, which lifts it to the muted colour.

## Words

Components draw their own words — tooltips, Send, "Copied", Allow and Deny, states — from
`atelier::Strings`, English by default. Install another set once at start-up:
`atelier::Strings::japanese().install(cx)` or your own `Strings { .. }`. A label passed to a
component (`CopyButton::label`, `ApprovalCard::allow_label`, `Composer::placeholder`) still
wins.

## Previewing an attachment

A `ContextChip` that opens shows its attachment in a `Card` over the transcript or above the
composer: the file's name as the title with a ghost `Button::icon_only(id, IconName::Close)` at
the trailing end, then the content — text in `SelectableText::mono()`, an image fitted inside,
audio in an `AudioPlayer`. Cap it at about half the panel's height and scroll inside. While it
loads show a `Skeleton`; when it fails, a `ChatNotice::error` saying what to do.

## Completions in the composer

Slash commands, model names and mentions complete in a `Completions` list over the composer:

```rust
Composer::new("composer").input(input).completions(
    Completions::new("slash")
        .items(matches.iter().map(|m| Completion::new(m.name).description(m.help).matched(m.hits)))
        .selected(Some(self.completion))
        .on_select(cx.listener(|this, index, window, cx| this.accept(*index, window, cx))),
)
```

Focus stays in the input. From there Up and Down move `selected` (the list keeps it in view),
Tab accepts it, Enter accepts it only while the list is open and otherwise sends, and Escape
closes the list and leaves the text. Show it as soon as the trigger (`/`, `@`) is typed, filter
fuzzily as the person types, and draw the matched letters with `.matched(..)`. Say so when
nothing matches (`.empty("No matching command")`) rather than hiding the list mid-word.

## Emoji in messages

Type emoji as shortcodes, as in Slack and GitHub: `:thi` opens a list of matching emoji over
the composer, and accepting one puts 🤔 where `:thi` was. `atelier::emoji` does everything but
the editing:

```rust
let query = emoji::shortcode_at(&text, caret); // the `:thin` before the caret, if any
let matches = query.as_ref().map(|q| emoji::search(&q.query, 8)).unwrap_or_default();
Composer::new("composer").input(input).when(!matches.is_empty(), |composer| {
    composer.completions(
        emoji::completions("emoji", &matches)
            .selected(Some(self.emoji))
            .on_select(cx.listener(|this, index, window, cx| this.accept_emoji(*index, window, cx))),
    )
})
// accepting: let (text, caret) = query.accept(&text, matches[index].emoji);
```

The keys are those of any completion list. A shortcode needs two letters after the colon and
does not open after a Latin letter or digit, so `10:30` and `https://` stay quiet, while
`いいね:+1` opens one. When the person types a closing colon, or before sending, run
`emoji::replace_shortcodes` so a shortcode finished by hand becomes its emoji too.

Emoji draw in colour from the platform's emoji font, which `ui_font` lists. On Linux, gpui 0.2
picks fallback fonts through cosmic-text, which tries DejaVu Sans, FreeFont and Noto Sans
Symbols before Noto Color Emoji: emoji those fonts also cover (many smileys, ❤️, ✅, ⚡) draw in
one colour there. Requesting Noto Color Emoji by name does not help: gpui drops a family with
no letter `m` from its font database. `emoji::color_font_available(cx)` says whether Noto
Color Emoji is installed at all.

## Code

- `CodeBlock::new(id, code).title("cargo test").copyable().line_numbers(1)` for command output
  and excerpts.
- `DiffBlock::new(path).lines([DiffLine::Hunk(..), DiffLine::Removed(n, ..), DiffLine::Added(n,
  ..), DiffLine::Context(n, ..)])` for a file change; the header counts additions and removals.

## In the canvas

Draw AI-authored objects with the object's own colour plus a dashed `colors.agent` border and a
sparkle in their header, and offer Keep / Undo next to them (see `examples/showcase.rs`, the
"Assistant suggestions" strip and the dashed clips).

## Short text the agent wrote

A name, a title or a one-line description the agent wrote — a cluster named by "Name with
AI", a take's title — shows that it is the agent's wherever it appears, in lists and trees as
well as where it was made: `AgentLabel::new(name)`, the text in its normal colour followed by a
small sparkle in `colors.agent`. Give it `.tooltip(id, "Named by AI — rename to keep your
own")`. The mark lasts until the person edits the text; then it is theirs and drawn as a plain
`Label`. Keep the original next to the record, so Undo can bring it back. Do not tint the text
itself or wash its row in `agent_wash`: in a list, only the mark differs. A `ListItem` whose
description the agent wrote takes `.description_agent(true)`, which ends the description in the
same mark.

## Embedded CLI terminals and external agent handoff

A creator tool may embed an interactive coding-agent CLI directly in its side panel (running a
PTY emulator such as `alacritty_terminal` + `portable-pty`) or hand the live project off to an
external desktop/CLI agent bridged over MCP:

- Wrap the embedded viewport in `atelier::terminal::TerminalFrame` with a single compact
  toolbar row (CLI picker, effort picker, new session, pop-out using `IconName::ExternalLink`)
  that stays within a narrow panel width without wrapping controls off-screen. With the
  `terminal` feature enabled, pass `atelier::terminal::TerminalView` backed by `PtySession`
  directly as the frame's child — it syncs `theme.colors.terminal` and `theme.typography.mono`
  live, handles Japanese/CJK IME, paints Unicode Block Elements geometrically, and pastes
  dropped desktop file paths.
- Read `theme.colors.terminal` (`TerminalColors`) for viewport background, foreground, cursor,
  selection and the 16 ANSI palette slots — never hard-code terminal RGB values. Paint Unicode
  Block Elements (`U+2580..=U+259F`) geometrically with `atelier::terminal::block_element_rects`
  and `cell_edge` so TUI box borders and bars stay crisp.
- While an external agent is connected over a live MCP bridge, show a `LiveIndicator` in the
  `StatusBar` (idle `StatusDot` with client name/count; active `Spinner` while a tool runs;
  hidden when disconnected).
- Surface caveats on AI-generated candidate cards with `agent::RunReport` (substitutions, unmet
  requests, retried tool failures) and time/token breakdowns with `agent::RunCost::breakdown`.
