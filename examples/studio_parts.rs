//! The parts taken from Auris Studio in December 2026, each live: a context menu, scrollbars,
//! version history, banners, drop targets, service rows and the rest.
//!
//! ```text
//! cargo run --example studio_parts -- [--menu] [--only <section title>] [--direction glass|studio|mono] [--appearance dark|light]
//! ```

mod common;

use std::time::Duration;

use atelier::agent::{AgentPanel, Composer, RunCost, SuggestionChip, UserMessage};
use atelier::{
    ActiveTheme, AddableGroup, Appearance, Banner, Button, ControlSize, Dialog, DialogItem,
    Direction, Divider, DropZone, DroppedFiles, IconName, Label, ListItem, MenuAction, MenuHost,
    MenuModel, ModeChip, PathField, ProviderLogo, Rating, Scrollbar, SectionHeader, ServiceRow,
    Slider, TextColor, TextField, TextInput, TextInputEvent, TextSize, TileGrid, TitleBar, Tone,
    UpdateNotice, UpdateState, VersionList, VersionRow, WheelIntent, WindowFrame, ZoomSlider,
    viz::{ChromaWheel, Spectrogram, SpectrogramHistory},
    wheel_intent, zoom_factor,
};
use common::Themed;
use gpui::{
    AnyElement, AppContext, Context, Entity, Focusable, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, Render, ScrollEvent, ScrollHandle, SharedString, Styled, Window,
    div, point, prelude::*, px,
};

/// A rising sweep over a quiet bed, for the spectrogram.
fn sweep() -> SpectrogramHistory {
    let history = SpectrogramHistory::new(96, 180);
    for frame in 0..180 {
        let peak = 8. + frame as f32 * 0.45;
        let column: Vec<f32> = (0..96)
            .map(|band| {
                let band = band as f32;
                let tone = (-((band - peak).powi(2)) / 6.).exp();
                let harmonic = 0.5 * (-((band - peak * 1.6).powi(2)) / 8.).exp();
                let bed = 0.18 * (1. - band / 96.);
                (tone + harmonic + bed).min(1.)
            })
            .collect();
        history.push_column(&column);
    }
    history
}

/// Every technique a string part can play with.
const TECHNIQUES: [&str; 5] = ["Vibrato", "Legato", "Pizzicato", "Tremolo", "Harmonics"];

#[derive(Clone, Copy)]
enum DialogShown {
    Silent,
    Name,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ClipCommand {
    Rename,
    Duplicate,
    ToggleLoop,
    ToggleMute,
    Freeze,
    Color(&'static str),
    Delete,
}

struct Parts {
    choice: (Direction, Appearance),
    /// The one section to show, when `--only` names it.
    only: Option<&'static str>,
    /// Whether the conversation in the agent panel has its first message.
    started: bool,
    /// The stars each take has.
    stars: [u8; 3],
    /// How large the track tiles are.
    tile_scale: f32,
    /// The dialog open, if one is.
    dialog: Option<DialogShown>,
    version_name: Entity<TextInput>,
    name_error: Option<SharedString>,
    named: SharedString,
    /// How far the MIDI keyboard is shifted, in octaves.
    octave: i8,
    voice_input: bool,
    /// The techniques the clip plays with.
    techniques: Vec<&'static str>,
    spectrogram: SpectrogramHistory,
    /// Data-driven right-click and picker context menu host.
    menu: MenuHost<ClipCommand>,
    /// Initial anchor requested via `--menu` for screenshots.
    initial_menu_at: Option<Point<Pixels>>,
    /// The clip's settings the menu toggles.
    looping: bool,
    muted: bool,
    clip_color: &'static str,
    /// What the menu last did, said under the clip.
    said: &'static str,
    /// The takes list that scrolls, with its bar.
    takes: ScrollHandle,
    /// The version chosen in the history, the one playing in the song's place, and the
    /// walked-back edits still on offer.
    version: Option<usize>,
    hearing: Option<usize>,
    undone: bool,
    /// The drum pads made from dropped files, and what the last drop said.
    pads: Vec<String>,
    dropped: String,
    /// The speech engine: running (and started here), the path chosen for it, and the CLI's
    /// update.
    engine_running: bool,
    engine_path: Option<&'static str>,
    update: UpdateState,
}

/// Sample versions: title, when, detail, note, changes since.
/// A version: name, when, detail, note and the changes since.
type Version = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    &'static [&'static str],
);

