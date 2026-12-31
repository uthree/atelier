//! Plots for sound: waveforms, spectra, heat maps, vectorscopes, vibrating strings and note rolls.
//!
//! Each plot paints into whatever box its parent gives it — wrap it in a sized `div` — and takes
//! its data as plain numbers, so it can draw a live analyser, a captured physical-model frame or
//! a mock-up alike. Colours come from the theme's plot tokens: [`crate::Colors::series`] for
//! curves, [`crate::Colors::heat`] for intensity, [`crate::Colors::grid`] for the grid.
//!
//! To animate a plot, rebuild it with new data each frame, for example from a gpui
//! `with_animation` animator: `|scope, t| scope.samples(signal_at(t))`.

use gpui::{
    App, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Point, RenderOnce, Styled, Window, canvas,
    fill, point, px, size,
};

use crate::theme::{ActiveTheme, Theme, mix};

/// The colour of `value` (0 to 1) on the theme's heat ramp.
pub fn heat_color(theme: &Theme, value: f32) -> Hsla {
    let ramp = theme.colors.heat;
    let scaled = value.clamp(0., 1.) * (ramp.len() - 1) as f32;
    let index = (scaled.floor() as usize).min(ramp.len() - 2);
    mix(ramp[index], ramp[index + 1], scaled - index as f32)
}

/// Grid lines: `rows` horizontal divisions and `columns` vertical ones, the middle ones stronger.
fn paint_grid(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    rows: usize,
    columns: usize,
    grid: Hsla,
    faint: Hsla,
) {
    for row in 1..rows {
        let y = bounds.top() + bounds.size.height * (row as f32 / rows as f32);
        let color = if row * 2 == rows { grid } else { faint };
        window.paint_quad(fill(
            Bounds::new(point(bounds.left(), y), size(bounds.size.width, px(1.))),
            color,
        ));
    }
    for column in 1..columns {
        let x = bounds.left() + bounds.size.width * (column as f32 / columns as f32);
        window.paint_quad(fill(
            Bounds::new(point(x, bounds.top()), size(px(1.), bounds.size.height)),
            faint,
        ));
    }
}

pub(crate) fn polyline(points: &[Point<Pixels>], width: Pixels) -> Option<gpui::Path<Pixels>> {
    let (first, rest) = points.split_first()?;
    let mut builder = PathBuilder::stroke(width);
    builder.move_to(*first);
    for at in rest {
        builder.line_to(*at);
    }
    builder.build().ok()
}

pub(crate) fn area(points: &[Point<Pixels>], baseline: Pixels) -> Option<gpui::Path<Pixels>> {
    let (first, last) = (points.first()?, points.last()?);
    let mut builder = PathBuilder::fill();
    builder.move_to(point(first.x, baseline));
    for at in points {
        builder.line_to(*at);
    }
    builder.line_to(point(last.x, baseline));
    builder.close();
    builder.build().ok()
}

/// Samples from -1 to 1 drawn across the box, centred on its middle line.
#[derive(IntoElement)]
pub struct Waveform {
    samples: Vec<f32>,
    color: Option<Hsla>,
    filled: bool,
    grid: bool,
}

impl Waveform {
    /// A waveform of `samples`.
    pub fn new(samples: Vec<f32>) -> Self {
        Self {
            samples,
            color: None,
            filled: false,
            grid: true,
        }
    }

    /// Replace the samples, keeping the other settings.
    pub fn samples(mut self, samples: Vec<f32>) -> Self {
        self.samples = samples;
        self
    }

    /// Curve colour; defaults to the first series colour.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Shade between the curve and the centre line, as an audio region does.
    pub fn filled(mut self) -> Self {
        self.filled = true;
        self
    }

    /// Hide the grid.
    pub fn no_grid(mut self) -> Self {
        self.grid = false;
        self
    }
}

impl RenderOnce for Waveform {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = self.color.unwrap_or(theme.colors.series[0]);
        let (grid, faint) = (theme.colors.grid, theme.colors.grid_faint);
        let Self {
            samples,
            filled,
            grid: show_grid,
            ..
        } = self;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                if show_grid {
                    paint_grid(window, bounds, 4, 8, grid, faint);
                }
                if samples.len() < 2 {
                    return;
                }
                let middle = bounds.top() + bounds.size.height / 2.;
                let half = bounds.size.height / 2. * 0.92;
                let step = bounds.size.width / (samples.len() - 1) as f32;
                let points: Vec<_> = samples
                    .iter()
                    .enumerate()
                    .map(|(index, sample)| {
                        point(
                            bounds.left() + step * index as f32,
                            middle - half * sample.clamp(-1., 1.),
                        )
                    })
                    .collect();
                if filled && let Some(path) = area(&points, middle) {
                    window.paint_path(path, color.opacity(0.22));
                }
                if let Some(path) = polyline(&points, px(1.5)) {
                    window.paint_path(path, color);
                }
            },
        )
        .size_full()
    }
}

