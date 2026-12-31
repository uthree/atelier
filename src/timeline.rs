//! Generic timeline skeleton for audio, video, animation and data-series editors.
//!
//! Decouples time display from pixels via [`TimeFormat`] ([`BarsBeats`], [`Timecode`],
//! [`Seconds`]), shares horizontal scroll/zoom geometry in [`TimeAxis`], provides three-state
//! [`Latch`] buttons (including [`arm_latch`]), and composes [`TimelineRuler`], [`TrackHeader`]
//! and [`TimelineViewport`] with [`crate::Follow`] and [`crate::BackToPlayhead`].

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Pixels, RenderOnce, SharedString, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::display::Tone;
use crate::follow::BackToPlayhead;
use crate::gestures::ruler_snap;
use crate::icon::{Icon, IconName};
use crate::text::{Label, TextColor, TextSize};
use crate::theme::{ActiveTheme, Theme, contrast};

/// Standard height of a [`TimelineRuler`] strip in logical pixels.
pub const RULER_HEIGHT: f32 = 28.0;

/// Leading track colour stripe thickness on a [`TrackHeader`].
pub const TRACK_STRIPE_WIDTH: f32 = 3.0;

/// Default width of the track-header column in a [`TimelineViewport`].
pub const DEFAULT_HEADER_WIDTH: f32 = 220.0;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type SeekHandler = Rc<dyn Fn(f64, &mut Window, &mut App) + 'static>;

/// Adaptive stride (in major divisions) that keeps ruler labels legible without crowding as the
/// viewport zooms out.
pub fn label_every(major_width: f32) -> u32 {
    if major_width >= 44.0 {
        1
    } else if major_width >= 12.0 {
        4
    } else {
        16
    }
}

/// Formats timeline units for rulers, grid subdivisions and transport readouts.
///
/// The timeline engine works in plain `f64` units (for example quarter-note beats in a DAW or
/// seconds in a video editor); a [`TimeFormat`] decides where major divisions land and how to
/// label them.
pub trait TimeFormat {
    /// Width of one major division in timeline units (for example `4.0` beats per bar in 4/4, or
    /// `1.0` second).
    fn unit_per_major(&self) -> f64;

    /// Short ruler label at `unit` (for example `"1"`, `"5"`, `"00:00:10:00"`, `"1:00"`).
    fn format_major(&self, unit: f64) -> String;

    /// Detailed position readout for a transport strip or tooltip.
    fn format_position(&self, unit: f64) -> String;

    /// Finest grid step (in timeline units) that keeps consecutive lines at least `min_spacing`
    /// pixels apart at `axis`'s current zoom.
    fn grid_step(&self, axis: &TimeAxis, min_spacing: Pixels) -> f64;

    /// Number of major divisions between consecutive ruler labels when one major division spans
    /// `major_width` pixels.
    fn major_label_every(&self, major_width: f32) -> u32 {
        label_every(major_width)
    }
}

/// Musical bar/beat formatting where one timeline unit equals one quarter-note beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarsBeats {
    /// Beats per bar (e.g. `4` in 4/4, `3` in 3/4).
    pub beats_per_bar: u32,
}

impl Default for BarsBeats {
    fn default() -> Self {
        Self { beats_per_bar: 4 }
    }
}

impl BarsBeats {
    /// A bar/beat format with `beats_per_bar` beats per bar (clamped to at least 1).
    pub fn new(beats_per_bar: u32) -> Self {
        Self {
            beats_per_bar: beats_per_bar.max(1),
        }
    }
}

impl TimeFormat for BarsBeats {
    fn unit_per_major(&self) -> f64 {
        self.beats_per_bar.max(1) as f64
    }

    fn format_major(&self, unit: f64) -> String {
        let bar = (unit.max(0.0) / self.unit_per_major()).floor() as u64 + 1;
        bar.to_string()
    }

    fn format_position(&self, unit: f64) -> String {
        let beats = unit.max(0.0);
        let bpb = self.unit_per_major();
        let bar = (beats / bpb).floor() as u64 + 1;
        let rem = beats - ((bar - 1) as f64 * bpb);
        let beat = rem.floor() as u64 + 1;
        let sub = ((rem - rem.floor()) * 4.0).floor() as u64 + 1;
        format!("{bar}.{beat}.{sub}")
    }

