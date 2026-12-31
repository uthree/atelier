//! Interactive showcase of the Atelier design language on Rune.
//!
//! Run interactively:
//! `cargo run -p atelier-rune --example showcase`
//!
//! Render headlessly to PNG:
//! `cargo run -p atelier-rune --example showcase -- --snap out.png --settle --size 1200x760 --scale 2`
//! `cargo run -p atelier-rune --example showcase -- --snap light.png --scene glass-light --settle --size 1200x760 --scale 2`
//! `cargo run -p atelier-rune --example showcase -- --snap studio.png --scene studio-dark --settle --size 1200x760 --scale 2`
//! `cargo run -p atelier-rune --example showcase -- --snap mono.png --scene mono-light --settle --size 1200x760 --scale 2`
//! `cargo run -p atelier-rune --example showcase -- --snap android.png --scene android-glass-dark --settle --size 390x844 --scale 2`

#![forbid(unsafe_code)]

use atelier_rune::prelude::*;
use rune::{AppSpec, Cx, El, TextStyle, col, row, text};
use rune_kit::{Checkbox, SegmentedControl, Slider, Switch};

struct State {
    direction: Direction,
    appearance: Appearance,
    touch: bool,
    playing: bool,
    recording: bool,
    looping: bool,
    auto_quantize: bool,
    snap_grid: bool,
    selected_track: usize,
    rating: u8,
    drive: f32,
    cutoff: f32,
    pan: f32,
    mix: f32,
    picked_choice: Option<usize>,
    show_banner: bool,
    tab: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            direction: Direction::Glass,
            appearance: Appearance::Dark,
            touch: false,
            playing: true,
            recording: false,
            looping: true,
            auto_quantize: true,
            snap_grid: true,
            selected_track: 0,
            rating: 4,
            drive: 0.72,
            cutoff: 0.58,
            pan: 0.5,
            mix: 0.42,
            picked_choice: Some(0),
            show_banner: true,
            tab: 0,
        }
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = if s.touch {
        touch_kit(s.direction, s.appearance)
    } else {
        kit(s.direction, s.appearance)
    };
    let at = atelier(&k);

    if s.touch {
        return mobile_view(s, &k, cx);
    }

    let dir_idx = match s.direction {
        Direction::Studio => 0,
        Direction::Glass => 1,
        Direction::Mono => 2,
    };

    let title_bar = TitleBar::new()
        .title("Auris Studio — Atelier for Rune")
        .leading(
            row()
                .center_y()
                .gap(at.spacing.xs)
                .child(
                    Avatar::initials("Au")
                        .tone(Tone::Accent)
                        .size(22.0)
                        .build(&k),
                )
                .child(
                    Badge::new("Rune")
                        .tone(Tone::Agent)
                        .icon(IconName::Sparkles)
                        .build(&k),
                ),
        )
        .trailing(
            SegmentedControl::new(&["Studio", "Glass", "Mono"], Some(dir_idx))
                .on_pick(|s: &mut State, idx, _| {
                    s.direction = match idx {
                        0 => Direction::Studio,
                        1 => Direction::Glass,
                        _ => Direction::Mono,
                    };
                })
                .build(&k),
        )
        .trailing(
            Button::new(if s.appearance.is_dark() {
                "Dark"
            } else {
                "Light"
            })
            .size(ControlSize::Small)
            .on_press(|s: &mut State| {
                s.appearance = if s.appearance.is_dark() {
                    Appearance::Light
                } else {
                    Appearance::Dark
                };
            })
            .build(&k),
        )
        .trailing(LiveIndicator::new("REC").active(s.recording).build(&k))
        .build(&k);

    let toolbar = Toolbar::new()
        .child(
            ReadoutStrip::new()
                .cell(Readout::new("BPM", "124.0"))
                .cell(Readout::new("BAR", "004.2.1"))
                .cell(Readout::new("KEY", "C min"))
                .build(&k),
        )
        .child(
            row()
                .center_y()
                .gap(at.spacing.xs)
                .child(
                    Button::icon_only(IconName::SkipBack)
                        .tooltip("Rewind")
                        .build(&k),
                )
                .child(
                    Button::icon_only(if s.playing {
                        IconName::Pause
                    } else {
                        IconName::Play
                    })
                    .selected(s.playing)
                    .tooltip("Play / Pause")
                    .on_press(|s: &mut State| s.playing = !s.playing)
                    .build(&k),
                )
                .child(
                    Button::icon_only(IconName::Record)
                        .variant(if s.recording {
                            ButtonVariant::Danger
                        } else {
                            ButtonVariant::Ghost
                        })
                        .tooltip("Record")
                        .on_press(|s: &mut State| s.recording = !s.recording)
                        .build(&k),
                )
                .child(
                    Button::icon_only(IconName::Loop)
                        .selected(s.looping)
                        .tooltip("Cycle")
                        .on_press(|s: &mut State| s.looping = !s.looping)
                        .build(&k),
                ),
        )
        .trailing(
            ModeChip::new("48 kHz")
                .tone(Tone::Accent)
                .icon(IconName::Waveform)
                .build(&k),
        )
        .trailing(
            SegmentedControl::new(&["Arrange", "Mixer", "Synth"], Some(s.tab))
                .on_pick(|s: &mut State, idx, _| s.tab = idx)
                .build(&k),
        )
        .build(&k);

    let tracks = [
        ("Lead Synth", "Ch 1 · Saw Pad", IconName::Waveform),
        ("Sub Bass", "Ch 2 · Mono 808", IconName::Music),
        ("Drum Bus", "Ch 3 · Acoustic Kit", IconName::Sliders),
        ("Vocal Chop", "Ch 4 · Aux Send", IconName::Mic),
    ];
    let mut sidebar = Sidebar::new(210.0).child(
        SectionHeader::new("Tracks")
            .trailing(Badge::new("4").build(&k))
            .build(&k),
    );
    for (idx, (name, sub, ic)) in tracks.iter().enumerate() {
        sidebar = sidebar.child(
            ListItem::new(*name)
                .subtitle(*sub)
                .icon(*ic)
                .selected(s.selected_track == idx)
                .on_press(move |s: &mut State| s.selected_track = idx)
                .build(&k),
        );
    }
    sidebar = sidebar
        .child(Divider::horizontal().build(&k))
        .child(SectionHeader::new("Directions").build(&k))
        .child(
            OptionCard::new("Glass")
                .description("Translucent chrome & capsule controls")
                .selected(s.direction == Direction::Glass)
                .on_press(|s: &mut State| s.direction = Direction::Glass)
                .build(&k),
        )
        .child(
            OptionCard::new("Studio")
                .description("Opaque neutral with raised bezels")
                .selected(s.direction == Direction::Studio)
                .on_press(|s: &mut State| s.direction = Direction::Studio)
                .build(&k),
        )
        .child(
            OptionCard::new("Mono")
                .description("High-contrast monochrome hairlines")
                .selected(s.direction == Direction::Mono)
                .on_press(|s: &mut State| s.direction = Direction::Mono)
                .build(&k),
        );

    let mut main_col = col().w_full().padding(at.spacing.lg).gap(at.spacing.md);

    if s.show_banner {
        main_col = main_col.child(
            Banner::new("Atelier for Rune shares one token source with gpui and web, including Android touch mode.")
                .tone(Tone::Agent)
                .on_dismiss(|s: &mut State| s.show_banner = false)
                .build(&k),
        );
    }

    main_col = main_col
        .child(
            Card::new()
                .title("Core Controls")
                .subtitle("Atelier buttons alongside themed rune-kit controls")
                .child(
                    row()
                        .flex_wrap()
                        .gap(at.spacing.sm)
                        .child(
                            Button::new("Render Mix")
                                .primary()
                                .icon(IconName::Play)
                                .build(&k),
                        )
                        .child(Button::new("Secondary").build(&k))
                        .child(Button::new("Ghost").ghost().build(&k))
                        .child(
                            Button::new("Delete")
                                .danger()
                                .icon(IconName::Trash)
                                .build(&k),
                        )
                        .child(
                            Button::new("Ask Agent")
                                .agent()
                                .icon(IconName::Sparkles)
                                .build(&k),
                        )
                        .child(Button::new("Latched").selected(true).build(&k))
                        .child(Button::new("Disabled").disabled(true).build(&k)),
                )
                .child(Divider::horizontal().build(&k))
                .child(
                    row()
                        .center_y()
                        .flex_wrap()
                        .gap(at.spacing.lg)
                        .child(
                            Switch::new(s.auto_quantize)
                                .label("Auto Quantize")
                                .on_toggle(|s: &mut State| s.auto_quantize = !s.auto_quantize)
                                .build(&k),
                        )
                        .child(
                            Checkbox::new(s.snap_grid)
                                .label("Snap to Grid")
                                .on_toggle(|s: &mut State| s.snap_grid = !s.snap_grid)
                                .build(&k),
                        )
                        .child(
                            Slider::new("mix-slider", s.mix)
                                .label("Mix")
                                .on_change(|s: &mut State, v, _| s.mix = v)
                                .build(&k),
                        )
                        .child(
                            Rating::new(s.rating)
                                .on_change(|s: &mut State, r, _| s.rating = r)
                                .build(&k),
                        ),
                )
                .build(&k),
        )
        .child(
            Card::new()
                .title("Creator Surface")
                .subtitle("Knobs, dB meters, and tabular readouts")
                .child(
                    row()
                        .center_y()
                        .gap(at.spacing.xl)
                        .child(
                            row()
                                .gap(at.spacing.lg)
                                .child(
                                    Knob::new(s.drive)
                                        .label("Drive")
                                        .readout(format!("{} %", (s.drive * 100.0).round() as i32))
                                        .build(&k),
                                )
                                .child(
                                    Knob::new(s.cutoff)
                                        .label("Cutoff")
                                        .readout("2.4 kHz")
                                        .build(&k),
                                )
                                .child(
                                    Knob::new(s.pan)
                                        .bipolar()
                                        .label("Pan")
                                        .readout("C")
                                        .build(&k),
                                )
                                .child(
                                    Knob::new(s.mix)
                                        .label("Mix")
                                        .readout(format!("{} %", (s.mix * 100.0).round() as i32))
                                        .build(&k),
                                ),
                        )
                        .child(
                            row()
                                .gap(at.spacing.xs)
                                .child(
                                    LevelMeter::new(meter_position(-10.0))
                                        .peak(meter_position(-5.0))
                                        .dimensions(10.0, 82.0)
                                        .build(&k),
                                )
                                .child(
                                    LevelMeter::new(meter_position(-6.0))
                                        .peak(meter_position(-2.0))
                                        .dimensions(10.0, 82.0)
                                        .build(&k),
                                ),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .gap(at.spacing.sm)
                                .child(
                                    row()
                                        .gap(at.spacing.lg)
                                        .child(
                                            Stat::new("Loudness", "-14.2")
                                                .unit("LUFS")
                                                .tone(Tone::Success)
                                                .build(&k),
                                        )
                                        .child(Stat::new("DSP Load", "18").unit("%").build(&k))
                                        .child(Stat::new("Latency", "4.6").unit("ms").build(&k)),
                                )
                                .child(
                                    LevelMeter::new(meter_position(-12.0))
                                        .peak(meter_position(-4.0))
                                        .horizontal()
                                        .dimensions(8.0, 220.0)
                                        .build(&k),
                                ),
                        ),
                )
                .build(&k),
        );

    let agent_panel = Sidebar::new(310.0)
        .edge(SidebarEdge::Trailing)
        .child(
            SectionHeader::new("Agent")
                .trailing(Badge::new("Claude").tone(Tone::Agent).build(&k))
                .build(&k),
        )
        .child(
            AgentActivity::new(AgentPhase::Tool)
                .detail("Analyzing stereo bus")
                .tokens("1.2k tok")
                .elapsed("2.4s")
                .build(&k),
        )
        .child(
            UserMessage::new("Tighten the low end on Lead Synth and leave headroom for the vocal.")
                .attachment(
                    ContextChip::new("Lead Synth.auris")
                        .icon(IconName::Waveform)
                        .build(&k),
                )
                .build(&k),
        )
        .child(
            AssistantMessage::new("I rolled off below 110 Hz with a 12 dB/oct high-pass and notched 2.8 kHz by -2.5 dB.")
                .provider(ProviderLogo::Anthropic)
                .sender("Auris Agent")
                .build(&k),
        )
        .child(
            PlanView::new("Mix Pass")
                .step("Inspect frequency balance", StepState::Done)
                .step("Apply high-pass at 110 Hz", StepState::Running)
                .step("Verify -14 LUFS target", StepState::Pending)
                .build(&k),
        )
        .child(
            ChoiceCard::new("Apply vocal pocket EQ?", ["Apply to Lead Synth", "Preview only"])
                .picked(s.picked_choice)
                .on_choose(|s: &mut State, idx, _| s.picked_choice = Some(idx))
                .build(&k),
        )
        .child(
            Composer::new(
                text("Ask Auris Agent to adjust tracks, mix, or generate patterns…")
                    .wrap()
                    .font(TextStyle::new(at.typography.size_sm, 400.0))
                    .color(at.text_faint),
            )
            .attachment(ContextChip::new("Ch 1 · Lead").icon(IconName::Sliders).build(&k))
            .leading_action(
                Button::icon_only(IconName::Paperclip)
                    .size(ControlSize::Small)
                    .tooltip("Attach context")
                    .build(&k),
            )
            .trailing_action(
                Button::new("Send")
                    .primary()
                    .size(ControlSize::Small)
                    .icon(IconName::ArrowUp)
                    .build(&k),
            )
            .build(&k),
        )
        .build(&k);

    let status_bar = StatusBar::new()
        .leading(
            row()
                .center_y()
                .gap(at.spacing.xs)
                .child(StatusDot::new(Tone::Success).build(&k))
                .child(
                    text("Engine Ready · 48 kHz / 256 samples")
                        .font(TextStyle::new(at.typography.size_xs, 400.0))
                        .color(at.text_muted),
                ),
        )
        .trailing(Kbd::new("Ctrl+K").build(&k))
        .trailing(
            text(at.name())
                .font(TextStyle::new(
                    at.typography.size_xs,
                    at.typography.label_weight,
                ))
                .color(at.text_muted),
        )
        .build(&k);

    WindowFrame::new(main_col)
        .title_bar(title_bar)
        .toolbar(toolbar)
        .sidebar(sidebar.build(&k))
        .inspector(agent_panel)
        .status_bar(status_bar)
        .safe_area(cx.safe_area())
        .build(&k)
}

