//! Atelier display and audio-creator indicator components:
//! [`Tone`], [`Badge`], [`StatusDot`], [`ModeChip`], [`LiveIndicator`], [`Stat`], [`Banner`],
//! [`LevelMeter`], [`Readout`], [`ReadoutStrip`], [`SectionHeader`], [`Divider`], [`Kbd`],
//! and [`Avatar`].

use rune::{Color, Cursor, El, IntoPressHandler, TextStyle, TxHandler, col, el, icon, row, text};
use rune_kit::Kit;

use crate::icons::IconName;
use crate::theme::{AtelierTokens, atelier};

/// Semantic colour tone shared by badges, banners, stats, chips, and status dots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Muted neutral surface.
    #[default]
    Neutral,
    /// Interactive accent tone.
    Accent,
    /// AI agent tone.
    Agent,
    /// Positive / healthy state.
    Success,
    /// Caution / pending state.
    Warning,
    /// Error / destructive state.
    Danger,
    /// Informational state.
    Info,
}

impl Tone {
    /// Returns `(ink, wash)` colours for this tone from `at`.
    pub fn colors(self, at: &AtelierTokens) -> (Color, Color) {
        match self {
            Self::Neutral => (at.text_muted, at.control),
            Self::Accent => (at.accent_text, at.accent_wash),
            Self::Agent => (at.agent, at.agent_wash),
            Self::Success => (at.success, at.success_wash),
            Self::Warning => (at.warning, at.warning_wash),
            Self::Danger => (at.danger, at.danger_wash),
            Self::Info => (at.info, at.info_wash),
        }
    }
}

/// Compact pill badge with optional icon and semantic tone.
pub struct Badge {
    label: String,
    tone: Tone,
    icon: Option<IconName>,
}

impl Badge {
    /// Creates a neutral badge.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::Neutral,
            icon: None,
        }
    }

    /// Sets the semantic tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Adds a leading icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Builds the badge element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let (ink, wash) = self.tone.colors(&at);
        let mut node = row()
            .center_y()
            .gap(at.spacing.xs)
            .h(20.0)
            .px(at.spacing.sm)
            .radius(999.0)
            .fill(wash)
            .border(at.hairline, ink.alpha(0.25));
        if let Some(ic) = self.icon {
            node = node.child(icon(ic.icon(), 11.0).color(ink));
        }
        node.child(
            text(self.label)
                .font(TextStyle::new(
                    at.typography.size_xs,
                    at.typography.label_weight,
                ))
                .color(ink),
        )
    }
}

/// Small circular status dot in any [`Tone`].
pub struct StatusDot {
    tone: Tone,
    size: f32,
}

impl StatusDot {
    /// Creates an 8 pt status dot.
    pub fn new(tone: Tone) -> Self {
        Self { tone, size: 8.0 }
    }

    /// Overrides the dot diameter in points.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Builds the status dot element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let (ink, _) = self.tone.colors(&at);
        el().size(self.size, self.size)
            .radius(self.size * 0.5)
            .fill(ink)
    }
}

/// Active-mode pill chip with a dismiss/reset affordance (`ModeChip`).
pub struct ModeChip {
    label: String,
    tone: Tone,
    icon: Option<IconName>,
    on_reset: Option<TxHandler>,
}

impl ModeChip {
    /// Creates a mode chip.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::Accent,
            icon: None,
            on_reset: None,
        }
    }

    /// Sets the semantic tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Adds a leading icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Installs a reset/dismiss press handler.
    pub fn on_reset<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_reset = Some(handler.into_tx_handler());
        self
    }

    /// Builds the mode chip element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let (ink, wash) = self.tone.colors(&at);
        let h = if at.touch { 32.0 } else { 22.0 };
        let mut node = row()
            .center_y()
            .gap(at.spacing.xs)
            .h(h)
            .px(at.spacing.sm)
            .radius(999.0)
            .fill(wash)
            .border(at.hairline, ink.alpha(0.35))
            .role("button")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover_fill(ink.alpha(0.22));
        if let Some(ic) = self.icon {
            node = node.child(icon(ic.icon(), 12.0).color(ink));
        }
        node = node
            .child(
                text(self.label)
                    .font(TextStyle::new(
                        at.typography.size_xs,
                        at.typography.label_weight,
                    ))
                    .color(ink),
            )
            .child(icon(&crate::icons::CLOSE, 10.0).color(ink.alpha(0.75)));
        if let Some(handler) = self.on_reset {
            node = node.on_press(handler);
        }
        node
    }
}

/// Live / armed indicator pill (`LiveIndicator`).
pub struct LiveIndicator {
    label: String,
    active: bool,
    tone: Tone,
    active_tone: Tone,
}