    fn grid_step(&self, axis: &TimeAxis, min_spacing: Pixels) -> f64 {
        const DIVISIONS: [f64; 7] = [0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
        let min = f32::from(min_spacing);
        for step in DIVISIONS {
            if step as f32 * axis.pixels_per_unit >= min {
                return step;
            }
        }
        let mut step = self.unit_per_major();
        while (step as f32) * axis.pixels_per_unit < min {
            step *= 2.0;
        }
        step
    }
}

/// SMPTE-style `HH:MM:SS:FF` timecode formatting where one timeline unit equals one second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timecode {
    /// Frame rate in frames per second (for example `24.0`, `30.0`, `60.0`).
    pub fps: f64,
}

impl Default for Timecode {
    fn default() -> Self {
        Self { fps: 30.0 }
    }
}

impl Timecode {
    /// A timecode format running at `fps` frames per second (clamped to >= 1.0).
    pub fn new(fps: f64) -> Self {
        Self { fps: fps.max(1.0) }
    }
}

impl TimeFormat for Timecode {
    fn unit_per_major(&self) -> f64 {
        1.0
    }

    fn format_major(&self, unit: f64) -> String {
        let secs = unit.max(0.0);
        let total = secs.floor() as u64;
        let h = total / 3600;
        let m = (total % 3600) / 60;
        let s = total % 60;
        if h > 0 {
            format!("{h:02}:{m:02}:{s:02}")
        } else {
            format!("{m:02}:{s:02}")
        }
    }

    fn format_position(&self, unit: f64) -> String {
        let secs = unit.max(0.0);
        let fps = self.fps.max(1.0);
        let total_frames = (secs * fps).floor() as u64;
        let fps_int = fps.round().max(1.0) as u64;
        let frames = total_frames % fps_int;
        let total_secs = total_frames / fps_int;
        let s = total_secs % 60;
        let m = (total_secs / 60) % 60;
        let h = total_secs / 3600;
        format!("{h:02}:{m:02}:{s:02}:{frames:02}")
    }

    fn grid_step(&self, axis: &TimeAxis, min_spacing: Pixels) -> f64 {
        let frame = 1.0 / self.fps.max(1.0);
        let candidates = [
            frame,
            frame * 2.0,
            frame * 5.0,
            0.25,
            0.5,
            1.0,
            2.0,
            5.0,
            10.0,
            30.0,
            60.0,
        ];
        let min = f32::from(min_spacing);
        for step in candidates {
            if step as f32 * axis.pixels_per_unit >= min {
                return step;
            }
        }
        let mut step = 120.0;
        while (step as f32) * axis.pixels_per_unit < min {
            step *= 2.0;
        }
        step
    }

    fn major_label_every(&self, major_width: f32) -> u32 {
        if major_width >= 56.0 {
            1
        } else if major_width >= 28.0 {
            2
        } else if major_width >= 12.0 {
            5
        } else if major_width >= 5.0 {
            15
        } else {
            60
        }
    }
}

/// Plain clock-seconds formatting (`0s`, `5s`, `1:30`, `1:23.4`) where one unit equals one second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seconds;

impl TimeFormat for Seconds {
    fn unit_per_major(&self) -> f64 {
        1.0
    }

    fn format_major(&self, unit: f64) -> String {
        let total = unit.max(0.0).round() as u64;
        if total < 60 {
            format!("{total}s")
        } else {
            let m = total / 60;
            let s = total % 60;
            format!("{m}:{s:02}")
        }
    }

    fn format_position(&self, unit: f64) -> String {
        let secs = unit.max(0.0);
        let m = (secs / 60.0).floor() as u64;
        let rem = secs - (m as f64 * 60.0);
        if m > 0 {
            format!("{m}:{rem:04.1}")
        } else {
            format!("{rem:.2}s")
        }
    }

    fn grid_step(&self, axis: &TimeAxis, min_spacing: Pixels) -> f64 {
        const CANDIDATES: [f64; 10] = [0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0];
        let min = f32::from(min_spacing);
        for step in CANDIDATES {
            if step as f32 * axis.pixels_per_unit >= min {
                return step;
            }
        }
        let mut step = 120.0;
        while (step as f32) * axis.pixels_per_unit < min {
            step *= 2.0;
        }
        step
    }
}

/// One visible major tick computed by [`TimeAxis::major_ticks`].
#[derive(Clone, Debug, PartialEq)]
pub struct RulerTick {
    /// Timeline position in units.
    pub unit: f64,
    /// Horizontal pixel coordinate relative to the ruler's left edge.
    pub x: Pixels,
    /// Optional major label (present when this tick aligns with the adaptive label stride).
    pub label: Option<String>,
}