/// How a [`Spectrum`] is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectrumStyle {
    /// Separate bars, one per band: a graphic analyser.
    Bars,
    /// A shaded curve through the bands: an EQ's analyser.
    Curve,
}

/// Band levels from 0 to 1, low to high, with optional peak holds.
#[derive(IntoElement)]
pub struct Spectrum {
    levels: Vec<f32>,
    peaks: Option<Vec<f32>>,
    style: SpectrumStyle,
    color: Option<Hsla>,
    octaves: usize,
}

impl Spectrum {
    /// A spectrum of `levels`.
    pub fn new(levels: Vec<f32>) -> Self {
        Self {
            levels,
            peaks: None,
            style: SpectrumStyle::Bars,
            color: None,
            octaves: 10,
        }
    }

    /// Replace the levels, keeping the other settings.
    pub fn levels(mut self, levels: Vec<f32>) -> Self {
        self.levels = levels;
        self
    }

    /// Peak-hold marks, one per band.
    pub fn peaks(mut self, peaks: Vec<f32>) -> Self {
        self.peaks = Some(peaks);
        self
    }

    /// Bars or curve.
    pub fn style(mut self, style: SpectrumStyle) -> Self {
        self.style = style;
        self
    }

    /// Colour; bars default to the heat ramp by level, curves to the first series colour.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// How many vertical divisions to draw, usually the octaves shown.
    pub fn octaves(mut self, octaves: usize) -> Self {
        self.octaves = octaves;
        self
    }
}

impl RenderOnce for Spectrum {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let Self {
            levels,
            peaks,
            style,
            color,
            octaves,
        } = self;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let colors = &theme.colors;
                paint_grid(window, bounds, 6, octaves, colors.grid, colors.grid_faint);
                let count = levels.len();
                if count == 0 {
                    return;
                }
                let band = bounds.size.width / count as f32;
                let height = |level: f32| bounds.size.height * level.clamp(0., 1.);
                match style {
                    SpectrumStyle::Bars => {
                        let gap = if band > px(4.) { px(1.5) } else { px(0.) };
                        for (index, level) in levels.iter().enumerate() {
                            let x = bounds.left() + band * index as f32;
                            let top = bounds.bottom() - height(*level);
                            let fill_color =
                                color.unwrap_or_else(|| heat_color(&theme, 0.35 + level * 0.65));
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(x + gap / 2., top),
                                        size(band - gap, height(*level)),
                                    ),
                                    fill_color,
                                )
                                .corner_radii(px(1.)),
                            );
                        }
                    }
                    SpectrumStyle::Curve => {
                        let line = color.unwrap_or(colors.series[0]);
                        let points: Vec<_> = levels
                            .iter()
                            .enumerate()
                            .map(|(index, level)| {
                                point(
                                    bounds.left() + band * (index as f32 + 0.5),
                                    bounds.bottom() - height(*level),
                                )
                            })
                            .collect();
                        if let Some(path) = area(&points, bounds.bottom()) {
                            window.paint_path(path, line.opacity(0.18));
                        }
                        if let Some(path) = polyline(&points, px(1.5)) {
                            window.paint_path(path, line);
                        }
                    }
                }
                if let Some(peaks) = &peaks {
                    for (index, peak) in peaks.iter().enumerate().take(count) {
                        let x = bounds.left() + band * index as f32;
                        let y = bounds.bottom() - height(*peak);
                        window.paint_quad(fill(
                            Bounds::new(point(x + px(1.), y), size(band - px(2.), px(1.5))),
                            colors.text.opacity(0.7),
                        ));
                    }
                }
            },
        )
        .size_full()
    }
}

/// A grid of intensities from 0 to 1 on the heat ramp: a spectrogram, a membrane's displacement.
#[derive(IntoElement)]
pub struct Heatmap {
    columns: usize,
    rows: usize,
    values: Vec<f32>,
    circular: bool,
    signed: bool,
}