impl LiveIndicator {
    /// Creates a live indicator (inactive by default, turning `Danger` when active).
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            active: false,
            tone: Tone::Neutral,
            active_tone: Tone::Danger,
        }
    }

    /// Sets whether the indicator is currently active/live.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets the resting tone when inactive.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the active tone when live.
    pub fn active_tone(mut self, tone: Tone) -> Self {
        self.active_tone = tone;
        self
    }

    /// Builds the live indicator element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let active_tone = if self.active {
            self.active_tone
        } else {
            self.tone
        };
        let (ink, wash) = active_tone.colors(&at);
        row()
            .center_y()
            .gap(at.spacing.xs)
            .h(22.0)
            .px(at.spacing.sm)
            .radius(999.0)
            .fill(wash)
            .border(at.hairline, ink.alpha(if self.active { 0.45 } else { 0.2 }))
            .child(StatusDot::new(active_tone).size(6.0).build(k))
            .child(
                text(self.label)
                    .font(TextStyle::new(
                        at.typography.size_xs,
                        at.typography.label_weight,
                    ))
                    .color(ink),
            )
    }
}

/// Size tier for [`Stat`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StatSize {
    /// Compact figure.
    Small,
    /// Standard figure.
    #[default]
    Medium,
    /// Hero display figure.
    Display,
}

/// Numeric readout with caption, tabular monospace figure, and optional unit (`Stat`).
pub struct Stat {
    caption: String,
    value: String,
    unit: Option<String>,
    size: StatSize,
    tone: Option<Tone>,
    inline: bool,
}

impl Stat {
    /// Creates a stat with caption and value (empty value renders as an em-dash).
    pub fn new(caption: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            value: value.into(),
            unit: None,
            size: StatSize::Medium,
            tone: None,
            inline: false,
        }
    }

    /// Appends a unit label (e.g. `"dB"`, `"BPM"`, `"ms"`).
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Sets the figure size.
    pub fn size(mut self, size: StatSize) -> Self {
        self.size = size;
        self
    }

    /// Sets an optional semantic tone for the figure.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Places caption and figure on one horizontal line instead of stacked.
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }

    /// Builds the stat element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let figure_size = match self.size {
            StatSize::Small => at.typography.size_md,
            StatSize::Medium => at.typography.size_xl,
            StatSize::Display => at.typography.size_display,
        };
        let value_color = self.tone.map_or(at.text, |tone| tone.colors(&at).0);
        let shown = if self.value.is_empty() {
            "—".to_owned()
        } else {
            self.value
        };

        let caption = text(self.caption)
            .font(TextStyle::new(
                at.typography.size_xs,
                at.typography.label_weight,
            ))
            .color(at.text_muted);

        let mut figure = row().center_y().gap(at.spacing.xs).child(
            text(shown)
                .font(TextStyle::new(figure_size, at.typography.heading_weight).mono())
                .color(value_color),
        );
        if let Some(u) = self.unit {
            figure = figure.child(
                text(u)
                    .font(TextStyle::new(at.typography.size_xs, 400.0).mono())
                    .color(at.text_faint),
            );
        }

        if self.inline {
            row()
                .center_y()
                .gap(at.spacing.sm)
                .child(caption)
                .child(figure)
        } else {
            col().gap(at.spacing.xxs).child(caption).child(figure)
        }
    }
}

/// Semantic notice / alert banner (`Banner`).
pub struct Banner {
    message: String,
    tone: Tone,
    icon: Option<IconName>,
    actions: Vec<El>,
    on_dismiss: Option<TxHandler>,
}

impl Banner {
    /// Creates an informational banner.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            tone: Tone::Info,
            icon: None,
            actions: Vec::new(),
            on_dismiss: None,
        }
    }

    /// Sets the semantic tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Overrides the leading icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Appends an action element (typically a small [`crate::Button`]).
    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    /// Adds a dismiss close button wired to `handler`.
    pub fn on_dismiss<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_dismiss = Some(handler.into_tx_handler());
        self
    }

    /// Builds the banner element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let (ink, wash) = self.tone.colors(&at);
        let leading_icon = self.icon.unwrap_or(match self.tone {
            Tone::Success => IconName::Check,
            Tone::Warning | Tone::Danger => IconName::Alert,
            Tone::Agent => IconName::Sparkles,
            _ => IconName::Info,
        });

        let mut bar = row()
            .w_full()
            .center_y()
            .gap(at.spacing.sm)
            .px(at.spacing.md)
            .py(at.spacing.sm)
            .radius(at.shape.radius_md)
            .fill(wash)
            .border(at.hairline, ink.alpha(0.35))
            .child(icon(leading_icon.icon(), 15.0).color(ink))
            .child(
                text(self.message)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap()
                    .font(TextStyle::new(at.typography.size_sm, 400.0))
                    .color(at.text),
            );

        for act in self.actions {
            bar = bar.child(act);
        }
        if let Some(handler) = self.on_dismiss {
            bar = bar.child(
                row()
                    .center()
                    .size(24.0, 24.0)
                    .radius(at.shape.radius_sm)
                    .role("button")
                    .label("Dismiss")
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .hover_fill(at.hover)
                    .on_press(handler)
                    .child(icon(&crate::icons::CLOSE, 12.0).color(at.text_muted)),
            );
        }
        bar
    }
}

