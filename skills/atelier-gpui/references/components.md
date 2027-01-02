# Components

Which of these a concept gets (a switch or a checkbox, segments or a menu, a slider or a
knob) is decided in [choosing.md](choosing.md); this page is how to use each one.

All are builders implementing `RenderOnce`; pass them to `.child(...)`. Interactive ones take an
id and optional `on_click` / `on_select` / `on_toggle` callbacks; they draw a value but do not
own it — the view keeps the state and calls `cx.notify()`. With `cx.listener` a select handler
receives `&usize`.

Assets: start the app with `gpui_platform::application().with_assets(atelier::Assets::default())`, or
`Assets::with_fallback(your_source)` to serve your own files too. Icons are `IconName::*`
drawn with `Icon::new(name).size(px).color(c)`.

**Your own icons.** Every icon argument (`Button::icon`, `ListItem::icon`, `OptionCard::new`,
`EmptyState::new`, `ContextChip::new`, `Segment::icon`, `MenuItem::icon`, …) takes
`impl Into<IconSource>`: an `IconName`, `IconSource::svg("icons/app-punch.svg")` for an app's own
single-colour glyph (drawn as a mask in the given colour, so draw it on the set's 24×24 grid
with a 2px stroke), or `IconSource::image("logos/provider.png")` for a full-colour logo. Serve
the files through `Assets::with_fallback`. Check `IconName::ALL` before drawing one: the set
includes `Undo`/`Redo`, `Bolt` (fast mode), `Keyboard`, `Volume`/`VolumeOff`, `Knob`,
`Headphones`.

## Keyboard

Every component that takes a click is a tab stop: Tab and Shift-Tab move through them in the
order they are drawn, Enter and Space press the focused one (its `on_click`, `on_select` or
`on_toggle` runs), and `.disabled(true)` takes it out of the order. A row or chip without a
handler is not a stop. Nothing to wire up beyond:

- `atelier::init` binds Tab and Shift-Tab (`FocusNext`, `FocusPrevious`). Every tab stop
  carries the key context `AtelierControl` (`atelier::CONTROL_CONTEXT`). Bind every single-key
  shortcut with `Some("!AtelierControl")`: a binding that matches Enter or Space first takes the
  press, and the focused control is not pressed. Tracks (the `AudioPlayer` scrubber and volume) add `AtelierTrack`, where the
  arrows, Home and End step them (`StepBackward`, `StepForward`, `StepToStart`, `StepToEnd`)
  ahead of the application's own arrow bindings. A focusable element of your own placed
  inside an Atelier control gives itself a key context, so the keys stay its own. Arrow keys show the focus ring only while a control holds focus.
- `WindowFrame` handles them and holds the window's root focus, so Tab works from the moment
  the window opens. A window whose root is your own element wraps it in
  `atelier::tab_navigation(root)`, puts the focus `handle` on an empty child
  (`div().absolute().size_0().track_focus(&handle)`) and focuses it once. Never `track_focus`
  the root itself: an element that tracks focus marks every press inside it handled, and the
  platform then starts no window move from the title bar.