impl Heatmap {
    /// `values` in row-major order, top row first.
    pub fn new(columns: usize, rows: usize, values: Vec<f32>) -> Self {
        Self {
            columns,
            rows,
            values,
            circular: false,
            signed: false,
        }
    }

    /// Replace the values, keeping the other settings.
    pub fn values(mut self, values: Vec<f32>) -> Self {
        self.values = values;
        self
    }

    /// Mask to the inscribed circle and draw its rim: a drum head.
    pub fn circular(mut self) -> Self {
        self.circular = true;
        self
    }

    /// Values run from -1 to 1: negative in the second series colour, positive in the first,
    /// rest in the background. For displacement, where the sign is the point.
    pub fn signed(mut self) -> Self {
        self.signed = true;
        self
    }
}

impl RenderOnce for Heatmap {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let Self {
            columns,
            rows,
            values,
            circular,
            signed,
        } = self;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                if columns == 0 || rows == 0 {
                    return;
                }
                let side = bounds.size.width.min(bounds.size.height);
                let area = if circular {
                    Bounds::new(
                        point(
                            bounds.left() + (bounds.size.width - side) / 2.,
                            bounds.top() + (bounds.size.height - side) / 2.,
                        ),
                        size(side, side),
                    )
                } else {
                    bounds
                };
                let cell = size(
                    area.size.width / columns as f32,
                    area.size.height / rows as f32,
                );
                let colors = &theme.colors;
                for row in 0..rows {
                    for column in 0..columns {
                        if circular {
                            let x = (column as f32 + 0.5) / columns as f32 * 2. - 1.;
                            let y = (row as f32 + 0.5) / rows as f32 * 2. - 1.;
                            if x * x + y * y > 1. {
                                continue;
                            }
                        }
                        let value = values.get(row * columns + column).copied().unwrap_or(0.);
                        let color = if signed {
                            let tint = if value >= 0. {
                                colors.series[0]
                            } else {
                                colors.series[1]
                            };
                            mix(colors.sunken, tint, value.abs().clamp(0., 1.))
                        } else {
                            heat_color(&theme, value)
                        };
                        let origin = point(
                            area.left() + cell.width * column as f32,
                            area.top() + cell.height * row as f32,
                        );
                        // Half a pixel of overlap hides seams between cells.
                        window.paint_quad(fill(
                            Bounds::new(origin, size(cell.width + px(0.5), cell.height + px(0.5))),
                            color,
                        ));
                    }
                }
                if circular {
                    window.paint_quad(
                        fill(area, gpui::transparent_black())
                            .corner_radii(side / 2.)
                            .border_widths(px(1.5))
                            .border_color(colors.grid),
                    );
                }
            },
        )
        .size_full()
    }
}

/// Stereo samples as points: left on one diagonal, right on the other, mono on the vertical.
#[derive(IntoElement)]
pub struct Vectorscope {
    points: Vec<(f32, f32)>,
}

impl Vectorscope {
    /// A vectorscope of `(left, right)` sample pairs from -1 to 1.
    pub fn new(points: Vec<(f32, f32)>) -> Self {
        Self { points }
    }

    /// Replace the points.
    pub fn points(mut self, points: Vec<(f32, f32)>) -> Self {
        self.points = points;
        self
    }
}

impl RenderOnce for Vectorscope {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (grid, faint, dot) = (
            theme.colors.grid,
            theme.colors.grid_faint,
            theme.colors.series[0],
        );
        let points = self.points;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let side = bounds.size.width.min(bounds.size.height);
                let center = bounds.center();
                let radius = side / 2. * 0.94;
                let ring = Bounds::new(
                    point(center.x - radius, center.y - radius),
                    size(radius * 2., radius * 2.),
                );
                window.paint_quad(
                    fill(ring, gpui::transparent_black())
                        .corner_radii(radius)
                        .border_widths(px(1.))
                        .border_color(grid),
                );
                let diagonal = std::f32::consts::FRAC_1_SQRT_2;
                for (dx, dy) in [
                    (0., 1.),
                    (1., 0.),
                    (diagonal, diagonal),
                    (diagonal, -diagonal),
                ] {
                    if let Some(path) = polyline(
                        &[
                            point(center.x - radius * dx, center.y - radius * dy),
                            point(center.x + radius * dx, center.y + radius * dy),
                        ],
                        px(1.),
                    ) {
                        window.paint_path(path, if dx == 0. { grid } else { faint });
                    }
                }
                // Mid (L+R) is vertical and side (L−R) horizontal, as on a goniometer.
                for (left, right) in &points {
                    let mid = (left + right) * 0.5;
                    let side = (left - right) * 0.5;
                    let at = point(center.x + radius * side, center.y - radius * mid);
                    window.paint_quad(
                        fill(
                            Bounds::new(point(at.x - px(1.), at.y - px(1.)), size(px(2.), px(2.))),
                            dot.opacity(0.55),
                        )
                        .corner_radii(px(1.)),
                    );
                }
            },
        )
        .size_full()
    }
}