const VERSIONS: [Version; 4] = [
    (
        "Before the agent's request",
        "4 min ago",
        "Agent · 6 tracks, 418 notes",
        None,
        &[
            "Strings: 2 clips added in bars 17–24",
            "Drums: 36 notes moved",
        ],
    ),
    (
        "Chorus lift",
        "1 h ago",
        "You · 6 tracks, 377 notes",
        Some("the one with the key change"),
        &[
            "Bass: new clip, bars 9–16",
            "Tempo 118 → 120 BPM",
            "Vocal: lyrics in bars 9–12",
        ],
    ),
    (
        "Saved",
        "Yesterday 18:04",
        "You · 5 tracks, 290 notes",
        None,
        &["Strings: new track"],
    ),
    (
        "Opened",
        "Yesterday 17:40",
        "You · 5 tracks, 288 notes",
        None,
        &[],
    ),
];

impl Themed for Parts {
    fn choice(&mut self) -> &mut (Direction, Appearance) {
        &mut self.choice
    }
}

impl Parts {
    fn section(title: &'static str, body: impl IntoElement, cx: &App) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(cx.theme().spacing.md)
            .child(SectionHeader::new(title))
            .child(body)
            .into_any_element()
    }

    fn menu_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let clip = div()
            .id("clip")
            .w(px(220.))
            .h(px(56.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(theme.shape.radius_sm)
            .bg(theme.colors.accent.opacity(0.22))
            .border_1()
            .border_color(theme.colors.accent.opacity(0.6))
            .child(Label::new("Verse 2 · right-click").size(TextSize::Small))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    let model = this.clip_menu_model(event.position, cx);
                    this.menu.open(model, window, cx);
                    cx.stop_propagation();
                }),
            );
        let add = Button::new("add-technique", "Add a technique")
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                let model = this.clip_menu_model(event.position(), cx);
                this.menu.open(model, window, cx);
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(clip)
                    .child(add),
            )
            .child(
                Label::new(self.said)
                    .size(TextSize::Small)
                    .color(TextColor::Muted),
            )
            .into_any_element()
    }

    fn scroll_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .relative()
            .w(px(320.))
            .h(px(180.))
            .rounded(theme.shape.radius_sm)
            .border_1()
            .border_color(theme.colors.border)
            .child(
                div()
                    .id("takes")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.takes)
                    .children((1..=40).map(|take| {
                        ListItem::new(("take", take as usize), format!("Take {take}"))
                    })),
            )
            .child(Scrollbar::vertical("takes-bar", &self.takes))
            .into_any_element()
    }

    fn history_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let undone = self.undone.then(|| {
            VersionRow::new("undone-0", "3 edits: move notes").trailing(
                Button::new("undone-restore-0", "Restore")
                    .size(ControlSize::Small)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.undone = false;
                        cx.notify();
                    })),
            )
        });
        let versions = VERSIONS.iter().enumerate().map(|(index, version)| {
            let (title, when, detail, note, changes) = *version;
            let mut row = VersionRow::new(("version", index), title)
                .when(when)
                .detail(detail)
                .selected(self.version == Some(index))
                .on_select(cx.listener(move |this, _, _, cx| {
                    this.version = (this.version != Some(index)).then_some(index);
                    cx.notify();
                }))
                .action(
                    Button::new(("version-restore", index), "Restore")
                        .size(ControlSize::Small)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.version = None;
                            this.hearing = None;
                            cx.notify();
                        })),
                )
                .action(
                    Button::new(("version-listen", index), "Listen")
                        .icon(IconName::Headphones)
                        .size(ControlSize::Small)
                        .selected(self.hearing == Some(index))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.hearing = (this.hearing != Some(index)).then_some(index);
                            cx.notify();
                        })),
                );
            row = if changes.is_empty() {
                row.changes("Changes since", ["Nothing has changed since."])
            } else {
                row.changes("Changes since", changes.iter().copied())
            };
            if let Some(note) = note {
                row = row.note(note);
            }
            row
        });
        let hearing = self.hearing.map(|index| {
            Banner::new(
                "hearing",
                format!(
                    "Playing \u{201c}{}\u{201d} in place of the song",
                    VERSIONS[index].0
                ),
            )
            .tone(Tone::Accent)
            .icon(IconName::Headphones)
            .action(
                Button::new("hear-song", "Back to the song")
                    .size(ControlSize::Small)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.hearing = None;
                        cx.notify();
                    })),
            )
        });
        div()
            .w(px(380.))
            .rounded(theme.shape.radius_md)
            .overflow_hidden()
            .border_1()
            .border_color(theme.colors.border)
            .bg(theme.colors.background)
            .children(hearing)
            .child(
                VersionList::new("history")
                    .section("Undone edits", undone)
                    .section("Versions", versions)
                    .empty("No versions yet."),
            )
            .into_any_element()
    }

    fn add_dropped(&mut self, dropped: &DroppedFiles, cx: &mut Context<Self>) {
        for path in &dropped.accepted {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            self.pads.extend(name);
        }
        self.dropped = match dropped.rejected.len() {
            0 => format!("Added {} pads.", dropped.accepted.len()),
            n => format!("Added {}; {} not audio.", dropped.accepted.len(), n),
        };
        cx.notify();
    }

    fn drop_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let rows = self.pads.iter().enumerate().map(|(index, pad)| {
            ListItem::new(("pad", index), pad.clone()).icon(IconName::Waveform)
        });
        div()
            .flex()
            .gap(theme.spacing.lg)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w(px(300.))
                    .child(
                        DropZone::new("pads")
                            .accepts(["wav", "flac", "aiff"])
                            .p(px(4.))
                            .on_drop(cx.listener(|this, dropped: &DroppedFiles, _, cx| {
                                this.add_dropped(dropped, cx)
                            }))
                            .children(rows),
                    )
                    .child(
                        Label::new(self.dropped.clone())
                            .size(TextSize::Small)
                            .color(TextColor::Muted),
                    ),
            )
            .child(
                div().w(px(300.)).child(
                    DropZone::new("new-kit")
                        .accepts(["wav", "flac", "aiff"])
                        .hint("Drop audio files to start a kit")
                        .on_drop(cx.listener(|this, dropped: &DroppedFiles, _, cx| {
                            this.add_dropped(dropped, cx)
                        })),
                ),
            )
            .into_any_element()
    }

    fn cost_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let card = |title: &'static str, cost: RunCost| {
            div()
                .w(px(260.))
                .flex()
                .flex_col()
                .gap(theme.spacing.xs)
                .p(theme.spacing.md)
                .rounded(theme.shape.radius_md)
                .bg(theme.colors.elevated)
                .border_1()
                .border_color(theme.colors.border)
                .child(Label::new(title))
                .child(cost)
        };
        div()
            .flex()
            .gap(theme.spacing.md)
            .child(card(
                "Take 1 · Cloud battle",
                RunCost::new("cost-1", Duration::from_secs(84)).tokens(12_034, 2_311),
            ))
            .child(card(
                "Take 2 · generating",
                RunCost::new("cost-2", Duration::from_secs(42))
                    .running(true)
                    .tokens(8_120, 640),
            ))
            .into_any_element()
    }

    fn analysis_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        // A C major chord held, then G7 arriving on the rim.
        let rings = (0..8).map(|ring| {
            let mut levels = [0.08; 12];
            let chord: &[usize] = if ring < 5 { &[0, 4, 7] } else { &[7, 11, 2, 5] };
            for &class in chord {
                levels[class] = 0.55 + ring as f32 * 0.05;
            }
            levels
        });
        div()
            .flex()
            .gap(theme.spacing.lg)
            .child(
                div()
                    .size(px(220.))
                    .child(ChromaWheel::new(rings).loudest(Some(7))),
            )
            .child(
                div()
                    .w(px(360.))
                    .h(px(220.))
                    .rounded(theme.shape.radius_md)
                    .overflow_hidden()
                    .child(Spectrogram::new("spectrogram", &self.spectrogram)),
            )
            .into_any_element()
    }

    fn techniques_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let unused: Vec<&'static str> = TECHNIQUES
            .iter()
            .copied()
            .filter(|technique| !self.techniques.contains(technique))
            .collect();
        div()
            .w(px(420.))
            .p(theme.spacing.md)
            .rounded(theme.shape.radius_md)
            .bg(theme.colors.elevated)
            .border_1()
            .border_color(theme.colors.border)
            .child(
                AddableGroup::new("techniques", "Techniques")
                    .rows(self.techniques.iter().map(|technique| {
                        div()
                            .flex()
                            .items_center()
                            .gap(theme.spacing.md)
                            .child(div().w(px(90.)).child(Label::new(*technique)))
                            .child(
                                div().flex_1().child(
                                    Slider::new(0.4)
                                        .id(SharedString::from(format!("amount-{technique}"))),
                                ),
                            )
                    }))
                    .offers(unused.clone())
                    .add_label("Add technique")
                    .empty("Plays the notes as written.")
                    .on_add(cx.listener(move |this, index: &usize, _, cx| {
                        this.techniques.push(unused[*index]);
                        cx.notify();
                    }))
                    .on_remove(cx.listener(|this, index: &usize, _, cx| {
                        this.techniques.remove(*index);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn modes_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(theme.spacing.sm)
            .px(theme.spacing.md)
            .h(px(44.))
            .w(px(620.))
            .rounded(theme.shape.radius_md)
            .bg(theme.colors.elevated)
            .border_1()
            .border_color(theme.colors.border)
            .child(Button::icon_only("play", IconName::Play))
            .child(Label::new("013.2.1").mono())
            .child(div().flex_1())
            .children((self.octave != 0).then(|| {
                ModeChip::new("octave", format!("MIDI {:+} oct", self.octave))
                    .tooltip("Back to the keyboard's own octave")
                    .on_reset(cx.listener(|this, _, _, cx| {
                        this.octave = 0;
                        cx.notify();
                    }))
            }))
            .children(self.voice_input.then(|| {
                ModeChip::new("voice", "Voice input")
                    .icon(IconName::Mic)
                    .tone(Tone::Warning)
                    .on_reset(cx.listener(|this, _, _, cx| {
                        this.voice_input = false;
                        cx.notify();
                    }))
            }))
            .child(
                Button::new("octave-up", "Oct +")
                    .size(ControlSize::Small)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.octave = (this.octave + 1).min(3);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("voice-on", "Voice")
                    .size(ControlSize::Small)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.voice_input = true;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn dialogs_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(theme.spacing.sm)
            .child(
                Button::new("export", "Export…").on_click(cx.listener(|this, _, _, cx| {
                    this.dialog = Some(DialogShown::Silent);
                    cx.notify();
                })),
            )
            .child(
                Button::new("name-version", "Name this version…").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.dialog = Some(DialogShown::Name);
                        this.name_error = None;
                        cx.notify();
                    },
                )),
            )
            .child(
                Label::new(self.named.clone())
                    .size(TextSize::Small)
                    .color(TextColor::Muted),
            )
            .into_any_element()
    }

    fn name_version(&mut self, cx: &mut Context<Self>) {
        let name = self.version_name.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.name_error = Some("Type a name for this version.".into());
        } else if name == "Mix 2" {
            self.name_error = Some("A version is already called “Mix 2”.".into());
        } else {
            self.named = format!("Named “{name}”.").into();
            self.dialog = None;
        }
        cx.notify();
    }

    fn dialog(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let close = cx.listener(|this, _: &(), _, cx| {
            this.dialog = None;
            cx.notify();
        });
        match self.dialog? {
            DialogShown::Silent => Some(
                Dialog::new("silent", "Export with silent parts?")
                    .icon(IconName::Alert, Tone::Warning)
                    .body("These parts will make no sound in the exported file.")
                    .item(
                        DialogItem::new("Strings")
                            .detail("SoundFont Strings.sf2 is missing")
                            .tone(Tone::Warning),
                    )
                    .item(
                        DialogItem::new("Choir")
                            .detail("The voice engine is not running")
                            .tone(Tone::Warning),
                    )
                    .item(DialogItem::new("Guide vocal").detail("Muted"))
                    .on_dismiss(close)
                    .action(Button::new("silent-cancel", "Cancel").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.dialog = None;
                            cx.notify();
                        },
                    )))
                    .action(
                        Button::new("silent-export", "Export anyway")
                            .primary()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dialog = None;
                                this.named = "Exported with 3 silent parts.".into();
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            ),
            DialogShown::Name => {
                let input = self.version_name.read(cx);
                let field = TextField::new()
                    .placeholder("Version name")
                    .empty(input.is_empty())
                    .focused(input.is_focused(window))
                    .child(self.version_name.clone());
                let mut dialog = Dialog::new("name", "Name this version")
                    .field("Name", field)
                    .initial_focus(&self.version_name.focus_handle(cx))
                    .on_dismiss(close)
                    .action(Button::new("name-cancel", "Cancel").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.dialog = None;
                            cx.notify();
                        },
                    )))
                    .action(
                        Button::new("name-save", "Name")
                            .primary()
                            .on_click(cx.listener(|this, _, _, cx| this.name_version(cx))),
                    );
                if let Some(error) = self.name_error.clone() {
                    dialog = dialog.error(error);
                }
                Some(dialog.into_any_element())
            }
        }
    }

    fn tiles_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let tracks = ["Lead vocal", "Piano", "Strings", "Bass", "Drums", "Pad"];
        div()
            .id("tiles")
            .w(px(760.))
            .flex()
            .flex_col()
            .gap(theme.spacing.md)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                if wheel_intent(event.modifiers) != WheelIntent::Zoom {
                    return;
                }
                let delta = event.delta.pixel_delta(px(20.));
                if let Some(factor) = zoom_factor(delta.y) {
                    this.tile_scale = (this.tile_scale * factor).clamp(0.5, 2.5);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(
                div().w(px(320.)).child(
                    ZoomSlider::new("tile-size", self.tile_scale)
                        .label("Tiles")
                        .on_change(cx.listener(|this, scale: &f32, _, cx| {
                            this.tile_scale = *scale;
                            cx.notify();
                        })),
                ),
            )
            .child(
                TileGrid::new("track-grid")
                    .min_tile_width(px(150.))
                    .scale(self.tile_scale)
                    .tiles(tracks.iter().enumerate().map(|(index, name)| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme.spacing.sm)
                            .p(theme.spacing.md)
                            .rounded(theme.shape.radius_md)
                            .bg(theme.colors.elevated)
                            .border_1()
                            .border_color(theme.colors.border)
                            .child(
                                div()
                                    .h(px(64.) * self.tile_scale)
                                    .rounded(theme.shape.radius_sm)
                                    .bg(theme.categorical(index)),
                            )
                            .child(Label::new(*name))
                    })),
            )
            .into_any_element()
    }

    fn rating_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let takes = ["Take 1 · 2:04", "Take 2 · 1:58", "Take 3 · 2:10"];
        div()
            .w(px(420.))
            .flex()
            .flex_col()
            .gap(theme.spacing.sm)
            .children(takes.iter().enumerate().map(|(index, take)| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(theme.spacing.md)
                    .py(theme.spacing.sm)
                    .rounded(theme.shape.radius_md)
                    .bg(theme.colors.elevated)
                    .border_1()
                    .border_color(theme.colors.border)
                    .child(Label::new(*take))
                    .child(
                        Rating::new(("take-rating", index), self.stars[index])
                            .label(format!("Rate take {}", index + 1))
                            .on_change(cx.listener(move |this, stars: &u8, _, cx| {
                                this.stars[index] = *stars;
                                cx.notify();
                            })),
                    )
            }))
            .child(Rating::new("unheard", 0).disabled(true))
            .into_any_element()
    }

    fn conversation_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let started = self.started;
        let mut panel = AgentPanel::new("workshop", "Song workshop")
            .logo(ProviderLogo::Anthropic)
            .action(
                Button::icon_only("new-chat", IconName::Plus)
                    .tooltip("New conversation")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.started = false;
                        cx.notify();
                    })),
            )
            .centred(!started)
            .heading("Arrange this song")
            .hint("Describe the change; the agent edits the tracks and you approve each step.")
            .empty_state(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(theme.spacing.sm)
                    .child(
                        SuggestionChip::new("s-1", "Lift the chorus").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.started = true;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        SuggestionChip::new("s-2", "Add a bass line").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.started = true;
                                cx.notify();
                            },
                        )),
                    )
                    .child(SuggestionChip::new("s-3", "Make it 30 s shorter").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.started = true;
                            cx.notify();
                        }),
                    )),
            )
            .composer(
                Composer::new("composer")
                    .placeholder("Describe a change…")
                    .model("Claude Opus 5.5")
                    .model_logo(ProviderLogo::Anthropic)
                    .on_send(cx.listener(|this, _, _, cx| {
                        this.started = true;
                        cx.notify();
                    })),
            );
        if started {
            panel = panel.entry(UserMessage::new("Lift the chorus.").id("m-1"));
        }
        div()
            .w(px(620.))
            .h(px(440.))
            .rounded(theme.shape.radius_md)
            .overflow_hidden()
            .border_1()
            .border_color(theme.colors.border)
            .child(panel)
            .into_any_element()
    }

    fn services_demo(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let running = self.engine_running;
        let engine = ServiceRow::new("engine", "VOICEVOX Engine")
            .description("Sings the vocal parts. Started when a song needs it.")
            .state(
                if running {
                    "Running · started by this app"
                } else {
                    "Stopped"
                },
                if running {
                    Tone::Success
                } else {
                    Tone::Neutral
                },
            )
            .when(running, |row| row.version("0.21.1"))
            .child(
                PathField::new("engine-path", self.engine_path)
                    .placeholder("Not found: choose the engine's run file")
                    .on_choose(cx.listener(|this, _, _, cx| {
                        this.engine_path = Some("/opt/voicevox_engine/linux-cpu/run");
                        cx.notify();
                    }))
                    .on_clear(cx.listener(|this, _, _, cx| {
                        this.engine_path = None;
                        cx.notify();
                    })),
            )
            .action(
                Button::new("engine-start", "Start")
                    .size(ControlSize::Small)
                    .disabled(running)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.engine_running = true;
                        cx.notify();
                    })),
            )
            .action(
                Button::new("engine-stop", "Stop")
                    .size(ControlSize::Small)
                    .disabled(!running)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.engine_running = false;
                        cx.notify();
                    })),
            )
            .action(
                Button::new("engine-restart", "Restart")
                    .size(ControlSize::Small)
                    .disabled(!running),
            )
            .message("Started in 2.4 s.", false);
        let cli = ServiceRow::new("claude-cli", "Claude Code")
            .state("Connected · 4 models", Tone::Success)
            .version("2.3.0")
            .trailing(
                UpdateNotice::new("claude-update", "2.4.1")
                    .state(self.update)
                    .command("npm install -g @anthropic-ai/claude-code")
                    .on_update(cx.listener(|this, _, _, cx| {
                        this.update = UpdateState::Running;
                        cx.notify();
                    })),
            );
        let codex = ServiceRow::new("codex-cli", "Codex")
            .state("Unavailable", Tone::Warning)
            .action(Button::new("codex-check", "Check again").size(ControlSize::Small))
            .problem(
                "Could not start codex",
                "codex: command not found (exit 127)",
            );
        div()
            .flex()
            .flex_col()
            .w(px(520.))
            .px(theme.spacing.lg)
            .py(theme.spacing.sm)
            .rounded(theme.shape.radius_md)
            .bg(theme.colors.elevated)
            .border_1()
            .border_color(theme.colors.border)
            .child(engine)
            .child(Divider::horizontal())
            .child(cli)
            .child(Divider::horizontal())
            .child(codex)
            .into_any_element()
    }

    fn clip_menu_model(&self, at: Point<Pixels>, cx: &App) -> MenuModel<ClipCommand> {
        let theme = cx.theme();
        MenuModel::new(at, "Verse 2")
            .item("Rename", ClipCommand::Rename)
            .item("Duplicate", ClipCommand::Duplicate)
            .separator()
            .heading("Playback")
            .toggle("Loop", ClipCommand::ToggleLoop, self.looping)
            .toggle("Mute", ClipCommand::ToggleMute, self.muted)
            .item_greyed_unless(false, "Freeze", ClipCommand::Freeze)
            .separator()
            .heading("Colour")
            .color(
                "Coral",
                ClipCommand::Color("Coral"),
                theme.categorical(0),
                self.clip_color == "Coral",
            )
            .color(
                "Sky",
                ClipCommand::Color("Sky"),
                theme.categorical(1),
                self.clip_color == "Sky",
            )
            .separator()
            .action(
                MenuAction::new("Delete", ClipCommand::Delete)
                    .icon(IconName::Trash)
                    .danger(),
            )
            .with_shortcuts(|cmd| match cmd {
                ClipCommand::Rename => Some("F2".into()),
                ClipCommand::Duplicate => Some("Ctrl+D".into()),
                _ => None,
            })
    }

    fn run_clip_command(&mut self, command: &ClipCommand) {
        match command {
            ClipCommand::Rename => self.said = "Renamed",
            ClipCommand::Duplicate => self.said = "Duplicated",
            ClipCommand::ToggleLoop => {
                self.looping = !self.looping;
                self.said = if self.looping { "Loop on" } else { "Loop off" };
            }
            ClipCommand::ToggleMute => {
                self.muted = !self.muted;
                self.said = if self.muted { "Muted" } else { "Unmuted" };
            }
            ClipCommand::Freeze => {}
            ClipCommand::Color(name) => {
                self.clip_color = name;
                self.said = if *name == "Coral" {
                    "Colour: Coral"
                } else {
                    "Colour: Sky"
                };
            }
            ClipCommand::Delete => self.said = "Deleted",
        }
    }

    fn context_menu(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.menu.render(
            "clip-menu",
            window,
            cx,
            cx.listener(|this, cmd: &ClipCommand, _, cx| {
                this.run_clip_command(cmd);
                cx.notify();
            }),
        )
    }
}