/// Floor of [`meter_position`] in decibels (`-60.0 dB`).
pub const METER_FLOOR_DB: f32 = -60.0;

/// Maps a decibel reading (e.g. `-12.0`) onto `0.0..=1.0`, matching `atelier::LevelMeter::position`.
pub fn meter_position(db: f32) -> f32 {
    if !db.is_finite() || db <= METER_FLOOR_DB {
        return 0.0;
    }
    ((db - METER_FLOOR_DB) / -METER_FLOOR_DB).clamp(0.0, 1.0)
}

/// Audio dB level meter with peak hold and clip indicator (`LevelMeter`).
pub struct LevelMeter {
    level: f32,
    peak: Option<f32>,
    clipped: bool,
    horizontal: bool,
    thickness: f32,
    length: f32,
}

impl LevelMeter {
    /// Creates a vertical level meter with normalized `level` in `0.0..=1.0`.
    pub fn new(level: f32) -> Self {
        Self {
            level: level.clamp(0.0, 1.0),
            peak: None,
            clipped: false,
            horizontal: false,
            thickness: 8.0,
            length: 96.0,
        }
    }

    /// Sets the peak-hold position in `0.0..=1.0`.
    pub fn peak(mut self, peak: f32) -> Self {
        self.peak = Some(peak.clamp(0.0, 1.0));
        self
    }

    /// Lights the clip cap at the top/end of the meter.
    pub fn clipped(mut self, clipped: bool) -> Self {
        self.clipped = clipped;
        self
    }

    /// Switches to a horizontal bar meter.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// Overrides the meter bar thickness and length in points.
    pub fn dimensions(mut self, thickness: f32, length: f32) -> Self {
        self.thickness = thickness.max(4.0);
        self.length = length.max(24.0);
        self
    }

    /// Builds the level meter element using Atelier's 3-stop `meter` ramp.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let radius = (self.thickness * 0.5).min(at.shape.radius_xs + 1.0);
        let fill_color = if self.clipped || self.level >= 0.92 {
            at.meter[2]
        } else if self.level >= 0.72 {
            at.meter[1]
        } else {
            at.meter[0]
        };

        if self.horizontal {
            let filled_w = (self.length * self.level).round();
            let mut track = el()
                .size(self.length, self.thickness)
                .radius(radius)
                .fill(at.sunken)
                .border(at.hairline, at.border)
                .child(
                    el().size(filled_w, self.thickness)
                        .radius(radius)
                        .fill(fill_color)
                        .absolute(0.0, 0.0),
                );
            if let Some(pk) = self.peak {
                let x = ((self.length - 2.0) * pk).clamp(0.0, self.length - 2.0);
                track = track.child(
                    el().size(2.0, self.thickness)
                        .fill(if self.clipped { at.meter[2] } else { at.text })
                        .absolute(x, 0.0),
                );
            }
            track
        } else {
            let filled_h = (self.length * self.level).round();
            let top_y = (self.length - filled_h).max(0.0);
            let mut track = el()
                .size(self.thickness, self.length)
                .radius(radius)
                .fill(at.sunken)
                .border(at.hairline, at.border)
                .child(
                    el().size(self.thickness, filled_h)
                        .radius(radius)
                        .fill(fill_color)
                        .absolute(0.0, top_y),
                );
            if let Some(pk) = self.peak {
                let y = ((self.length - 2.0) * (1.0 - pk)).clamp(0.0, self.length - 2.0);
                track = track.child(
                    el().size(self.thickness, 2.0)
                        .fill(if self.clipped { at.meter[2] } else { at.text })
                        .absolute(0.0, y),
                );
            }
            track
        }
    }
}

/// One transport readout cell (e.g. `120.0 BPM` or `01:02:14`).
pub struct Readout {
    label: String,
    value: String,
}

impl Readout {
    /// Creates a transport readout cell.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }

    /// Builds the readout cell element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        col()
            .px(at.spacing.sm)
            .py(at.spacing.xs)
            .gap(1.0)
            .child(
                text(self.value)
                    .font(
                        TextStyle::new(at.typography.size_md, at.typography.heading_weight).mono(),
                    )
                    .color(at.text),
            )
            .child(
                text(self.label)
                    .font(TextStyle::new(at.typography.size_xs, 400.0))
                    .color(at.text_faint),
            )
    }
}

/// Recessed transport readout strip (`ReadoutStrip`) holding multiple [`Readout`] cells.
pub struct ReadoutStrip {
    cells: Vec<Readout>,
}

impl ReadoutStrip {
    /// Creates an empty readout strip.
    pub fn new() -> Self {
        Self { cells: Vec::new() }
    }

    /// Appends a [`Readout`] cell.
    pub fn cell(mut self, readout: Readout) -> Self {
        self.cells.push(readout);
        self
    }

    /// Builds the readout strip element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut strip = row()
            .center_y()
            .radius(at.shape.radius_md)
            .fill(at.sunken)
            .border(at.hairline, at.border);
        for (i, cell) in self.cells.into_iter().enumerate() {
            if i > 0 {
                strip = strip.child(el().w(at.hairline).h(24.0).fill(at.separator));
            }
            strip = strip.child(cell.build(k));
        }
        strip
    }
}

impl Default for ReadoutStrip {
    fn default() -> Self {
        Self::new()
    }
}

/// Section title row for sidebars, inspectors, and settings groups (`SectionHeader`).
pub struct SectionHeader {
    title: String,
    trailing: Option<El>,
}

impl SectionHeader {
    /// Creates a section header.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            trailing: None,
        }
    }

    /// Adds a trailing accessory (e.g. a small button or count badge).
    pub fn trailing(mut self, trailing: El) -> Self {
        self.trailing = Some(trailing);
        self
    }

    /// Builds the section header element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut node = row().w_full().center_y().gap(at.spacing.sm).child(
            text(self.title)
                .grow(1.0)
                .font(TextStyle::new(
                    at.typography.size_sm,
                    at.typography.heading_weight,
                ))
                .color(at.text_muted),
        );
        if let Some(t) = self.trailing {
            node = node.child(t);
        }
        node
    }
}

/// Hairline horizontal or vertical separator (`Divider`).
pub struct Divider {
    vertical: bool,
}

impl Divider {
    /// Horizontal hairline divider.
    pub fn horizontal() -> Self {
        Self { vertical: false }
    }

    /// Vertical hairline divider.
    pub fn vertical() -> Self {
        Self { vertical: true }
    }

    /// Builds the divider element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        if self.vertical {
            el().w(at.hairline).h_full().fill(at.separator)
        } else {
            el().w_full().h(at.hairline).fill(at.separator)
        }
    }
}

/// Keyboard shortcut keycap badge (`Kbd`).
pub struct Kbd {
    keys: String,
}

impl Kbd {
    /// Creates a keycap badge.
    pub fn new(keys: impl Into<String>) -> Self {
        Self { keys: keys.into() }
    }

    /// Builds the keycap element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        row()
            .center()
            .h(20.0)
            .px(5.0)
            .radius(at.shape.radius_xs)
            .fill(at.control)
            .border(at.hairline, at.border_strong)
            .child(
                text(self.keys)
                    .font(TextStyle::new(at.typography.size_xs, at.typography.label_weight).mono())
                    .color(at.text_muted),
            )
    }
}

/// Circular user or agent avatar (`Avatar`).
pub struct Avatar {
    initials: Option<String>,
    icon: Option<IconName>,
    tone: Tone,
    size: f32,
}

impl Avatar {
    /// Creates a text-initials avatar.
    pub fn initials(text: impl Into<String>) -> Self {
        Self {
            initials: Some(text.into()),
            icon: None,
            tone: Tone::Accent,
            size: 28.0,
        }
    }

    /// Creates an icon avatar (e.g. `IconName::Sparkles` for an AI agent).
    pub fn icon(icon: IconName) -> Self {
        Self {
            initials: None,
            icon: Some(icon),
            tone: Tone::Agent,
            size: 28.0,
        }
    }

    /// Sets the semantic tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the diameter in points.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Builds the avatar element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let (ink, wash) = self.tone.colors(&at);
        let mut node = row()
            .center()
            .size(self.size, self.size)
            .radius(self.size * 0.5)
            .fill(wash)
            .border(at.hairline, ink.alpha(0.35));
        if let Some(ic) = self.icon {
            node = node.child(icon(ic.icon(), self.size * 0.52).color(ink));
        } else if let Some(init) = self.initials {
            node = node.child(
                text(init)
                    .font(TextStyle::new(
                        (self.size * 0.4).max(10.0),
                        at.typography.heading_weight,
                    ))
                    .color(ink),
            );
        }
        node
    }
}