/// One vibrating string between two anchors: its displacement now, fading traces of the last
/// few frames, and where it is being bowed, plucked or struck.
#[derive(IntoElement)]
pub struct StringLane {
    points: Vec<f32>,
    trails: Vec<Vec<f32>>,
    contact: Option<f32>,
    color: Option<Hsla>,
    active: bool,
}

impl StringLane {
    /// A string whose displacement along its length is `points`, each from -1 to 1.
    pub fn new(points: Vec<f32>) -> Self {
        Self {
            points,
            trails: Vec::new(),
            contact: None,
            color: None,
            active: true,
        }
    }

    /// Replace the displacement.
    pub fn points(mut self, points: Vec<f32>) -> Self {
        self.points = points;
        self
    }

    /// Earlier frames, oldest first, drawn fading behind the current one.
    pub fn trails(mut self, trails: Vec<Vec<f32>>) -> Self {
        self.trails = trails;
        self
    }

    /// Excitation position from 0 (nut) to 1 (bridge).
    pub fn contact(mut self, contact: f32) -> Self {
        self.contact = Some(contact.clamp(0., 1.));
        self
    }

    /// The voice colour.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// A released or silent string, drawn at rest strength.
    pub fn inactive(mut self) -> Self {
        self.active = false;
        self
    }
}

impl RenderOnce for StringLane {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = self.color.unwrap_or(theme.colors.series[0]);
        let (rest, anchor, contact_ring) = (
            theme.colors.grid,
            theme.colors.text_faint,
            theme.colors.text,
        );
        let Self {
            points,
            trails,
            contact,
            active,
            ..
        } = self;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let inset = px(10.);
                let left = bounds.left() + inset;
                let width = bounds.size.width - inset * 2.;
                let middle = bounds.top() + bounds.size.height / 2.;
                let half = bounds.size.height / 2. * 0.8;
                let curve = |values: &[f32]| -> Vec<Point<Pixels>> {
                    let last = values.len().saturating_sub(1).max(1) as f32;
                    values
                        .iter()
                        .enumerate()
                        .map(|(index, value)| {
                            point(
                                left + width * (index as f32 / last),
                                middle - half * value.clamp(-1., 1.),
                            )
                        })
                        .collect()
                };
                if let Some(path) =
                    polyline(&[point(left, middle), point(left + width, middle)], px(1.))
                {
                    window.paint_path(path, rest);
                }
                for end in [left, left + width] {
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(end - px(1.5), middle - px(8.)),
                                size(px(3.), px(16.)),
                            ),
                            anchor,
                        )
                        .corner_radii(px(1.5)),
                    );
                }
                let count = trails.len();
                for (age, trail) in trails.iter().enumerate() {
                    let strength = (age + 1) as f32 / (count + 1) as f32 * 0.35;
                    if let Some(path) = polyline(&curve(trail), px(1.)) {
                        window.paint_path(path, color.opacity(strength));
                    }
                }
                let now = curve(&points);
                let strength = if active { 1. } else { 0.35 };
                if let Some(path) = polyline(&now, px(2.)) {
                    window.paint_path(path, color.opacity(strength));
                }
                if let (Some(contact), true) = (contact, active) {
                    let x = left + width * contact;
                    let index =
                        ((points.len().saturating_sub(1)) as f32 * contact).round() as usize;
                    let y = now.get(index).map(|at| at.y).unwrap_or(middle);
                    let radius = px(5.);
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(x - radius, y - radius),
                                size(radius * 2., radius * 2.),
                            ),
                            color,
                        )
                        .corner_radii(radius)
                        .border_widths(px(1.5))
                        .border_color(contact_ring),
                    );
                }
            },
        )
        .size_full()
    }
}