- The focus outline (2px of `colors.focus_ring`, a pixel outside the control's corner) shows
  only after the keyboard has moved focus, never after a click (`focus_visible(cx)`). Do not
  draw your own; a custom control built from a `div` takes `.tab_index(0)` and follows the same
  rule.
- Every component given an id uses it as its `debug_selector`, so a test finds it with
  `VisualTestContext::debug_bounds("export")` (enable gpui's `test-support` in the test build).
  Do not wrap components in `div().debug_selector(..)`. `tests/keyboard.rs` shows how to drive
  Tab, Enter and Space in a test (gpui presses a control on the key's release, and only after it
  saw the press, so simulate the key down and then the `KeyUpEvent`). `ReadoutStrip`, which is no control, takes `.id(..)` for the same reason.
- A component keeps its own focus handle. When the application must move focus to it, hand it
  one: `Button::track_focus(&handle)` (and `EffortButton::track_focus`), then
  `window.focus(&handle, cx)`, for example to give focus back to the button that opened a popover
  once Escape closes it. The handle becomes a tab stop and keeps its tab index.

## Text

`Label::new(text)` with `.size(TextSize::XSmall|Small|Medium|Large|XLarge|Display)`,
`.color(TextColor::Default|Muted|Faint|Accent|Agent|Success|Warning|Danger|Disabled|Custom)`,
`.weight(..)`, `.heading_weight()`, `.mono()`, `.truncate()`.
`Label::heading(t)` for section titles, `Label::caption(t)` for small region labels (one step under body
text, muted, in sentence case as written; never capitals with wide tracking).

`SelectableText::new(id, text)` for read-only text the person may want to copy: a message, an
attached file (`.mono()`), a log, error details. Drag, Shift-click, double-click (word) and
triple-click (line) select; ⌘C/Ctrl+C copies the exact characters — line breaks, indentation,
`<`, `**` — and ⌘A/Ctrl+A selects all (key context `AtelierSelectableText`). It is no tab
stop, and its selection shows in `colors.selection` while it holds focus. Takes `.size(..)`,
`.color(..)`. Each needs its own id.

`SelectionScope::new(id)` makes many of them one selection: a drag that starts in one runs on
through the others in reading order, as in a browser, and ⌘A selects the whole scope. Wrap
anything whose text belongs together — a transcript, the lines of a log, a list of results —
and give it `.scroll(&handle)` when it sits in a scrolled area, so a drag held past the edge
scrolls on. A copy joins the pieces with each one's `.separator(..)`: a blank line by default
(`BLOCK_SEPARATOR`), `LINE_SEPARATOR` for the next line of code or a log, `"\t"` between
cells. A scope inside another is part of the outer one, so `Markdown`, `CodeBlock` and
`DiffBlock` join a conversation's selection; `ChatView` is one scope already. The scope is
laid out as a plain `div` and styled like one.

`LogView::new(id).lines(..)` shows an application's own log: `LogLine::new(key, message)`
with `.time(..)`, `.level(LogLevel::Warn)` and `.source(..)`, one record to a line in the
monospaced face, warnings and errors coloured. Key each line by its record (a sequence number),
not its row. It is one `SelectionScope` and copies as a terminal would,
`12s WARN app::audio: message`, with a cut source in full.

## Buttons

`CopyButton::new(id, text)` copies `text` and answers: a check and "Copied" for a moment
(both words come from `Strings`; `.copied_label(..)` and `.tooltip(..)` override them).
Icon-only by default with the tooltip "Copy"; with
`.label("Copy title")` the label turns into "Copied" and moves to the tooltip meanwhile. Use it
for every copy action.

```rust
Button::new("export", "Export…").primary()
Button::new("bounce", "Bounce in place")                 // Secondary
Button::new("dup", "Duplicate").ghost().icon(IconName::Copy)
Button::new("ask", "Ask assistant").variant(ButtonVariant::Agent).icon(IconName::Sparkles)
Button::new("del", "Delete track").variant(ButtonVariant::Danger)
Button::new("grid", "Grid: 1/16").icon_after(IconName::ChevronDown).size(ControlSize::Small)
Button::icon_only("settings", IconName::Settings).tooltip("Project settings…").shortcut_for(&OpenSettings)
Button::new(("solo", i), "S").size(ControlSize::Small).selected(solo).tint(colors.warning)
```

A command with a key names it in its tooltip: `.shortcut_for(&Action)` looks the binding up in
the keymap each time the tooltip opens (so a rebound key shows as rebound), `.shortcut("⌘R")`
takes it already written (empty shows none). A labelled button with a shortcut and no tooltip
shows its label there. `binding_label(&KeyBinding)` writes a binding for the platform.

Also `.disabled(bool)`, `.full_width()`, `.on_click(|event, window, cx| ...)`, and
`.radius(px)` for a button sitting in a surface's corner, which must follow that corner:
`Theme::concentric(surface_radius, inset)`, as the composer's Send does.

## Controls

Every control below works as it is dropped in: the user can click, drag, Tab to and step it,
and it moves. Wire it one of two ways:

- **Store the value** — pass the value you keep and a handler that stores the new one. The
  control then shows only what you pass, so you can clamp, undo or ignore a change:

  ```rust
  Knob::new(self.drive)
      .id("drive")
      .label("Drive")
      .readout_with(|v| format!("{:.0} %", v * 100.).into())
      .on_change(cx.listener(|this, v: &f32, _, cx| {
          this.drive = *v;
          cx.notify();
      }))
  ```

- **Leave it to the control** — give it no handler and it keeps the value it is moved to,
  starting from the one you built it with, and takes yours again whenever you pass a different
  one. For mock-ups, demos and settings nothing reads yet: `Knob::new(0.7).id("tension")`.

Either way the id must stay the same between frames (use a tuple such as `("pan", track)` for
one per row).

- `Switch::new(id, on).label("Snap to grid")` — a setting that applies immediately.
- `Checkbox::new(id, checked).label("Count-in")` — an independent choice. Both take
  `.disabled(bool)` and `.on_change(cx.listener(|this, on: &bool, _, cx| ..))`, which hands
  over the new value so nothing has to invert it (`on_click` still exists).
- `SegmentedControl::new(id, [Segment::label("Light"), Segment::icon(IconName::Play)], selected)`
  `.size(ControlSize::Small).on_select(cx.listener(|this, index: &usize, window, cx| ...))`.
- `Tabs::new(id, ["Score", "Piano roll"], selected).on_select(...)` — views of one object.
- `Slider::new(v).id(id).label("Volume").readout_with(fmt)`, `.bipolar()` for pan. A click or
  drag along the track sets it; once Tab reaches it the arrow keys step it by `.step(..)`
  (0.01), Home and End go to the ends, and a double click returns it to `.default_value(..)`
  (the centre when bipolar). `.on_change(|v: &f32, ..|)` hears it; `.disabled(true)` freezes
  it. Without `.id(..)` it only shows its value.
- `Knob::new(v).id(id).label("Drive").readout_with(fmt)`, `.bipolar()`, `.color(track_colour)`,
  `.diameter(px)`. A drag up or to the right turns it up (200 px for the whole range); the keys,
  the double click, `.step`, `.default_value`, `.on_change` and `.disabled` are the slider's.
  `.readout("80 %")` is a fixed string; prefer `.readout_with` so the readout follows the value.
- `AudioPlayer` without `on_play`/`on_seek`/`on_volume`/`on_mute` keeps its own state too, so a
  mock-up's player plays, seeks and mutes; give it the handlers once real playback drives it.
- `TextInput` — the editing itself: caret, selection (drag, Shift, double- and triple-click),
  the platform's input method (Japanese and other compositions), clipboard and undo. It draws
  only the text; put it in a `TextField`. Return emits `TextInputEvent::Submit` and bubbles
  `SubmitText`, Escape `Cancel`/`CancelText`; `.multiline()` wraps, grows a row per line from
  `.min_lines(n)` to `.max_lines(n)` and then scrolls inside itself, following the caret, and
  Shift-Return breaks the line. It is a tab stop (`.tab_index(..)`). While it holds focus
  Atelier takes Space, Backspace, the arrows, Return, Escape and ⌘/Ctrl A C X V Z before any
  binding; scope a single-letter shortcut away with `Some("!AtelierTextInput")`. With a
  `Completions` list open, call `set_completing(true, cx)`: Up/Down then emit
  `PreviousCompletion`/`NextCompletion`, Tab `AcceptCompletion` and Escape `DismissCompletions`
  (never moving the caret or focus); write the choice with `replace_range(range, text, cx)` and
  select part of the text with `select_range(range, cx)`.

  ```rust
  let name = cx.new(|cx| TextInput::new(cx).with_text("Untitled", cx));
  TextField::new()
      .placeholder("Name")
      .empty(name.read(cx).is_empty())
      .focused(name.read(cx).is_focused(window))
      .child(name.clone())
  ```
- `InlineEdit::new(id, &input, label_bounds)` — rename where the name is shown: a field over the
  label (at least 150 px, at most 420 px wide), focused with everything selected. Return commits,
  Escape closes, a press elsewhere commits unless the text is unchanged or emptied
  (`.allow_empty()` to commit an empty one); `.original(..)`, `.on_commit(..)`, `.on_close(..)`,
  `.error(..)` keeps it open with a reason; `.hint(..)` and `.below(completions)` sit under it in
  one panel with the error. Focus goes back where it was when it closes. For a
  label laid out by flex, give it `SpotBook::spot(key)` (in a `relative()` parent) and read
  `SpotBook::get(key, window)`; `None` means the label is off screen, so open a sheet instead.
- `Table::new(id, columns, rows)` — rows of short values: an event list, markers, a parameter
  sheet. `Column::new("Bar").width(px(48.)).end().mono()`, `Column::new("Event")` (shares the
  free width, `.grow(2.)` for more). `TableRow::new(cells).mark(RowMark::Category(n)).tinted()
  .active(playing).faint(past_end).selected(..)`. `.on_select(row)` on a click or Up/Down/Home/End,
  `.on_activate(TableCell)` on a double-click or Enter; `.track_scroll(&handle)` to bring a row
  into view, `.spots(&book)` so `InlineEdit` opens over `Table::cell_key(id, cell)`. Use
  `InlineEdit::on_return` to walk down a column. Only visible rows are built.
- `TextField::new().icon(IconName::Search).placeholder("Search sounds…")` — the frame of a
  text input. Atelier draws the well, the height, the radius and the ring; the editing is a
  `TextInput` (above) or the application's own editor. `.area()` is the well for several lines.
  An editor of the application's own goes in like this:

  ```rust
  TextField::new()
      .id("project-name")                        // stateful; also the test selector
      .track_focus(&self.name_focus)             // ring while focused, by itself
      .on_mouse_down(MouseButton::Left, cx.listener(Self::place_caret))
      .key_context("TextInput")
      .placeholder("Untitled")
      .empty(self.name.is_empty())               // placeholder laid under your input
      .trailing(Button::new("browse", "Choose…").size(ControlSize::Small))
      .child(self.name_input.clone())            // your editable element
  ```

  It is an interactive element like a `div` (`on_mouse_down`, `on_key_down`, `on_action`,
  `track_focus`, `key_context`), and `.id(..)` makes it stateful (`.on_click`). `.value(..)` is
  for mock-ups; `.focused(true)` draws the ring by hand. The placeholder is laid behind the
  value and the children at the text's start, where your caret is, so it never pushes your input
  aside; keep `.empty(..)` in step with your text instead of drawing a placeholder of your own.
  The text area has no padding of its own — the field's padding is the only inset — so give your
  input no left padding and its first character lands where the placeholder starts. An input
  that must keep its own padding says so with `.input_inset(px(..))`, and the placeholder moves
  in to match.

Sliders and knobs handle their own dragging and keys; the application keeps only the value
(and its undo), through `on_change`. Do not wrap them in an element that handles the gesture.
`Slider::color(hsla)` fills one with a colour of the document's instead of the accent.

Colours the person chooses for the document (a track's, a caption's) are a `ColorSwatch` that
opens a `ColorPicker`:

```rust
ColorSwatch::new("caption-swatch", self.caption)
    .label("Chord captions")                    // the tooltip says "Chord captions · #F4F1EA"
    .selected(self.picking)
    .on_click(cx.listener(|this, _, _, cx| { this.picking = !this.picking; cx.notify(); })),
// under it, while picking:
ColorPicker::new("caption-picker", self.caption)
    .presets(presets)                          // swatches to start from
    .on_change(cx.listener(|this, color: &Hsla, _, cx| { this.caption = *color; cx.notify(); })),
```

The picker shows the colour and its code (typed, then Return; a code it cannot read says so),
and hue, saturation and brightness sliders filled with what they make. It keeps the hue while
the colour passes through grey, so do not convert the colour you store back into the picker
yourself. `atelier::{hex, parse_hex, Hsv}` are the same arithmetic, for a code in a file.

A person's opinion of one take among several is a `Rating::new(id, stars)` (`.max(5)` by
default). A press sets it at once, with nothing to confirm, even while a comment field beside it
is open; pressing the star it already ends at clears it (`rating_after_press`). The arrows step
it, Home clears it and End fills it; `.label("Rate take 2")` names it in the tooltip, and
`.disabled(true)` shows a rating that cannot change yet, before the take has been heard.

## Display

`Badge::new("Rendered").tone(Tone::Success).dot()`, `Kbd::new("⌘K")`, `Avatar::person("UT")`,
`Avatar::agent()`, `Avatar::logo(ProviderLogo::Anthropic)` (the agent as its provider's mark;
prefer it when the model is known), `Divider::horizontal()` / `Divider::vertical().full()`,
`LevelMeter::new(level).peak(p)` (`.horizontal()`, `.thickness(px)`), `StatusDot::new(color)`.
A meter of a signal in dBFS is `LevelMeter::db(db).peak_db(held)` (`LevelMeter::position(db)` for
the scale: green to −6 dB, yellow to full scale, red over it, floor −60 dB); `.clipped(latched)`
lights the clip light at the hot end until the person clicks to clear it. A meter fills the height
its parent is stretched to; no absolute pinning needed.

A mode that is on and not the default ("MIDI +1 oct", "Voice input") is a `ModeChip::new(id,
label).on_reset(..)` shown only while it is on: a badge with a close mark that turns the mode off
at a press (tooltip `Strings::turn_off`, or `.tooltip("Back to the keyboard's own octave")`).
`.tone(Tone::Warning)` for a mode that changes what is recorded. A `Badge` stays read-only.

`Stat::new("Integrated", "−14.2").unit("LUFS")` — one figure a panel reports: a faint caption
over a large mono number and its unit. `Stat::empty(caption)` (or `Stat::maybe(caption,
Option)`) shows a dash before anything is measured, never a zero. `.size(TextSize::Display)`
for the one figure a view is about, `.color(TextColor::Danger)` when it is a verdict too (say
so in words as well), `.inline()` for a title bar or status line, `.min_width(..)` so a row of
them holds still, `.end()` at the right of a row. In a transport, use `Readout` instead.

## Progress and loading

`ProgressBar::new(v)` (`.id(..)` to glide, `.tone(..)`, `.height(..)`),
`ProgressBar::indeterminate(id)`, `ProgressRing::new(v).size(..).show_value()`,
`Spinner::new(id)`, `Skeleton::new(id).w(..).h(..)`, `skeleton_paragraph(id, lines, cx)`,
`TaskProgress::new(id, title)`, `StepList::new(id).step(label, state)`. When to use which, and
how components animate: [motion.md](motion.md).

## Layout

These implement `Styled`, `ParentElement` and gpui's interactive-element traits, so chain
sizes, children and listeners. Give a container (`Sidebar`, `Toolbar`, `Card`) an `.id(..)`
first and it becomes stateful like `div().id(..)`: it can then scroll
(`Sidebar::new(Edge::Left).id("pages").overflow_y_scroll()`), track a `ScrollHandle`, take
clicks and tooltips. A sidebar whose pages can outgrow the window must scroll.

- `TitleBar::new().app_icon(..).leading(..).title(..).child(..).trailing(..)` — the window's own
  title bar, one slim row (`theme.density.title_bar`). `.app_icon(IconSource::image(..))` puts
  the app's mark (its `title-bar.png`) first at the leading edge, at the window's top left on
  Windows and Linux, `title_bar_icon_size(theme)` square; every desktop app sets it, and on
  macOS it is not drawn (the traffic lights hold the corner). It
  is not a control and drags the window like the bar. Open the window with
  `atelier::custom_frame(options, cx.theme())` so the system bar is hidden. The title is centred
  on the window and is the only text in the bar: there is no subtitle (a save state, a path or a
  count goes in the content or the `StatusBar`).
  Leading controls and children sit at the leading edge, trailing ones at the far end. Its empty
  space drags the window; children are shielded from the drag. On Windows it draws
  minimise/maximise/close and lets the OS hit-test them (snap layouts keep working); on macOS it
  leaves room for the traffic lights; on Linux it draws the three buttons too, and right-click
  opens the window menu. When one side's controls need more than half the bar the title slides
  away from them; in a narrow window it then truncates, and the leading children
  are cut off before they reach the title, so drop children you can do without below a width
  rather than relying on the cut. Use small controls (`ControlSize::Small`) in it.
  An application that hit-tests its caption natively (Windows snapping and double-click
  maximise through its own `WM_NCHITTEST`) keeps that and still uses `TitleBar` for the layout:
  `.window_controls(width, its_buttons)` puts its own minimise/maximise/close in place of the
  title bar's (the title stays centred against `width`), and `.window_drag(false)` leaves the
  drag region to it; `.drag_region(el)` lays the application's own drag element behind the whole
  bar, title included, with every control on top keeping its clicks. The title has an id and
  selector (`"atelier-title"`, or `.title_id(..)`), so a test can check it is centred. There is
  no subtitle slot on purpose: a save state goes in the `StatusBar`, a document's path in a
  breadcrumb or the content, the application's name nowhere (its mark at the top left, the
  window and the dock already say it). On Windows 11 22H2 and later under Glass, the acrylic backdrop makes DWM
  draw its own caption buttons under the window; the title bar paints its chrome opaque there so
  they never show through its own (doubled glyphs when maximised). Do not paint it yourself.
  Do not re-implement the bar's centring: the sides carry no padding, because
  a flex basis smaller than a side's padding is raised to it and the title drifts.