/// Horizontal scroll and zoom geometry shared across timeline editors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeAxis {
    /// Pixels drawn per one timeline unit (e.g. pixels per beat or pixels per second).
    pub pixels_per_unit: f32,
    /// Timeline unit at the left edge of the visible area (`>= 0.0`).
    pub scroll_units: f64,
    /// Narrowest allowed `pixels_per_unit`.
    pub min_pixels_per_unit: f32,
    /// Widest allowed `pixels_per_unit`.
    pub max_pixels_per_unit: f32,
}

impl Default for TimeAxis {
    fn default() -> Self {
        Self {
            pixels_per_unit: 48.0,
            scroll_units: 0.0,
            min_pixels_per_unit: Self::DEFAULT_MIN_PIXELS_PER_UNIT,
            max_pixels_per_unit: Self::DEFAULT_MAX_PIXELS_PER_UNIT,
        }
    }
}

impl TimeAxis {
    /// Default narrowest scale (matches Auris Studio's timeline minimum).
    pub const DEFAULT_MIN_PIXELS_PER_UNIT: f32 = 6.0;
    /// Default widest scale (matches Auris Studio's timeline maximum).
    pub const DEFAULT_MAX_PIXELS_PER_UNIT: f32 = 720.0;

    /// A timeline axis starting at `0.0` with `pixels_per_unit`.
    pub fn new(pixels_per_unit: f32) -> Self {
        let mut axis = Self::default();
        axis.pixels_per_unit =
            pixels_per_unit.clamp(axis.min_pixels_per_unit, axis.max_pixels_per_unit);
        axis
    }

    /// Customises the minimum and maximum zoom bounds.
    pub fn with_bounds(mut self, min: f32, max: f32) -> Self {
        let min = min.max(0.01);
        let max = max.max(min);
        self.min_pixels_per_unit = min;
        self.max_pixels_per_unit = max;
        self.pixels_per_unit = self.pixels_per_unit.clamp(min, max);
        self
    }

    /// Screen x of `unit`, relative to the left edge of the timeline body.
    pub fn unit_to_x(&self, unit: f64) -> Pixels {
        px(((unit - self.scroll_units) * self.pixels_per_unit as f64) as f32)
    }

    /// Timeline unit at screen x, relative to the left edge of the timeline body.
    pub fn x_to_unit(&self, x: Pixels) -> f64 {
        if self.pixels_per_unit <= 0.0 {
            return self.scroll_units;
        }
        self.scroll_units + (f32::from(x) as f64 / self.pixels_per_unit as f64)
    }

    /// Pixel width covered by a `span`-long duration.
    pub fn span_to_width(&self, span: f64) -> Pixels {
        px((span * self.pixels_per_unit as f64) as f32)
    }

    /// Duration covered by `width` pixels.
    pub fn width_to_span(&self, width: Pixels) -> f64 {
        if self.pixels_per_unit <= 0.0 {
            return 0.0;
        }
        f32::from(width) as f64 / self.pixels_per_unit as f64
    }

    /// `(start, end)` unit range visible in a viewport `width` pixels wide.
    pub fn visible_range(&self, width: Pixels) -> (f64, f64) {
        (
            self.scroll_units,
            self.scroll_units + self.width_to_span(width),
        )
    }

    /// Apply one keyboard zoom command while keeping the left edge fixed.
    pub fn zoom_step(&mut self, zoom_in: bool) {
        self.zoom_by(if zoom_in { 1.3 } else { 1.0 / 1.3 }, px(0.0));
    }

    /// Zooms by `factor` while holding the timeline position under `anchor_x` stationary.
    pub fn zoom_by(&mut self, factor: f32, anchor_x: Pixels) {
        let anchor_unit = self.x_to_unit(anchor_x);
        self.pixels_per_unit = (self.pixels_per_unit * factor)
            .clamp(self.min_pixels_per_unit, self.max_pixels_per_unit);
        if self.pixels_per_unit > 0.0 {
            let units_before_anchor = f32::from(anchor_x) as f64 / self.pixels_per_unit as f64;
            self.scroll_units = (anchor_unit - units_before_anchor).max(0.0);
        }
    }