/// A clip's loudness as a row of bars, played part in colour and the rest faint: the scrubber
/// of a preview player.
#[derive(IntoElement)]
pub struct PeakBars {
    peaks: Vec<f32>,
    progress: f32,
    color: Option<Hsla>,
}

impl PeakBars {
    /// Bars for `peaks`, each from 0 to 1.
    pub fn new(peaks: Vec<f32>) -> Self {
        Self {
            peaks,
            progress: 0.,
            color: None,
        }
    }

    /// How much has played, from 0 to 1.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress.clamp(0., 1.);
        self
    }

    /// Colour of the played part; defaults to the accent.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for PeakBars {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let played = self.color.unwrap_or(theme.colors.accent);
        let rest = theme.colors.text_faint.opacity(0.45);
        let Self {
            peaks, progress, ..
        } = self;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let count = peaks.len();
                if count == 0 {
                    return;
                }
                let band = bounds.size.width / count as f32;
                let bar = (band * 0.6).max(px(1.));
                let middle = bounds.top() + bounds.size.height / 2.;
                for (index, peak) in peaks.iter().enumerate() {
                    let height = (bounds.size.height * peak.clamp(0.04, 1.)).max(px(2.));
                    let x = bounds.left() + band * index as f32 + (band - bar) / 2.;
                    let color = if (index as f32 + 0.5) / count as f32 <= progress {
                        played
                    } else {
                        rest
                    };
                    window.paint_quad(
                        fill(
                            Bounds::new(point(x, middle - height / 2.), size(bar, height)),
                            color,
                        )
                        .corner_radii(bar / 2.),
                    );
                }
            },
        )
        .size_full()
    }
}

/// One note of a [`NoteRoll`]: its MIDI pitch, where it starts and how long it lasts (in any
/// unit, beats or ticks, as long as every note uses the same), and the part it belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RollNote {
    /// MIDI pitch, 60 being middle C.
    pub pitch: u8,
    /// Where the note starts.
    pub start: f32,
    /// How long it lasts.
    pub length: f32,
    /// The part, track or voice: notes of one part share a categorical colour.
    pub part: usize,
}

impl RollNote {
    /// A note of the first part.
    pub fn new(pitch: u8, start: f32, length: f32) -> Self {
        Self {
            pitch,
            start,
            length,
            part: 0,
        }
    }

    /// The part it belongs to.
    pub fn part(mut self, part: usize) -> Self {
        self.part = part;
        self
    }
}

/// A clip's notes at a glance, as a piano roll draws them: time across, pitch up, one bar per
/// note in its part's [`Theme::categorical`] colour. It fits the pitch range to the notes, a
/// semitone of air above and below, and the time to the last note's end, so a MIDI attachment
/// or a generated phrase can be previewed without an editor.
#[derive(IntoElement)]
pub struct NoteRoll {
    notes: Vec<RollNote>,
    progress: Option<f32>,
    colors: Option<Vec<Hsla>>,
}

impl NoteRoll {
    /// A roll of `notes`.
    pub fn new(notes: Vec<RollNote>) -> Self {
        Self {
            notes,
            progress: None,
            colors: None,
        }
    }

    /// A playhead, from 0 to 1 of the clip.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = Some(progress.clamp(0., 1.));
        self
    }

    /// The parts' colours, in place of the categorical ones: for example the tracks' own.
    pub fn colors(mut self, colors: Vec<Hsla>) -> Self {
        self.colors = Some(colors);
        self
    }
}