- `WindowFrame::new()` — the window root. Paints `theme.window_fill()`; on Linux, where the
  window draws its own decorations, it adds the resize edges, the shadow and the rounded top
  corners around the content. Elsewhere, and on an X11 desktop without a compositor (which keeps
  the system frame), it is a plain full-size `div`. It also starts keyboard navigation (above).
- `Toolbar::new()` — a toolbar row inside the window (chrome, bottom hairline).
- `Sidebar::new(Edge::Left | Edge::Right).w(px(232.))` — persistent side region.
- `workspace::DockLayout<P>`, `DockPanel`, `DockSplitter`, `DetachedWindowFrame`,
  `DockDropOverlay`, `dock_drop_target`, `DetachedWindowPolicy`, `detached_window_options` —
  three-dock workspace layout and detachable panels. Pass `layout.presentation(panel)` into
  `DockPanel::new(id, title, presentation)` (`.icon(..)`, `.bordered(false)` next to a
  `DockSplitter`, `.on_move_dock(..)`, `.on_detach(..)`, `.on_close(..)`); when docked it draws
  the standard header (`density.title_bar`) and flat square edges, and when detached it strips
  both so the body sits flush inside `DetachedWindowFrame::new(title).on_reattach(..)` with no
  double frame. Pair full-panel `TerminalFrame`s with `.flush(true)` for the same reason. Place
  the 1px-layout `DockSplitter::new(id, dock, size, available, constraints).on_resize(..)
  .on_reset(..)` beside each open dock (it draws the 1px divider hairline with an overhanging 6px
  drag target), and call `layout.close_detached(panel, policy.close_action)` when a detached
  window closes.