    /// Logarithmic zoom position in `0.0..=1.0`, for wiring directly to a [`crate::Slider`].
    pub fn zoom_fraction(&self) -> f32 {
        let span = (self.max_pixels_per_unit / self.min_pixels_per_unit).ln();
        if span <= 0.0 {
            return 0.0;
        }
        ((self.pixels_per_unit / self.min_pixels_per_unit).ln() / span).clamp(0.0, 1.0)
    }

    /// Sets zoom from a logarithmic `0.0..=1.0` slider position while holding the left edge steady.
    pub fn set_zoom_fraction(&mut self, fraction: f32) {
        let span = (self.max_pixels_per_unit / self.min_pixels_per_unit).ln();
        let scale = self.min_pixels_per_unit * (fraction.clamp(0.0, 1.0) * span).exp();
        self.pixels_per_unit = scale.clamp(self.min_pixels_per_unit, self.max_pixels_per_unit);
    }

    /// Scrolls horizontally by a pixel delta, clamping at `0.0`.
    pub fn scroll_by(&mut self, delta_x: Pixels) {
        let delta_units = self.width_to_span(delta_x);
        self.scroll_units = (self.scroll_units + delta_units).max(0.0);
    }

    /// Scrolls so `unit` is visible inside a viewport `width` pixels wide, with a 1/8 margin.
    pub fn scroll_to_reveal(&mut self, unit: f64, width: Pixels) {
        let (start, end) = self.visible_range(width);
        let span = self.width_to_span(width);
        let margin = span / 8.0;
        if unit < start {
            self.scroll_units = (unit - margin).max(0.0);
        } else if unit > end {
            self.scroll_units = (unit - span + margin).max(0.0);
        }
    }

    /// Computes visible major ticks and their adaptive labels across `width` pixels using `format`.
    pub fn major_ticks<F: TimeFormat + ?Sized>(&self, format: &F, width: Pixels) -> Vec<RulerTick> {
        let major_units = format.unit_per_major().max(1e-6);
        let major_px = major_units as f32 * self.pixels_per_unit;
        if major_px <= 0.0 || f32::from(width) <= 0.0 {
            return Vec::new();
        }
        let stride = format.major_label_every(major_px).max(1) as u64;
        let (start, end) = self.visible_range(width);
        let first_idx = (start.max(0.0) / major_units).floor() as u64;
        let last_idx = (end.max(0.0) / major_units).ceil() as u64;
        let mut ticks = Vec::with_capacity((last_idx.saturating_sub(first_idx) + 1) as usize);
        for idx in first_idx..=last_idx {
            let unit = idx as f64 * major_units;
            let x = self.unit_to_x(unit);
            let label = (idx % stride == 0).then(|| format.format_major(unit));
            ticks.push(RulerTick { unit, x, label });
        }
        ticks
    }
}

/// Three-state latch for track header buttons (such as Mute, Solo, Record Arm, Lock).
///
/// Two states cover binary toggles (`Off` / `On`). A third state (`Ready`) distinguishes an
/// implicit target — such as a selected track that would receive a take — from a track explicitly
/// latched by hand.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Latch {
    /// Not latched: ordinary subtle appearance.
    #[default]
    Off,
    /// Outlined in the latch colour: implicit target, not explicitly armed.
    Ready,
    /// Filled with the latch colour: explicitly latched.
    On,
}

impl From<bool> for Latch {
    fn from(active: bool) -> Self {
        if active { Self::On } else { Self::Off }
    }
}

/// Maps explicit `armed` state and implicit selection `target` onto a three-state [`Latch`].
pub fn arm_latch(armed: bool, target: bool) -> Latch {
    match (armed, target) {
        (true, _) => Latch::On,
        (false, true) => Latch::Ready,
        (false, false) => Latch::Off,
    }
}

/// Compact toggle button rendering a three-state [`Latch`] (for example `M`, `S`, `R`, or an icon).
#[derive(IntoElement)]
pub struct LatchButton {
    id: ElementId,
    label: SharedString,
    state: Latch,
    tone: Tone,
    on_click: Option<ClickHandler>,
}

impl LatchButton {
    /// A compact latch button displaying `label` (typically one letter such as `"M"`, `"S"`, `"R"`).
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            state: Latch::Off,
            tone: Tone::Accent,
            on_click: None,
        }
    }

    /// Sets the latch state (`Off`, `Ready`, or `On`).
    pub fn state(mut self, state: impl Into<Latch>) -> Self {
        self.state = state.into();
        self
    }

    /// Semantic colour used for the `Ready` outline and `On` fill (e.g. `Warning` for Solo,
    /// `Danger` for Record Arm, `Accent` for Mute/Lock).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