impl RenderOnce for NoteRoll {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let parts = self
            .notes
            .iter()
            .map(|note| note.part)
            .max()
            .map_or(0, |p| p + 1);
        let colors: Vec<Hsla> = (0..parts)
            .map(|part| {
                self.colors
                    .as_ref()
                    .and_then(|colors| colors.get(part).copied())
                    .unwrap_or_else(|| theme.categorical(part))
            })
            .collect();
        let faint = theme.colors.grid_faint;
        let playhead = theme.colors.playhead;
        let Self {
            notes, progress, ..
        } = self;
        canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let (Some(low), Some(high)) = (
                    notes.iter().map(|note| note.pitch).min(),
                    notes.iter().map(|note| note.pitch).max(),
                ) else {
                    return;
                };
                let (low, high) = (low.saturating_sub(1), high.saturating_add(1));
                let rows = f32::from(high - low) + 1.;
                let end = notes
                    .iter()
                    .map(|note| note.start + note.length)
                    .fold(0., f32::max)
                    .max(f32::EPSILON);
                let row = bounds.size.height / rows;
                // A faint line at every C, the roll's octave marks.
                for pitch in low..=high {
                    if pitch % 12 == 0 {
                        let y = bounds.top() + row * f32::from(high - pitch) + row;
                        window.paint_quad(fill(
                            Bounds::new(point(bounds.left(), y), size(bounds.size.width, px(1.))),
                            faint,
                        ));
                    }
                }
                let radius = (row * 0.3).min(px(2.));
                for note in &notes {
                    let x = bounds.left() + bounds.size.width * (note.start / end);
                    let width = (bounds.size.width * (note.length / end)).max(px(2.));
                    let y = bounds.top() + row * f32::from(high - note.pitch);
                    // A hair of space between neighbours keeps repeated notes apart.
                    let gap = if width > px(4.) { px(1.) } else { px(0.) };
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(x, y + row * 0.1),
                                size(width - gap, (row * 0.8).max(px(1.))),
                            ),
                            colors[note.part],
                        )
                        .corner_radii(radius),
                    );
                }
                if let Some(progress) = progress {
                    let x = bounds.left() + bounds.size.width * progress;
                    window.paint_quad(fill(
                        Bounds::new(point(x, bounds.top()), size(px(1.), bounds.size.height)),
                        playhead,
                    ));
                }
            },
        )
        .size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, Direction};

    #[test]
    fn heat_ramp_hits_its_ends() {
        let theme = Theme::new(Direction::Glass, Appearance::Dark);
        assert_eq!(heat_color(&theme, 0.), theme.colors.heat[0]);
        assert_eq!(heat_color(&theme, 1.), theme.colors.heat[4]);
        assert_eq!(heat_color(&theme, 2.), theme.colors.heat[4], "clamped");
    }
}

/// The names of the twelve pitch classes, from C.
pub const PITCH_CLASSES: [&str; 12] = [
    "C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B",
];

/// Which of the twelve notes are sounding, octaves folded together, as a clock face: C at twelve
/// o'clock and rising clockwise, with time running outwards in rings, the oldest at the hub and
/// the newest on the rim. A chord is a shape on the face whatever its voicing, and a held one is
/// a spoke.
///
/// ```ignore
/// div().size(px(220.)).child(ChromaWheel::new(history.iter().copied()).loudest(Some(7)))
/// ```
///
/// Each ring is twelve levels from 0 to 1 on the heat ramp, C first.
#[derive(IntoElement)]
pub struct ChromaWheel {
    rings: Vec<[f32; 12]>,
    loudest: Option<usize>,
    fifths: bool,
}

impl ChromaWheel {
    /// A wheel of `rings`, oldest first.
    pub fn new(rings: impl IntoIterator<Item = [f32; 12]>) -> Self {
        Self {
            rings: rings.into_iter().collect(),
            loudest: None,
            fifths: false,
        }
    }

    /// Pick out the name of this pitch class (0 = C), the one sounding loudest now.
    pub fn loudest(mut self, class: Option<usize>) -> Self {
        self.loudest = class.map(|class| class % 12);
        self
    }

    /// Go round in fifths (C, G, D …) rather than semitones: a key is then half the face and a
    /// chord's notes sit together.
    pub fn fifths(mut self, fifths: bool) -> Self {
        self.fifths = fifths;
        self
    }
}

/// Where on the face, counted clockwise from twelve o'clock, pitch class `class` (0 = C) sits.
pub fn chroma_position(class: usize, fifths: bool) -> usize {
    if fifths { class * 7 % 12 } else { class % 12 }
}

/// The angle of the spoke at clock position `position`, in radians clockwise from twelve o'clock
/// with y pointing down.
fn chroma_angle(position: f32) -> f32 {
    position / 12. * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2
}

/// The outline of one cell: the twelfth at `position` between radii `inner` and `outer`, a
/// little narrower than a twelfth so neighbouring classes stay apart.
fn chroma_cell(
    centre: Point<Pixels>,
    inner: f32,
    outer: f32,
    position: usize,
) -> Vec<Point<Pixels>> {
    const STEPS: usize = 6;
    let half = std::f32::consts::PI / 12. * 0.9;
    let middle = chroma_angle(position as f32);
    let at = move |radius: f32, angle: f32| {
        point(
            centre.x + px(radius * angle.cos()),
            centre.y + px(radius * angle.sin()),
        )
    };
    let arc = move |radius: f32| {
        (0..=STEPS)
            .map(move |step| middle - half + 2. * half * step as f32 / STEPS as f32)
            .map(move |angle| at(radius, angle))
    };
    arc(outer)
        .chain(arc(inner).collect::<Vec<_>>().into_iter().rev())
        .collect()
}