- `Card::new()` — grouped region, hairline, no shadow.
- `SectionHeader::new(title).description(..).action(button)`; `SectionHeader::caption(title)`.
- `ListItem::new(id, label).icon(..).icon_color(..).description(..).trailing(..)
  .selected(bool).indent(depth).disabled(bool)` — sidebar, list and tree rows with fixed
  icon/trailing lanes. The description is cut to one line; `.description_lines(2)` lets it wrap
  (use it for Japanese sidebar descriptions, which run long without spaces).
  `.description_agent(true)` marks a description the agent wrote with its sparkle, as
  `AgentLabel` does elsewhere.
- `StatusBar::new().message("保存しました").tone(Tone::Success).busy(bool).trailing(..)` — the
  thin line along a window's bottom edge (`density.status_bar`) that reports what the last
  action did. It reports, never asks; a non-neutral tone carries its mark.

## Forms and preferences

`FormField::new(label).description(..).note(..).error(..).child(control)` — one labelled
setting; the label sits above the control (`LabelPlacement::Above`, the default) or, for a
switch or checkbox, `.beside()` it with the control at the trailing edge. Above, the first
control fills the width (no `div().flex_1()` wrapper) and any after it, such as "Browse…", keep
their own width. `.note(..)` is a second, conditional line ("Clicking now creates notes on the
grid"), shown only while it applies. `FormField::unlabelled()` is for a group holding a single
setting that its `FormGroup` title already names. `FormGroup::new(title)
.description(..)` holds fields on one surface; `FormGroup::untitled()` for a single group.
A preferences window is `PreferencesWindow`, which draws that whole shape:

```rust
PreferencesWindow::new("prefs")
    .search(self.query.clone(), my_search_field)   // gpui has no text input: you bring the field
    .page(
        SettingsPage::new("Audio").icon(IconName::Mic).description("Devices and recording.")
            .group(SettingsGroup::new("Devices")
                .setting(Setting::new("Microphone").keywords(["input"]).child(mic_select))
                .setting(Setting::new("Count-in").description("One bar first.").beside().child(switch))),
    )
    .page(SettingsPage::new("Keyboard").icon(IconName::Keyboard).keywords(["shortcuts"]).child(key_list))
    .selected(self.page).on_select(cx.listener(|this, page: &usize, _, cx| { this.page = *page; cx.notify() }))
    .action(Button::new("reset", "Reset").ghost())
    .action(Button::new("save", "Save").primary())   // the last action is the primary, at the trailing end
    .status(StatusBar::new().message(..))
```

- the sidebar holds the search field, then a `ListItem` per page ("id-page-N"), then
  `.sidebar_footer(..)` (a setup or help link);
- each page is a `SectionHeader` and its `SettingsGroup`s (`FormGroup`s) in a column of at most
  `theme.density.form_width`, then anything passed with `.child(..)`, then the actions;
- `Setting` is a `FormField` that search can find: `.description`, `.note`, `.error`,
  `.keywords([..])`, `.beside()`;
- with a query, every page's matching settings show under a link to their page, with a count,
  or an `EmptyState` when nothing matches. Every word of the query must appear in a setting's
  label, description or keywords; a group's title, or a page's title or keywords, brings in all
  of it. Without `.selected(..)` the window holds the open page itself.

`KeybindingList::new(id).group(title, [KeyBinding::new("Record", ["R"]).scope(..).changed(..)
.conflict("Undo")])` lists shortcuts as chips ("id-key-ROW-SLOT"). `.recording(Some((row, slot)))`
arms one; the list takes focus, and the next key press comes to `.on_capture(|captured, ..|)`
as `Some(keystroke)` (Escape gives `None`; modifiers alone are skipped). `.on_record`,
`.on_remove` and `.on_reset` report the chip, × and reset buttons. `keystroke_label(&keystroke)`
prints a keystroke as menus do ("⌘⇧S" on macOS, "Ctrl+Shift+S" elsewhere).

Rules (also in [rules.md](rules.md)): labels above fields you type into, beside toggles. A
`Switch` applies at once and needs no Save; anything else on the page is committed together by
the page's primary (Save), which stays disabled until something changed. Describe what a
setting changes, not the control. Errors say what is wrong and how to fix it, next to the field.
- `Disclosure::new(id, label, open).on_toggle(..)`.
- `EmptyState::new(icon, title).description(..).action(button)`.


A state the person should keep in mind until it ends — a version playing in the song's place, a
missing SoundFont, a read-only document — is a `Banner` across the top of the window or panel:
`Banner::new(id, "Playing “Chorus lift” in place of the song").tone(Tone::Accent)
.icon(IconName::Headphones).action(Button::new(..,"Back to the song").size(Small))`, and
`.on_dismiss(..)` for one the person may put away. The `StatusBar` reports what just happened
and the next message replaces it; a question that must be answered first is a `Dialog`.

A `Dialog` whose answer depends on a list ("These parts will make no sound") shows it with
`.item(DialogItem::new("Strings").detail("SoundFont Strings.sf2 is missing").tone(Tone::Warning))`
or `.items(lines)`: a list that scrolls past about eight lines, so the actions stay on screen.
One that asks for a name takes `.field("Name", TextField::new()..child(input))` with
`.initial_focus(&input.focus_handle(cx))`; on a name it cannot take, keep it open and add
`.error("A version is already called “Mix 2”.")` under the field, and answer it on the input's
`TextInputEvent::Submit` as on its last action.

A group of settings where most go unused (the techniques a clip plays with, the effects on a
bus) is an `AddableGroup::new(id, "Techniques").rows(used).offers(unused).add_label("Add
technique").on_add(..).on_remove(..)`: only the rows in use show, each with a remove button, and
the Add button's menu (a `ContextMenu` below it) offers the rest. `.empty("Plays the notes as
written.")` says what nothing in use means. Removing takes the row out at once; make it undoable
rather than asking.

## Media and choices

- `AudioPlayer::new(id, position, "1:32", "2:00").peaks(peaks).playing(bool).volume(v)` — a
  preview player; with peaks the scrubber is a waveform. `.disabled(true)` while a take is made,
  `.loading(true)` (a spinner for the play button) while it loads or decodes. `.on_seek(|to: &f32, w,
  cx| ..)` makes the scrubber follow a click or a drag and, once focused, the arrows, Home and
  End — one `.seek_step(5. / seconds)` a press; `.on_volume(..)` does the same for the volume,
  and `.muted(bool).on_mute(..)` adds a mute button beside it. The player only reports what
  the person asked for; the position stays the playback clock's, so seek and redraw from it.
  The duration may change while it plays (a draft still being written).
- `PianoKeyboard::new(id, low, high)` (MIDI pitches; `::octave(id)` is C4–C5)
  `.pressed(Some(pitch)).on_press(cx.listener(|this, pitch: &u8, _, cx| ..))` — auditioning a
  sound, a scale, a chord. A key sounds on the press, a drag plays each key it reaches, and the
  keyboard is one tab stop whose arrows step a semitone and whose Enter plays the key again.
  `.disabled(true)` while nothing is selected to play; `.labels(false)` drops the C names
  (`note_name(60)` is "C4"). Keys are selectors `{id}-{pitch}`. Don't build one out of buttons.
- `ReadoutStrip::new().controls(play).controls(loop_button).readout(Readout::new(id, "TEMPO",
  "120.00").unit("BPM").on_click(..))` — the transport's display: buttons and captioned values on
  one sunken surface, hairlines between the readouts. Give a changing value `.min_width(..)` so
  the strip holds still. One strip per window, not a box per readout.
- `Follow` — a view that plays pages along with its playhead. Each frame,
  `if let Some(to) = follow.update(offset, span, at, playing) { scroll to to }` (one unit for
  all four: beats, seconds, rows). A scroll that hides the playhead lets go, a zoom does not;
  while `follow.side(offset, span, at)` is `Some(side)`, show
  `BackToPlayhead::new(id, side).on_click(..)` in the view's `relative()` container, and on its
  click scroll to `Follow::page(span, at)` and call `follow.engage()`. Don't pull the view back
  on every page turn while the person reads elsewhere.
- `OptionCard::new(id, icon, title).description(..).selected(bool)`; `.agent()` when the choice
  hands work to the agent. Use a row of them when choosing is the point of the screen. Moving
  from a card to the screen it starts uses the hand-off in [motion.md](motion.md).

## Ornament

- `MetalBackdrop::new(id)` — liquid metal (`atelier::metal`) for the background of a welcome
  screen only: pools of chrome that merge, stretch and pinch off, shaded as a real reflective
  surface (darkening at the edges, a softbox glint, a rim light, the theme's coloured fringes at
  the horizon). Fill the screen with it and put the words and actions on a `Card` above it,
  never on the metal. It answers the pointer (drops pushed aside, ripples where it crosses the
  metal) and the window (the liquid sloshes when the window is moved or resized), and its drops
  can be picked up: press on one to carry it, carried drops fuse with whatever they touch, fused
  drops shed drops now and then (often when the pointer brushes them, at once when carried too
  fast), and a double click parts them all. There is nothing to wire up, but **anything laid
  over the metal that takes clicks (the card, a bar of controls) must `.occlude()`**, or presses
  and drags on it reach the metal underneath. While its window is inactive it holds still where
  it was and flows on from there when the window comes back (the ambient scenes do the same);
  there is nothing to add for that either. `.phase(t)` draws one still frame and answers nothing. It is shaded off
  screen on its own wgpu device (one still frame on the CPU when there is no GPU) and read back at 30 frames a
  second, 60 while it answers, so keep it to the welcome screen. Do not use metal on controls or
  anywhere work happens.
- `AmbientBackdrop::new(id, Ambience::…)` — an ambient scene (`atelier::ambient`) for the same
  place, when chrome is too much: `Aurora` (curtains of light over a night sky and still water),
  `Dunes` (sheets of silk in layers), `Bloom` (clouds of colour melting together), `Caustics`
  (light through water), `Solar` (a low sun in graded light over ridges in haze), `Galaxy` (a
  spiral galaxy turning in deep space), `Jellyfish` (jellyfish drifting up through deep water),
  `Shoal` (schools of fish wheeling through sunlit shallows), `Formation` (points of light
  gathering into one turning figure after another) or `Garden` (plants that grow, bloom and fade
  over the cycle). Colours come from the theme unless a palette is set (below). The same rules as the metal: fill the
  welcome screen, put the words on a `Card`, nothing to wire up; it answers the window, and the
  pointer in every scene but `Dunes` (see `answers_pointer()`): Bloom stirs, Caustics and Solar
  are lenses, Galaxy bends light, Jellyfish and Shoal shy away, Formation's points scatter,
  Garden's plants lean away, and Aurora's brighter stars wake
  into constellations that the person can join by dragging from star to star (a click on the
  open sky sends a shooting star, a double click wipes the lines), and a click on `Shoal`
  scatters food the nearest fish break away to eat. As with the metal, **anything
  laid over it that takes clicks must `.occlude()`**. `.phase(t)` draws one still
  frame, `.period(d)` changes the cycle. Without a GPU it is a single still frame. Offer
  `Ambience::ALL` (with `label()`) if the person picks the scene.
- `.palette(BackdropPalette::…)` on either backdrop — its colours: `Theme` (default: the agent
  gradient and accent), the presets `Dusk`, `Ocean`, `Ember`, `Meadow`, `Graphite`, or
  `Custom([Hsla; 4])`, warm end first. The appearance still decides how they are laid on; the
  metal stays near-neutral chrome, with the palette in its tint and its horizon fringes. Offer
  `BackdropPalette::ALL` (with `label()`) if the person picks it.
- Both backdrops shade on the crate's own wgpu device, shared with `Plot3d`. Without a hardware
  GPU, or with `ATELIER_GPU=off`, they fall back to the CPU and show one still frame that answers
  nothing (no drops to pick up either); nothing in the API changes, so do not branch on it.

## Node graphs

`atelier::graph::NodeCanvas` is the canvas: a view you hold that keeps the nodes, wires,
selection and pan, and reports what the person did. Your model stays yours; `examples/node_editor.rs`
keeps its node kinds and parameters beside it and listens to the events.

```rust
let canvas = cx.new(|_| NodeCanvas::new("graph").port_types(["Model", "Latent", "Audio"]));
canvas.update(cx, |canvas, cx| {
    let decode = canvas.add(
        GraphNode::new("Decode audio")
            .icon(IconName::Waveform)
            .at(240., 40.)
            .input("Latent", 1)                       // index into port_types: picks colours.ports[1]
            .output("Audio", 2)
            .field(NodeField::number("Gain", "−3 dB", 0.4)),
        cx,
    );
    canvas.connect(Wire::new(sampler, 0, decode, 0), cx);   // refused unless the types match
});
cx.subscribe(&canvas, |this, _, event: &NodeCanvasEvent, cx| match event {
    NodeCanvasEvent::Connected(wire) | NodeCanvasEvent::Disconnected(wire) => this.mark_dirty(wire.to),
    NodeCanvasEvent::Removed(id) | NodeCanvasEvent::Undone(id) => this.forget(*id),
    _ => {}
}).detach();
```

Put it in a `relative` container with a size; it fills it. While a run goes, set each node's
`NodeState` (`Queued`, `Running(progress)`, `Done(Some(seconds))`, `Cached`, `Failed`) and walk
`execution_order()`; `downstream(id)` is what a change invalidates and `unconnected_inputs()` is
what stops a run. `GraphNode::body(|id, window, cx| ..)` adds a preview or player under the
fields. Edit parameters in an inspector beside the canvas and put the new row back with
`update_node`. The rules the canvas already follows:

- Each port and its wires take the colour for their data type from `colors.ports`, and the type
  is also named — on the port, in a tooltip and in a legend. Never the agent colour.
- Wires join an output to an input of the same type; while a wire is held, inputs of another
  type step back. Pulling a connected input picks its wire up again.
- A node's run state is shown with a mark or a word as well as colour (`StatusDot`, `Badge`,
  `Spinner`, `Skeleton`), and long runs use `TaskProgress`.