fn latch_solid_color(tone: Tone, theme: &Theme) -> Hsla {
    match tone {
        Tone::Neutral => theme.colors.text_muted,
        Tone::Accent => theme.colors.accent,
        Tone::Success => theme.colors.success,
        Tone::Warning => theme.colors.warning,
        Tone::Danger => theme.colors.danger,
        Tone::Agent => theme.colors.agent,
    }
}

impl RenderOnce for LatchButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let solid = latch_solid_color(self.tone, theme);
        let (_, wash) = self.tone.colors(theme);
        let on_solid =
            if contrast(theme.colors.on_accent, solid) >= contrast(theme.colors.text, solid) {
                theme.colors.on_accent
            } else {
                theme.colors.text
            };

        let (bg, border, fg) = match self.state {
            Latch::Off => (
                theme.colors.sunken,
                theme.colors.border,
                theme.colors.text_muted,
            ),
            Latch::Ready => (wash, solid, solid),
            Latch::On => (solid, solid, on_solid),
        };

        let size_px = (f32::from(theme.density.control_sm) - 2.0).max(18.0);
        let hover_bg = if self.state == Latch::On {
            solid
        } else {
            theme.colors.hover
        };

        div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(size_px))
            .h(px(size_px))
            .rounded(theme.shape.radius_xs)
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_color(fg)
            .text_size(theme.typography.size_xs)
            .font_weight(theme.typography.label_weight)
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .when_some(self.on_click, |el, handler| {
                el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(self.label)
    }
}

/// Horizontal time ruler displaying major ticks, adaptive labels, optional loop range, playhead
/// cap, and click-to-seek with bounded snapping via [`crate::gestures::ruler_snap`].
#[derive(IntoElement)]
pub struct TimelineRuler {
    id: ElementId,
    axis: TimeAxis,
    ticks: Vec<RulerTick>,
    width: Pixels,
    height: Pixels,
    playhead: Option<f64>,
    loop_range: Option<(f64, f64)>,
    snap_step: Option<f64>,
    on_seek: Option<SeekHandler>,
}

impl TimelineRuler {
    /// Builds a ruler across `width` pixels using `axis` and `format` to compute major ticks and
    /// adaptive labels.
    pub fn new<F: TimeFormat + ?Sized>(
        id: impl Into<ElementId>,
        axis: TimeAxis,
        format: &F,
        width: Pixels,
    ) -> Self {
        let ticks = axis.major_ticks(format, width);
        Self {
            id: id.into(),
            axis,
            ticks,
            width,
            height: px(RULER_HEIGHT),
            playhead: None,
            loop_range: None,
            snap_step: None,
            on_seek: None,
        }
    }