fn fill_polygon(window: &mut Window, points: &[Point<Pixels>], color: Hsla) {
    let Some((first, rest)) = points.split_first() else {
        return;
    };
    let mut path = PathBuilder::fill();
    path.move_to(*first);
    for at in rest {
        path.line_to(*at);
    }
    path.close();
    if let Ok(built) = path.build() {
        window.paint_path(built, color);
    }
}

impl RenderOnce for ChromaWheel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        const LABEL_MARGIN: f32 = 18.;
        const HUB: f32 = 0.22;
        let theme = cx.theme().clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let centre = bounds.center();
                let radius = (f32::from(bounds.size.width.min(bounds.size.height)) / 2.
                    - LABEL_MARGIN)
                    .max(8.);
                let hub = radius * HUB;
                // Faint spokes and rim, so an empty face still reads as a clock.
                let rings = if self.rings.is_empty() {
                    vec![[0.; 12]]
                } else {
                    self.rings
                };
                let step = (radius - hub) / rings.len() as f32;
                for (ring, levels) in rings.iter().enumerate() {
                    let inner = hub + step * ring as f32;
                    // A hair of gap between rings, so the history reads as steps of time.
                    let outer = inner + (step - 0.6).max(step * 0.5);
                    for (class, &level) in levels.iter().enumerate() {
                        fill_polygon(
                            window,
                            &chroma_cell(centre, inner, outer, chroma_position(class, self.fifths)),
                            heat_color(&theme, level),
                        );
                    }
                }
                let size = theme.typography.size_xs;
                for (class, name) in PITCH_CLASSES.iter().enumerate() {
                    let angle = chroma_angle(chroma_position(class, self.fifths) as f32);
                    let at = point(
                        centre.x + px((radius + LABEL_MARGIN * 0.55) * angle.cos()),
                        centre.y + px((radius + LABEL_MARGIN * 0.55) * angle.sin()),
                    );
                    let color = if self.loudest == Some(class) {
                        theme.colors.text
                    } else {
                        theme.colors.text_faint
                    };
                    let text: gpui::SharedString = (*name).into();
                    let run = gpui::TextRun {
                        len: text.len(),
                        font: theme.typography.ui.clone(),
                        color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let line = window.text_system().shape_line(text, size, &[run], None);
                    let height = size * 1.3;
                    line.paint(
                        point(at.x - line.width / 2., at.y - height / 2.),
                        height,
                        gpui::TextAlign::Left,
                        None,
                        window,
                        cx,
                    )
                    .ok();
                }
            },
        )
        .size_full()
    }
}

/// The columns a [`Spectrogram`] draws: band levels from 0 to 1, lowest band first, one column
/// per analysis frame, the newest last. It keeps at most `columns` of them and is cheap to
/// clone, so a view can hold it and hand a clone to the element each frame.
#[derive(Clone)]
pub struct SpectrogramHistory {
    inner: std::rc::Rc<std::cell::RefCell<HistoryInner>>,
}

struct HistoryInner {
    rows: usize,
    columns: usize,
    cells: std::collections::VecDeque<Vec<f32>>,
    version: u64,
}

impl SpectrogramHistory {
    /// An empty history of `rows` bands and room for `columns` frames.
    pub fn new(rows: usize, columns: usize) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(HistoryInner {
                rows: rows.max(1),
                columns: columns.max(1),
                cells: Default::default(),
                version: 0,
            })),
        }
    }

    /// Add the newest frame's band levels, lowest band first. Missing bands are silent and
    /// extra ones are dropped; the oldest frame goes once there are `columns`.
    pub fn push_column(&self, levels: &[f32]) {
        let mut inner = self.inner.borrow_mut();
        let rows = inner.rows;
        let column = (0..rows)
            .map(|row| levels.get(row).copied().unwrap_or(0.).clamp(0., 1.))
            .collect();
        if inner.cells.len() == inner.columns {
            inner.cells.pop_front();
        }
        inner.cells.push_back(column);
        inner.version += 1;
    }

    /// Forget every frame.
    pub fn clear(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.cells.clear();
        inner.version += 1;
    }

    /// How many frames it holds.
    pub fn len(&self) -> usize {
        self.inner.borrow().cells.len()
    }

    /// Whether it holds no frames.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The level at `column` (0 = the left edge of the picture) and `row` (0 = the top, the
    /// highest band), as the picture draws it: frames fill in from the right.
    pub fn level(&self, column: usize, row: usize) -> f32 {
        let inner = self.inner.borrow();
        let empty = inner.columns - inner.cells.len();
        if column < empty || row >= inner.rows {
            return 0.;
        }
        inner.cells[column - empty][inner.rows - 1 - row]
    }
}