- A node the agent added is drawn with a dashed `colors.agent` border and a sparkle, with Keep
  and Undo on the node itself.

Notes people leave on a node (a mixer's scribble strip, "try 40 steps for the outro") are
`GraphNode::comment(text)`: each shows its first `COMMENT_LINES` (4) lines on a warning wash,
with the whole text in a tooltip. Pressing one never drags the node; it selects it and emits
`NodeCanvasEvent::CommentPressed { node, index }`. Give the canvas `.spots(&book)` and open an
`InlineEdit` over `book.get(&NodeCanvas::comment_key(node, index), window)` with a multiline
`TextInput`, then write the text back with `update_node` (`examples/node_editor.rs` does).

## Dropping files

Files dragged in from the desktop land on a `DropZone`: `DropZone::new(id).accepts(["wav",
"flac"]).on_drop(cx.listener(|this, dropped: &DroppedFiles, _, cx| ..)).children(rows)`. Its
border lights while a drag holding a file it reads is over it and stays dark otherwise, so a
folder or a PDF says beforehand that it will not be taken; `dropped.rejected` lets you say why
after. Without children it is a dashed box showing `.hint("Drop audio files to start a kit")`.
`.ring()` lays it over a whole `relative()` window or panel: put it last. A drop on a row that
replaces that row's file is a `DropZone` around the row. `sort_dropped(paths, accepts)` is the
split by extension it uses.

## Outside programs

A program the app runs or talks to (a voice engine, a coding-agent CLI, a renderer) is a
`ServiceRow` in Settings: `ServiceRow::new(id, "VOICEVOX Engine").description(..)
.state("Running", Tone::Success).version("0.21.1").child(PathField::new(id, path)
.on_choose(..).on_clear(..)).action(start).action(stop).message("Started in 2.4 s.", false)`.
`.busy(true)` turns the state dot into a spinner while it starts or checks; `.problem(title,
detail)` shows what went wrong with the program's own output in a mono box. Put rows in one card
with a `Divider` between them. `PathField` keeps the end of a long path, where the file's name
is (`path_tail`), and shows the whole path in a tooltip. `UpdateNotice::new(id, "2.4.1")
.command("npm install -g ..").on_update(..)` goes in `.trailing(..)`: a badge and an Update
button, then a spinner, then Updated or Update failed as you move its `UpdateState`.

## Version history

A document's past is a `VersionList` of `VersionRow`s: `VersionList::new(id).section("Undone
edits", undone).section("Versions", versions).empty("No versions yet.")`. Put the runs of edits
an Undo walked back from first, each `VersionRow::new(id, "3 edits: move notes")
.trailing(Button::new(..,"Restore"))`, then the versions newest first:
`VersionRow::new(id, name_or_reason).when("4 min ago").detail("Agent · 6 tracks").note(..)
.selected(..).on_select(..).changes("Changes since", lines).action(restore).action(listen)`.
The chosen row opens on its changes and actions; a "Listen" that plays the version in the
document's place is `Button::selected` while it does. Restoring is one ordinary edit that Undo
takes back, so it asks no confirmation. Say what is being heard over the list with a `Banner`
while a version plays.

## Wheel, drag and zoom

Every view reads a press, a drag and the wheel the same way, through `atelier::gestures`:
`wheel_intent(event.modifiers)` is `Zoom` under Ctrl or Alt, `Across` under Shift, and `Scroll`
otherwise; `zoom_factor(delta.y)` is one step in or out and `None` for the stationary event a
trackpad sends at the end of a gesture, so check it before zooming. `zoom_about(offset, pointer,
factor)` keeps the point under the pointer still. A press is a drag once
`past_drag_threshold(from, to)` (3 px, `DRAG_THRESHOLD`). `ZoomSlider::new(id, scale)
.range(0.5, 2.5)` sets a scale on a logarithmic track with its percentage, and `TileGrid::new(id)
.min_tile_width(px(240.)).scale(scale).tiles(..)` fits as many columns as the width takes. Give
the grid's container a Ctrl-wheel that multiplies the scale by `zoom_factor`. `NodeCanvas`
scrolls across under Shift and leaves a zooming wheel alone.

## Scrolling

A panel that scrolls shows where it is with a `Scrollbar`: give the scrolled `div` an id,
`overflow_y_scroll()` and `track_scroll(&handle)` (a `ScrollHandle` kept in the view), and put
`Scrollbar::vertical(id, &handle)` beside it in a `relative()` parent. It lays itself along the
right edge (`horizontal` along the bottom), draws nothing while everything fits, scrolls on a
drag of its thumb and pages on a press of its track. `scrollbar_thumb`, `scrollbar_dragged` and
`scrollbar_paged` are its arithmetic, for a bar drawn by hand over a canvas.

## Overlays

`Popover::new().w(..).child(MenuItem::new(id, "Duplicate").shortcut("Ctrl+D").on_click(..))`,
`menu_separator(cx)`, `MenuItem::checked/danger/disabled/icon/swatch`. Position them with gpui's
`anchored()` + `deferred()`.

A menu opened at a point — a right-click, a "+ Add" button — comes in two forms:

- **Inline (`ContextMenu`)**: `ContextMenu::new(id, event.position).title("Verse 2").item(MenuItem::new(..).on_click(..))
  .separator().heading("Playback").item(..).on_dismiss(cx.listener(|this, _: &(), _, cx| ..))`.
  Keep the point while it is open and draw it anywhere in the window. It stays inside the window
  and scrolls with a `Scrollbar` when taller, focuses its first live row, moves with
  Up/Down/Home/End, and calls `on_dismiss` on Escape, a press outside it, or after a row's
  `on_click`: stop drawing it there and put focus back on what opened it.
- **Data-driven (`MenuModel<C>` + `MenuHost<C>`)**: keep one `MenuHost<MyCommand>` on the view,
  build a plain-data `MenuModel::new(at, "Verse 2")` with `.item`, `.item_if`, `.items_if`,
  `.item_greyed_unless`, `.toggle`, `.toggle_if`, `.color` (trailing swatch), `.danger_item`,
  `.heading`, `.separator` (leading/consecutive/trailing rules are dropped automatically), and
  `.with_shortcuts(|cmd| ...)`. Open it from either a right-click (`MouseDownEvent`) or a picker
  click (`ClickEvent`) via `self.menu.open_at(event, |at| ..., window, cx)` (`MenuAt`), and draw
  `self.menu.render("app-menu", window, cx, cx.listener(|this, cmd, window, cx| ...))` near the
  root. `MenuHost` drops empty menus, flips away from viewport edges before clamping, scrolls tall
  menus under a fixed title with a `Scrollbar`, occludes clicks outside the menu, keeps keyboard
  stepping in view, and restores focus to the trigger when closed. Because `MenuModel<C>` holds no
  closures, builders and placement can be unit-tested without a window.

Tooltips: `Button::tooltip(..)`, or on any stateful div
`.tooltip(|window, cx| Tooltip::new("Text").shortcut("⌘B").build(window, cx))`.

`Completions::new(id).items([Completion::new("/model").description("Switch model").matched(hits)])
.selected(Some(i)).on_select(..)` is the suggestion list under or over a text input; focus stays
in the input, which moves `selected` with Up/Down, accepts with Tab and closes with Escape. The
list keeps the selected row in view, shows `.rows(6)` before scrolling and can say
`.empty("No match")`. In the agent's composer pass it to `Composer::completions(..)`, which
floats it above (see [agent.md](agent.md)). `Completion::glyph("🤔")` leads a row with an emoji
or symbol instead of an icon; `emoji::completions(id, &matches)` builds the `:shortcode:` list
(see "Emoji in messages" in [agent.md](agent.md)).