    /// Custom ruler height (defaults to [`RULER_HEIGHT`]).
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }

    /// Draws the playhead marker at `unit`.
    pub fn playhead(mut self, unit: f64) -> Self {
        self.playhead = Some(unit);
        self
    }

    /// Draws a highlighted loop bar spanning `start..end` in timeline units.
    pub fn loop_range(mut self, start: f64, end: f64) -> Self {
        if end > start {
            self.loop_range = Some((start, end));
        }
        self
    }

    /// Enables bounded seek snapping to multiples of `step` units on click.
    pub fn snap_step(mut self, step: f64) -> Self {
        if step > 0.0 {
            self.snap_step = Some(step);
        }
        self
    }

    /// Called with the clicked timeline unit (snapped when [`Self::snap_step`] is set).
    pub fn on_seek(mut self, handler: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_seek = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TimelineRuler {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let axis = self.axis;
        let snap_step = self.snap_step;
        let width_f = f32::from(self.width);

        div()
            .id(self.id)
            .relative()
            .w(self.width)
            .h(self.height)
            .overflow_hidden()
            .bg(theme.colors.surface)
            .border_b_1()
            .border_color(theme.colors.separator)
            .font_family(theme.typography.mono.family.clone())
            .cursor_pointer()
            .when_some(self.loop_range, |el, (start, end)| {
                let x0 = f32::from(axis.unit_to_x(start)).max(0.0);
                let x1 = f32::from(axis.unit_to_x(end)).min(width_f);
                el.when(x1 > x0, |el| {
                    el.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px(x0))
                            .w(px(x1 - x0))
                            .h(px(4.0))
                            .bg(theme.colors.accent)
                            .opacity(0.85),
                    )
                })
            })
            .children(self.ticks.into_iter().filter_map(|tick| {
                let x_f = f32::from(tick.x);
                if x_f < -24.0 || x_f > width_f + 24.0 {
                    return None;
                }
                let has_label = tick.label.is_some();
                let tick_h = if has_label { px(10.0) } else { px(5.0) };
                let tick_color = if has_label {
                    theme.colors.border_strong
                } else {
                    theme.colors.border
                };
                Some(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(tick.x)
                        .child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .w(px(1.0))
                                .h(tick_h)
                                .bg(tick_color),
                        )
                        .when_some(tick.label, |el, text| {
                            el.child(
                                div()
                                    .absolute()
                                    .top(px(5.0))
                                    .left(px(4.0))
                                    .text_size(theme.typography.size_xs)
                                    .text_color(theme.colors.text_muted)
                                    .whitespace_nowrap()
                                    .child(text),
                            )
                        }),
                )
            }))
            .when_some(self.playhead, |el, unit| {
                let x_f = f32::from(axis.unit_to_x(unit));
                el.when(x_f >= -6.0 && x_f <= width_f + 6.0, |el| {
                    el.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(x_f - 4.0))
                            .w(px(9.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(
                                div()
                                    .w(px(9.0))
                                    .h(px(8.0))
                                    .rounded_b(theme.shape.radius_xs)
                                    .bg(theme.colors.playhead),
                            )
                            .child(div().w(px(1.5)).flex_1().bg(theme.colors.playhead)),
                    )
                })
            })
            .when_some(self.on_seek, |el, handler| {
                el.on_mouse_down(
                    MouseButton::Left,
                    move |event: &MouseDownEvent, window, cx| {
                        let local_x = event.position.x;
                        let raw = axis.x_to_unit(local_x).max(0.0);
                        let unit = if let Some(step) = snap_step {
                            let nearest = (raw / step).round() * step;
                            ruler_snap(raw, nearest, axis.pixels_per_unit, px(8.0), step * 0.5)
                                .max(0.0)
                        } else {
                            raw
                        };
                        handler(unit, window, cx);
                    },
                )
            })
    }
}

/// Generic track or layer header row for a timeline sidebar.
#[derive(IntoElement)]
pub struct TrackHeader {
    id: ElementId,
    name: SharedString,
    subtitle: Option<SharedString>,
    stripe: Option<Hsla>,
    selected: bool,
    height: Option<Pixels>,
    expanded: Option<bool>,
    controls: Vec<AnyElement>,
    trailing: Vec<AnyElement>,
    body: Option<AnyElement>,
    on_select: Option<ClickHandler>,
    on_toggle_expand: Option<ClickHandler>,
}