/// A scrolling picture of a spectrum over time: one column per frame of a
/// [`SpectrogramHistory`], the newest on the right, high bands on top, coloured on the heat
/// ramp. It is painted as one image, rebuilt only when the history or the theme changes, so a
/// few hundred bands by a few hundred frames stays cheap.
#[derive(IntoElement)]
pub struct Spectrogram {
    id: gpui::ElementId,
    history: SpectrogramHistory,
}

impl Spectrogram {
    /// A picture of `history`.
    pub fn new(id: impl Into<gpui::ElementId>, history: &SpectrogramHistory) -> Self {
        Self {
            id: id.into(),
            history: history.clone(),
        }
    }
}

/// The picture a [`Spectrogram`] last built and what it was built from.
struct SpectrogramPicture {
    version: u64,
    ramp: Vec<Hsla>,
    image: Option<std::sync::Arc<gpui::RenderImage>>,
}

impl RenderOnce for Spectrogram {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let picture = window.use_keyed_state(self.id.clone(), cx, |_, _| SpectrogramPicture {
            version: u64::MAX,
            ramp: Vec::new(),
            image: None,
        });
        let version = self.history.inner.borrow().version;
        let ramp = theme.colors.heat.to_vec();
        let stale = {
            let picture = picture.read(cx);
            picture.version != version || picture.ramp != ramp
        };
        if stale {
            let (rows, columns) = {
                let inner = self.history.inner.borrow();
                (inner.rows, inner.columns)
            };
            let mut bytes = Vec::with_capacity(rows * columns * 4);
            for row in 0..rows {
                for column in 0..columns {
                    let gpui::Rgba { r, g, b, a } =
                        heat_color(&theme, self.history.level(column, row)).into();
                    let byte = |channel: f32| (channel.clamp(0., 1.) * 255.).round() as u8;
                    // RenderImage keeps RGBA storage but uploads it as BGRA.
                    bytes.extend([byte(b), byte(g), byte(r), byte(a)]);
                }
            }
            let image =
                image::RgbaImage::from_raw(columns as u32, rows as u32, bytes).map(|pixels| {
                    std::sync::Arc::new(gpui::RenderImage::new(vec![image::Frame::new(pixels)]))
                });
            let old = picture.update(cx, |picture, _| {
                picture.version = version;
                picture.ramp = ramp;
                std::mem::replace(&mut picture.image, image)
            });
            if let Some(old) = old {
                window.drop_image(old).ok();
            }
        }
        let image = picture.read(cx).image.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if let Some(image) = image {
                    window
                        .paint_image(bounds, bounds, Default::default(), image, 0, false)
                        .ok();
                }
            },
        )
        .size_full()
    }
}

#[cfg(test)]
mod spectrogram_tests {
    use super::*;

    #[test]
    fn the_newest_column_is_on_the_right_and_high_bands_on_top() {
        let history = SpectrogramHistory::new(3, 4);
        history.push_column(&[0.1, 0.2, 0.3]);
        history.push_column(&[0.4, 0.5, 0.6]);
        assert_eq!(history.level(0, 0), 0.);
        assert_eq!(history.level(3, 0), 0.6);
        assert_eq!(history.level(3, 2), 0.4);
        assert_eq!(history.level(2, 0), 0.3);
        for _ in 0..5 {
            history.push_column(&[1.]);
        }
        assert_eq!(history.len(), 4);
        assert_eq!(history.level(0, 2), 1.);
        assert_eq!(history.level(0, 0), 0.);
    }

    #[test]
    fn fifths_put_a_key_on_half_the_face() {
        assert_eq!(chroma_position(7, true), 1);
        assert_eq!(chroma_position(2, true), 2);
        assert_eq!(chroma_position(7, false), 7);
    }
}