use gpui::App;

impl Render for Parts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(at) = self.initial_menu_at.take() {
            let model = self.clip_menu_model(at, cx);
            self.menu.open(model, window, cx);
        }
        let theme = cx.theme().clone();
        let menu = self.menu_demo(cx);
        let scroll = self.scroll_demo(cx);
        let history = self.history_demo(cx);
        let drops = self.drop_demo(cx);
        let services = self.services_demo(cx);
        let conversation = self.conversation_demo(cx);
        let rating = self.rating_demo(cx);
        let tiles = self.tiles_demo(cx);
        let dialogs = self.dialogs_demo(cx);
        let modes = self.modes_demo(cx);
        let techniques = self.techniques_demo(cx);
        let analysis = self.analysis_demo(cx);
        let cost = self.cost_demo(cx);
        let dialog = self.dialog(window, cx);
        let banners = div()
            .flex()
            .flex_col()
            .w(px(620.))
            .rounded(theme.shape.radius_md)
            .overflow_hidden()
            .border_1()
            .border_color(theme.colors.border)
            .child(
                Banner::new(
                    "missing-font",
                    "2 parts have no sound: the SoundFont Strings.sf2 is missing.",
                )
                .tone(Tone::Warning)
                .action(Button::new("relink", "Find it…").size(ControlSize::Small))
                .on_dismiss(|_, _, _| {}),
            )
            .child(Banner::new(
                "read-only",
                "Opened read-only: another window is editing this song.",
            ))
            .into_any_element();
        let switch = common::theme_switch(self, cx);
        WindowFrame::new()
            .font(theme.typography.ui.clone())
            .text_color(theme.colors.text)
            .size_full()
            .flex()
            .flex_col()
            .child(
                TitleBar::new()
                    .title("Studio parts")
                    .app_icon(common::app_icon("atelier"))
                    .trailing(switch),
            )
            .child(
                div()
                    .id("parts")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .bg(theme.colors.surface)
                    .p(theme.spacing.xl)
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.xl)
                    .children(
                        [
                            ("Context menu", menu.into_any_element()),
                            ("Scrollbar", scroll.into_any_element()),
                            ("Version history", history.into_any_element()),
                            ("Banners", banners.into_any_element()),
                            ("Dropping files", drops.into_any_element()),
                            ("Outside programs", services.into_any_element()),
                            ("Empty conversation", conversation),
                            ("Rating", rating),
                            ("Tiles", tiles),
                            ("Dialogs", dialogs),
                            ("Mode chips", modes),
                            ("Techniques", techniques),
                            ("Analysis", analysis),
                            ("Run cost", cost),
                        ]
                        .into_iter()
                        .filter(|(title, _)| self.only.is_none_or(|only| *title == only))
                        .map(|(title, body)| Self::section(title, body, cx)),
                    ),
            )
            .children(self.context_menu(window, cx))
            .children(dialog)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let menu = args.iter().any(|arg| arg == "--menu");
    // `--dialog silent|name` opens a dialog, for screenshots.
    let dialog_at = args
        .iter()
        .position(|arg| arg == "--dialog")
        .and_then(|at| args.get(at + 1))
        .and_then(|which| match which.as_str() {
            "silent" => Some(DialogShown::Silent),
            "name" => Some(DialogShown::Name),
            _ => None,
        });
    // `--only "Banners"` shows one section, for screenshots.
    let only: Option<&'static str> = args
        .iter()
        .position(|arg| arg == "--only")
        .and_then(|at| args.get(at + 1))
        .map(|title| &*title.clone().leak());
    common::run("Studio parts", 1100., 820., move |choice, cx| {
        let version_name = cx.new(|cx| TextInput::new(cx).with_text("Mix 2", cx));
        // Return in the name field answers the dialog, as its Name button does.
        cx.subscribe(
            &version_name,
            |this: &mut Parts, _, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Submit) {
                    this.name_version(cx);
                }
            },
        )
        .detach();
        Parts {
            choice,
            only,
            menu: MenuHost::new(cx),
            initial_menu_at: menu.then(|| point(px(60.), px(150.))),
            looping: true,
            muted: false,
            clip_color: "Coral",
            said: "Right-click the clip, or press the button.",
            takes: ScrollHandle::new(),
            version: Some(1),
            hearing: Some(1),
            undone: true,
            pads: vec![
                "Kick.wav".into(),
                "Snare.wav".into(),
                "Hat closed.wav".into(),
            ],
            dropped: "Drag audio files from the desktop onto the pads.".into(),
            engine_running: true,
            engine_path: Some("/opt/voicevox_engine/linux-cpu/run"),
            update: UpdateState::Available,
            started: false,
            stars: [4, 0, 2],
            tile_scale: 1.,
            dialog: dialog_at,
            version_name,
            name_error: None,
            named: "No version named yet.".into(),
            octave: 1,
            voice_input: true,
            techniques: vec!["Vibrato", "Legato"],
            spectrogram: sweep(),
        }
    })
}