impl TrackHeader {
    /// A track header titled `name`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            subtitle: None,
            stripe: None,
            selected: false,
            height: None,
            expanded: None,
            controls: Vec::new(),
            trailing: Vec::new(),
            body: None,
            on_select: None,
            on_toggle_expand: None,
        }
    }

    /// Optional muted caption beneath the track name (e.g. instrument or codec).
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Leading vertical colour stripe (pass a colour from `theme.colors.category` or `series`).
    pub fn stripe(mut self, color: Hsla) -> Self {
        self.stripe = Some(color);
        self
    }

    /// Highlights the row as selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Fixes the minimum row height to match the corresponding lane height.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Adds a disclosure chevron and optional expanded [`Self::body`] (e.g. automation lanes).
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Appends a compact control (such as a [`LatchButton`] for Mute/Solo/Arm/Lock).
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.controls.push(control.into_any_element());
        self
    }

    /// Appends a trailing element (such as a mini meter or menu button).
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing.push(element.into_any_element());
        self
    }

    /// Inline content shown below the header row while [`Self::expanded`] is `true`.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// Called when the track header row is clicked.
    pub fn on_select(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called when the disclosure chevron is clicked.
    pub fn on_toggle_expand(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_expand = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TrackHeader {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let bg = if self.selected {
            theme.colors.selected
        } else {
            theme.colors.surface
        };
        let hover_bg = if self.selected {
            theme.colors.selected
        } else {
            theme.colors.hover
        };
        let expanded = self.expanded.unwrap_or(false);
        let expand_id =
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "expand".into());

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .w_full()
            .bg(bg)
            .border_b_1()
            .border_color(theme.colors.separator)
            .hover(move |style| style.bg(hover_bg))
            .when_some(self.on_select, |el, handler| {
                el.cursor_pointer()
                    .on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.xs)
                    .w_full()
                    .when_some(self.height, |el, h| el.min_h(h))
                    .when(self.height.is_none(), |el| el.min_h(theme.density.row))
                    .pr(theme.spacing.sm)
                    .child(
                        div()
                            .w(px(TRACK_STRIPE_WIDTH))
                            .h_full()
                            .flex_none()
                            .when_some(self.stripe, |el, color| el.bg(color)),
                    )
                    .when(self.expanded.is_some(), |el| {
                        let icon_name = if expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        };
                        el.child(
                            div()
                                .id(expand_id)
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(px(18.0))
                                .h(px(18.0))
                                .rounded(theme.shape.radius_xs)
                                .cursor_pointer()
                                .hover(|style| style.bg(theme.colors.hover))
                                .when_some(self.on_toggle_expand, |el, handler| {
                                    el.on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |event, window, cx| handler(event, window, cx))
                                })
                                .child(
                                    Icon::new(icon_name)
                                        .size(px(11.0))
                                        .color(theme.colors.text_muted),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .py(theme.spacing.xxs)
                            .child(
                                Label::new(self.name)
                                    .size(TextSize::Small)
                                    .color(TextColor::Default)
                                    .truncate(),
                            )
                            .when_some(self.subtitle, |el, sub| {
                                el.child(
                                    Label::new(sub)
                                        .size(TextSize::XSmall)
                                        .color(TextColor::Muted)
                                        .truncate(),
                                )
                            }),
                    )
                    .when(!self.controls.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(theme.spacing.xxs)
                                .flex_none()
                                .children(self.controls),
                        )
                    })
                    .when(!self.trailing.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(theme.spacing.xs)
                                .flex_none()
                                .children(self.trailing),
                        )
                    }),
            )
            .when(expanded, |el| {
                el.when_some(self.body, |el, body| {
                    el.child(
                        div()
                            .pl(theme.spacing.md)
                            .pr(theme.spacing.sm)
                            .pb(theme.spacing.xs)
                            .border_t_1()
                            .border_color(theme.colors.separator)
                            .child(body),
                    )
                })
            })
    }
}

/// Two-column timeline viewport combining a fixed-width track header column with a ruler,
/// lane canvas, vertical playhead hairline, and optional [`BackToPlayhead`] return chip.
#[derive(IntoElement)]
pub struct TimelineViewport {
    header_width: Pixels,
    corner: Option<AnyElement>,
    ruler: Option<AnyElement>,
    headers: Vec<AnyElement>,
    lanes: Option<AnyElement>,
    playhead_x: Option<Pixels>,
    back_to_playhead: Option<BackToPlayhead>,
}

impl Default for TimelineViewport {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelineViewport {
    /// Creates an empty timeline viewport with [`DEFAULT_HEADER_WIDTH`].
    pub fn new() -> Self {
        Self {
            header_width: px(DEFAULT_HEADER_WIDTH),
            corner: None,
            ruler: None,
            headers: Vec::new(),
            lanes: None,
            playhead_x: None,
            back_to_playhead: None,
        }
    }

    /// Sets the track-header column width.
    pub fn header_width(mut self, width: Pixels) -> Self {
        self.header_width = width;
        self
    }

    /// Content placed in the top-left corner above the track headers (e.g. an "+ Add Track" button).
    pub fn corner(mut self, corner: impl IntoElement) -> Self {
        self.corner = Some(corner.into_any_element());
        self
    }

    /// Top ruler element spanning the lane canvas.
    pub fn ruler(mut self, ruler: impl IntoElement) -> Self {
        self.ruler = Some(ruler.into_any_element());
        self
    }

    /// Appends one track header row to the left column.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.headers.push(header.into_any_element());
        self
    }