fn mobile_view(s: &State, k: &Kit, cx: &mut Cx<State>) -> El {
    let at = atelier(k);
    let title_bar = TitleBar::new()
        .title("Auris Studio")
        .leading(
            Avatar::initials("Au")
                .tone(Tone::Accent)
                .size(26.0)
                .build(k),
        )
        .trailing(LiveIndicator::new("LIVE").active(true).build(k))
        .build(k);

    let body = col()
        .w_full()
        .padding(at.spacing.md)
        .gap(at.spacing.md)
        .child(
            ReadoutStrip::new()
                .cell(Readout::new("BPM", "124.0"))
                .cell(Readout::new("BAR", "004.2.1"))
                .cell(Readout::new("LUFS", "-14.2"))
                .build(k),
        )
        .child(
            row()
                .w_full()
                .gap(at.spacing.sm)
                .child(
                    Button::new("Play")
                        .primary()
                        .icon(IconName::Play)
                        .build(k)
                        .grow(1.0),
                )
                .child(
                    Button::new("Agent")
                        .agent()
                        .icon(IconName::Sparkles)
                        .build(k)
                        .grow(1.0),
                ),
        )
        .child(
            Card::new()
                .title("Synth Macros")
                .child(
                    row()
                        .justify_between()
                        .w_full()
                        .child(Knob::new(s.drive).label("Drive").readout("72 %").build(k))
                        .child(Knob::new(s.cutoff).label("Cutoff").readout("2.4k").build(k))
                        .child(
                            Knob::new(s.pan)
                                .bipolar()
                                .label("Pan")
                                .readout("C")
                                .build(k),
                        )
                        .child(Knob::new(s.mix).label("Mix").readout("42 %").build(k)),
                )
                .child(
                    LevelMeter::new(meter_position(-9.0))
                        .peak(meter_position(-3.0))
                        .horizontal()
                        .dimensions(10.0, 310.0)
                        .build(k),
                )
                .build(k),
        )
        .child(
            Card::new()
                .title("Tracks")
                .child(
                    ListItem::new("Lead Synth")
                        .subtitle("Ch 1 · Saw Pad")
                        .icon(IconName::Waveform)
                        .selected(true)
                        .build(k),
                )
                .child(
                    ListItem::new("Drum Bus")
                        .subtitle("Ch 3 · Acoustic Kit")
                        .icon(IconName::Sliders)
                        .build(k),
                )
                .build(k),
        )
        .child(
            AssistantMessage::new(
                "Ready for Android touch control. All hit targets are 44 pt or taller.",
            )
            .provider(ProviderLogo::Anthropic)
            .sender("Auris Agent")
            .build(k),
        );

    let safe = cx.safe_area();
    let insets = if safe == [0.0; 4] {
        [36.0, 0.0, 24.0, 0.0]
    } else {
        safe
    };

    WindowFrame::new(body)
        .title_bar(title_bar)
        .safe_area(insets)
        .build(k)
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("glass-dark", |s| {
                s.direction = Direction::Glass;
                s.appearance = Appearance::Dark;
                s.touch = false;
            }),
            ("glass-light", |s| {
                s.direction = Direction::Glass;
                s.appearance = Appearance::Light;
                s.touch = false;
            }),
            ("studio-dark", |s| {
                s.direction = Direction::Studio;
                s.appearance = Appearance::Dark;
                s.touch = false;
            }),
            ("mono-light", |s| {
                s.direction = Direction::Mono;
                s.appearance = Appearance::Light;
                s.touch = false;
            }),
            ("android-glass-dark", |s| {
                s.direction = Direction::Glass;
                s.appearance = Appearance::Dark;
                s.touch = true;
            }),
        ],
        ..AppSpec::new("Atelier for Rune", (1200.0, 760.0), State::default, view)
    });
}