    /// Appends multiple track header rows to the left column.
    pub fn headers(mut self, headers: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.headers
            .extend(headers.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// Main timeline lanes canvas (clips, waveforms, keyframes, video strips, etc.).
    pub fn lanes(mut self, lanes: impl IntoElement) -> Self {
        self.lanes = Some(lanes.into_any_element());
        self
    }

    /// Draws a full-height vertical playhead hairline at `x` across the lane canvas.
    pub fn playhead_x(mut self, x: Pixels) -> Self {
        self.playhead_x = Some(x);
        self
    }

    /// Places a floating [`BackToPlayhead`] button over the lane canvas (driven by [`crate::Follow`]).
    pub fn back_to_playhead(mut self, button: BackToPlayhead) -> Self {
        self.back_to_playhead = Some(button);
        self
    }
}

impl RenderOnce for TimelineViewport {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let header_w = self.header_width;

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .min_h_0()
            .bg(theme.colors.background)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w_full()
                    .h(px(RULER_HEIGHT))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .w(header_w)
                            .flex_none()
                            .h_full()
                            .px(theme.spacing.sm)
                            .bg(theme.colors.surface)
                            .border_r_1()
                            .border_b_1()
                            .border_color(theme.colors.separator)
                            .when_some(self.corner, |el, corner| el.child(corner)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .when_some(self.ruler, |el, ruler| el.child(ruler)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w(header_w)
                            .flex_none()
                            .min_h_0()
                            .bg(theme.colors.surface)
                            .border_r_1()
                            .border_color(theme.colors.separator)
                            .children(self.headers),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .when_some(self.lanes, |el, lanes| el.child(lanes))
                            .when_some(self.playhead_x, |el, x| {
                                el.when(f32::from(x) >= 0.0, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom_0()
                                            .left(x)
                                            .w(px(1.5))
                                            .bg(theme.colors.playhead),
                                    )
                                })
                            })
                            .when_some(self.back_to_playhead, |el, button| el.child(button)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_every_matches_desktop_thresholds() {
        assert_eq!(label_every(11.9), 16);
        assert_eq!(label_every(12.0), 4);
        assert_eq!(label_every(43.9), 4);
        assert_eq!(label_every(44.0), 1);
    }

    #[test]
    fn arm_latch_distinguishes_armed_target_and_off() {
        assert_eq!(arm_latch(true, false), Latch::On);
        assert_eq!(arm_latch(true, true), Latch::On);
        assert_eq!(arm_latch(false, true), Latch::Ready);
        assert_eq!(arm_latch(false, false), Latch::Off);
        assert_eq!(Latch::from(true), Latch::On);
        assert_eq!(Latch::from(false), Latch::Off);
    }

    #[test]
    fn time_axis_zoom_holds_anchor_and_fraction_roundtrips() {
        let mut axis = TimeAxis::new(48.0);
        axis.scroll_units = 8.0;
        let anchor_x = px(120.0);
        let before = axis.x_to_unit(anchor_x);
        axis.zoom_by(2.0, anchor_x);
        let after = axis.x_to_unit(anchor_x);
        assert!((before - after).abs() < 1e-4);

        let frac = axis.zoom_fraction();
        let mut copy = TimeAxis::default();
        copy.set_zoom_fraction(frac);
        assert!((copy.pixels_per_unit - axis.pixels_per_unit).abs() < 1e-3);
    }

    #[test]
    fn time_axis_scroll_clamps_and_reveals() {
        let mut axis = TimeAxis::new(40.0);
        axis.scroll_by(px(-100.0));
        assert_eq!(axis.scroll_units, 0.0);

        axis.scroll_to_reveal(20.0, px(400.0)); // visible span = 10 units
        let (start, end) = axis.visible_range(px(400.0));
        assert!(20.0 >= start && 20.0 <= end);
    }

    #[test]
    fn bars_beats_timecode_and_seconds_format_positions_and_ticks() {
        let bars = BarsBeats::new(4);
        assert_eq!(bars.format_major(0.0), "1");
        assert_eq!(bars.format_major(4.0), "2");
        assert_eq!(bars.format_position(5.5), "2.2.3");

        let axis = TimeAxis::new(48.0);
        let ticks = axis.major_ticks(&bars, px(400.0));
        assert!(ticks.len() >= 3);
        assert_eq!(ticks[0].label.as_deref(), Some("1"));
        assert_eq!(ticks[1].label.as_deref(), Some("2"));

        let tc = Timecode::new(30.0);
        assert_eq!(tc.format_position(65.5), "00:01:05:15");
        assert_eq!(tc.format_major(65.0), "01:05");

        let secs = Seconds;
        assert_eq!(secs.format_major(12.0), "12s");
        assert_eq!(secs.format_major(90.0), "1:30");
        assert_eq!(secs.format_position(83.4), "1:23.4");
    }
}
