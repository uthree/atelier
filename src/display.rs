//! Read-only marks: badges, keyboard hints, avatars, progress, meters and activity indicators.

use std::time::Duration;

use gpui::{
    App, Bounds, ClickEvent, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Transformation, Window,
    canvas, div, fill, linear_color_stop, linear_gradient, percentage, point,
    prelude::FluentBuilder, px, size, svg,
};

use crate::icon::{Icon, IconName, IconSource};
use crate::motion::looping;
use crate::strings::ActiveStrings;
use crate::theme::{ActiveTheme, Theme};

/// The meaning of a badge or notice. Keep most badges [`Tone::Neutral`]: a row of coloured
/// badges is usually a missing hierarchy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// No particular meaning.
    #[default]
    Neutral,
    /// The accent.
    Accent,
    /// Something succeeded.
    Success,
    /// Something deserves attention.
    Warning,
    /// Something failed.
    Danger,
    /// The AI did this.
    Agent,
}

impl Tone {
    /// Foreground and wash colours under `theme`.
    pub fn colors(self, theme: &Theme) -> (Hsla, Hsla) {
        let colors = &theme.colors;
        match self {
            Self::Neutral => (colors.text_muted, colors.hover),
            Self::Accent => (colors.accent_text, colors.accent_wash),
            Self::Success => (colors.success, colors.success_wash),
            Self::Warning => (colors.warning, colors.warning_wash),
            Self::Danger => (colors.danger, colors.danger_wash),
            Self::Agent => (colors.agent, colors.agent_wash),
        }
    }
}

/// A short state, count or classification.
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    tone: Tone,
    icon: Option<IconName>,
    dot: bool,
}

impl Badge {
    /// A neutral badge.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::Neutral,
            icon: None,
            dot: false,
        }
    }

    /// What the badge means.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Leading icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Leading status dot.
    pub fn dot(mut self) -> Self {
        self.dot = true;
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (foreground, wash) = self.tone.colors(theme);
        let height = theme.typography.size_xs + theme.spacing.sm;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.spacing.xs)
            .h(height)
            .px(theme.spacing.sm - theme.spacing.xxs)
            .rounded(if theme.shape.capsule_controls {
                height / 2.
            } else {
                theme.shape.radius_xs
            })
            .bg(wash)
            .text_size(theme.typography.size_xs)
            .font_weight(theme.typography.label_weight)
            .text_color(foreground)
            .children(self.dot.then(|| StatusDot::new(foreground).size(px(6.))))
            .children(self.icon.map(|icon| {
                Icon::new(icon)
                    .size(theme.typography.size_xs)
                    .color(foreground)
            }))
            .child(self.label)
    }
}

/// A keyboard key, for shortcut hints.
#[derive(IntoElement)]
pub struct Kbd {
    keys: SharedString,
}

impl Kbd {
    /// Keys already formatted for the platform, for example "⌘K" or "Ctrl+K".
    pub fn new(keys: impl Into<SharedString>) -> Self {
        Self { keys: keys.into() }
    }
}

impl RenderOnce for Kbd {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex_none()
            .flex()
            .items_center()
            .h(theme.typography.size_xs + theme.spacing.sm)
            .px(theme.spacing.xs)
            .rounded(theme.shape.radius_xs)
            .border_1()
            .border_color(theme.colors.border_strong)
            .bg(theme.colors.elevated)
            .font(theme.typography.mono.clone())
            .text_size(theme.typography.size_xs)
            .text_color(theme.colors.text_muted)
            .child(self.keys)
    }
}

/// Who an avatar stands for.
#[derive(Clone, Debug, PartialEq)]
pub enum AvatarKind {
    /// A person, shown by initials.
    Person(SharedString),
    /// The AI agent, shown on its gradient.
    Agent,
    /// The AI agent, shown by the mark of the provider whose model is answering — usually a
    /// [`crate::ProviderLogo`]. Prefer it to [`AvatarKind::Agent`] wherever the model is known:
    /// the mark says whose model is talking, which the gradient cannot.
    Logo(IconSource),
}

/// A round identity mark.
#[derive(IntoElement)]
pub struct Avatar {
    kind: AvatarKind,
    size: Pixels,
}

impl Avatar {
    /// A person's avatar from their initials.
    pub fn person(initials: impl Into<SharedString>) -> Self {
        Self {
            kind: AvatarKind::Person(initials.into()),
            size: px(24.),
        }
    }

    /// The agent's avatar.
    pub fn agent() -> Self {
        Self {
            kind: AvatarKind::Agent,
            size: px(24.),
        }
    }

    /// The agent shown by its provider's mark, drawn bare in the text colour.
    pub fn logo(logo: impl Into<IconSource>) -> Self {
        Self {
            kind: AvatarKind::Logo(logo.into()),
            size: px(24.),
        }
    }

    /// Diameter.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let base = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(self.size)
            .rounded(self.size / 2.);
        match self.kind {
            AvatarKind::Person(initials) => base
                .bg(theme.colors.elevated)
                .border_1()
                .border_color(theme.colors.border_strong)
                .text_size(self.size * 0.42)
                .font_weight(theme.typography.label_weight)
                .text_color(theme.colors.text_muted)
                .child(initials),
            AvatarKind::Agent => {
                let [from, _, to] = theme.colors.agent_gradient;
                base.bg(linear_gradient(
                    135.,
                    linear_color_stop(from, 0.),
                    linear_color_stop(to, 1.),
                ))
                .child(
                    Icon::new(IconName::Sparkles)
                        .size(self.size * 0.56)
                        .color(gpui::white()),
                )
            }
            // No disc: a provider's mark is its own shape, and a ring around it reads as a
            // second logo.
            AvatarKind::Logo(logo) => base.child(
                Icon::new(logo)
                    .size(self.size * 0.86)
                    .color(theme.colors.text),
            ),
        }
    }
}

/// A one-pixel rule. Draw it on the boundary's owner only, never on both neighbours.
#[derive(IntoElement)]
pub struct Divider {
    vertical: bool,
    full: bool,
}

impl Divider {
    /// A horizontal rule.
    pub fn horizontal() -> Self {
        Self {
            vertical: false,
            full: false,
        }
    }

    /// A vertical rule, for toolbars.
    pub fn vertical() -> Self {
        Self {
            vertical: true,
            full: false,
        }
    }

    /// Span the parent instead of one control height, for separating whole regions.
    pub fn full(mut self) -> Self {
        self.full = true;
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = theme.colors.separator;
        if self.vertical {
            div()
                .flex_none()
                .w(px(1.))
                .when_else(
                    self.full,
                    |rule| rule.h_full(),
                    |rule| rule.h(theme.density.control_sm),
                )
                .bg(color)
        } else {
            div().flex_none().h(px(1.)).w_full().bg(color)
        }
    }
}

/// A level meter: green to yellow to red, with a peak hold line and a clip light.
///
/// Levels are positions from 0 to 1 on the meter's own scale. Signal in dBFS goes through
/// [`LevelMeter::position`] (or [`LevelMeter::db`]), whose scale gives the working range room:
/// green up to −6 dB, yellow up to full scale, red only over it, down to a floor of −60 dB.
///
/// A vertical meter fills the height its parent gives it, stretched or not; a horizontal one
/// the width.
#[derive(IntoElement)]
pub struct LevelMeter {
    level: f32,
    peak: Option<f32>,
    clipped: bool,
    vertical: bool,
    thickness: Pixels,
}

/// The quietest level a meter shows, in dBFS; anything at or below it is an empty meter.
pub const METER_FLOOR_DB: f32 = -60.;

/// Points on the meter's dB scale: (dBFS, position). Straight between them.
const METER_SCALE: [(f32, f32); 4] = [(METER_FLOOR_DB, 0.), (-6., 0.7), (0., 0.9), (6., 1.)];

impl LevelMeter {
    /// A meter showing `level`, from 0 (silence) to 1 (full scale), on the display's own curve.
    pub fn new(level: f32) -> Self {
        Self {
            level: level.clamp(0., 1.),
            peak: None,
            clipped: false,
            vertical: true,
            thickness: px(6.),
        }
    }

    /// A meter showing a level in dBFS, on the scale of [`LevelMeter::position`].
    pub fn db(db: f32) -> Self {
        Self::new(Self::position(db))
    }

    /// Where `db` (dBFS) sits on a meter: 0 at the floor of −60 dB and below (and for −∞ or
    /// NaN), 0.7 at −6 dB where green turns yellow, 0.9 at full scale where yellow turns red,
    /// 1 at +6 dB.
    pub fn position(db: f32) -> f32 {
        if db.is_nan() || db <= METER_FLOOR_DB {
            return 0.;
        }
        let db = db.min(METER_SCALE[3].0);
        METER_SCALE
            .windows(2)
            .find(|pair| db <= pair[1].0)
            .map_or(1., |pair| {
                let ((low_db, low), (high_db, high)) = (pair[0], pair[1]);
                low + (db - low_db) / (high_db - low_db) * (high - low)
            })
    }

    /// Change the level, keeping the other settings.
    pub fn level(mut self, level: f32) -> Self {
        self.level = level.clamp(0., 1.);
        self
    }

    /// Peak hold position.
    pub fn peak(mut self, peak: f32) -> Self {
        self.peak = Some(peak.clamp(0., 1.));
        self
    }

    /// Peak hold in dBFS.
    pub fn peak_db(self, db: f32) -> Self {
        self.peak(Self::position(db))
    }

    /// Light the clip light at the hot end: the signal went over since the person last
    /// cleared it. The latch is the application's, as an engine's clip flag is; put it out when
    /// they click the meter or its strip, never on a timer, so a clip heard once is not missed.
    pub fn clipped(mut self, clipped: bool) -> Self {
        self.clipped = clipped;
        self
    }

    /// Lie horizontally.
    pub fn horizontal(mut self) -> Self {
        self.vertical = false;
        self
    }

    /// Width of a vertical meter, height of a horizontal one.
    pub fn thickness(mut self, thickness: Pixels) -> Self {
        self.thickness = thickness;
        self
    }
}

/// Where the meter turns from safe to hot, and from hot to clipping.
const METER_ZONES: [f32; 2] = [0.7, 0.9];

/// How long the clip light is along the meter.
const CLIP_LIGHT: Pixels = px(3.);

impl RenderOnce for LevelMeter {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let track = theme.colors.sunken;
        let colors = theme.colors.meter;
        let peak_color = theme.colors.text;
        let clip_color = theme.colors.danger;
        let (level, peak, clipped, vertical) = (self.level, self.peak, self.clipped, self.vertical);
        let element = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                window.paint_quad(fill(bounds, track).corner_radii(px(2.)));
                let length = if vertical {
                    bounds.size.height
                } else {
                    bounds.size.width
                };
                // Each zone keeps its own colour up to the level, so colour marks the zone.
                let span = |from: f32, to: f32| -> Bounds<Pixels> {
                    if vertical {
                        Bounds::new(
                            point(bounds.left(), bounds.bottom() - length * to),
                            size(bounds.size.width, length * (to - from)),
                        )
                    } else {
                        Bounds::new(
                            point(bounds.left() + length * from, bounds.top()),
                            size(length * (to - from), bounds.size.height),
                        )
                    }
                };
                let edges = [0., METER_ZONES[0], METER_ZONES[1], 1.];
                for (zone, color) in colors.iter().enumerate() {
                    let (from, to) = (edges[zone], edges[zone + 1].min(level));
                    if to > from {
                        window.paint_quad(fill(span(from, to), *color));
                    }
                }
                if let Some(peak) = peak.filter(|peak| *peak > 0.001) {
                    let at = (peak - 0.012).max(0.);
                    window.paint_quad(fill(span(at, at + 0.012), peak_color));
                }
                // At the end the signal grows towards, where a console's own light sits.
                if clipped && length > px(0.) {
                    let light = (CLIP_LIGHT / length).min(1.);
                    window.paint_quad(fill(span(1. - light, 1.), clip_color));
                }
            },
        )
        // Pinned to all four sides of its frame, so it takes the frame's size however that was
        // arrived at: a stretched row has a height to fill, but none a percentage can resolve.
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .right_0();
        let frame = div().relative().flex_none().child(element);
        if vertical {
            frame.w(self.thickness).h_full().min_h(px(16.))
        } else {
            frame.h(self.thickness).w_full().min_w(px(16.))
        }
    }
}

#[cfg(test)]
mod meter_tests {
    use super::LevelMeter;

    #[test]
    fn the_scale_keeps_its_zones_on_round_numbers() {
        assert_eq!(LevelMeter::position(f32::NEG_INFINITY), 0.);
        assert_eq!(LevelMeter::position(f32::NAN), 0.);
        assert_eq!(LevelMeter::position(-80.), 0.);
        assert!((LevelMeter::position(-6.) - 0.7).abs() < 1e-6);
        assert!((LevelMeter::position(0.) - 0.9).abs() < 1e-6);
        assert!((LevelMeter::position(3.) - 0.95).abs() < 1e-6);
        assert_eq!(LevelMeter::position(12.), 1.);
        assert!(LevelMeter::position(-33.) > 0.3 && LevelMeter::position(-33.) < 0.4);
    }
}

/// An indeterminate activity indicator. Show it only while something is really waiting.
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: Pixels,
    color: Option<Hsla>,
}

impl Spinner {
    /// A spinner; `id` keeps its animation stable across frames.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: px(14.),
            color: None,
        }
    }

    /// Edge length.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    /// Colour; defaults to the agent colour, since most waiting is waiting for the model.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Spinner {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spinner = svg()
            .path(IconName::Spinner.path())
            .size(self.size)
            .flex_none()
            .text_color(self.color.unwrap_or(cx.theme().colors.agent));
        looping(
            spinner,
            self.id,
            Duration::from_millis(900),
            0.,
            cx,
            |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
        )
    }
}

/// A small coloured dot. Pair it with a word or a mark: colour alone is not a state.
#[derive(IntoElement)]
pub struct StatusDot {
    color: Hsla,
    size: Pixels,
}

impl StatusDot {
    /// A dot in `color`.
    pub fn new(color: Hsla) -> Self {
        Self {
            color,
            size: px(8.),
        }
    }

    /// Diameter.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for StatusDot {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .size(self.size)
            .rounded(self.size / 2.)
            .bg(self.color)
    }
}

type ResetHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A mode that is on, shown only while it is, which a press turns off: "MIDI +1 oct", "Voice
/// input", "Loop". It reads as a [`Badge`] with a close mark, and the press puts things back to
/// normal at once, with nothing to confirm.
///
/// ```ignore
/// (self.octave != 0).then(|| {
///     ModeChip::new("octave", format!("MIDI {:+} oct", self.octave))
///         .on_reset(cx.listener(|this, _, _, cx| { this.octave = 0; cx.notify(); }))
/// })
/// ```
#[derive(IntoElement)]
pub struct ModeChip {
    id: ElementId,
    label: SharedString,
    tone: Tone,
    icon: Option<IconName>,
    tooltip: Option<SharedString>,
    on_reset: Option<ResetHandler>,
}

impl ModeChip {
    /// A chip naming the mode that is on, in the accent tone.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tone: Tone::Accent,
            icon: None,
            tooltip: None,
            on_reset: None,
        }
    }

    /// The chip's tone: [`Tone::Warning`] for a mode that changes what is recorded.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A leading icon for the mode: a microphone for voice input.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What a press does, for the tooltip ("Back to the keyboard's octave"). Defaults to
    /// [`crate::Strings::turn_off`].
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Called on a press: turn the mode off.
    pub fn on_reset(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reset = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ModeChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (foreground, wash) = self.tone.colors(theme);
        let height = theme.typography.size_xs + theme.spacing.sm + px(4.);
        let radius = if theme.shape.capsule_controls {
            height / 2.
        } else {
            theme.shape.radius_xs
        };
        let tooltip = self
            .tooltip
            .unwrap_or_else(|| cx.strings().turn_off.clone());
        let strong = foreground.opacity(0.18);
        crate::focus::focusable(
            div().id(self.id.clone()),
            &self.id,
            self.on_reset.is_none(),
            radius,
            window,
            cx,
        )
        .flex()
        .flex_none()
        .items_center()
        .gap(theme.spacing.xs)
        .h(height)
        .pl(theme.spacing.sm - theme.spacing.xxs)
        .pr(theme.spacing.xs)
        .rounded(radius)
        .bg(wash)
        .text_size(theme.typography.size_xs)
        .font_weight(theme.typography.label_weight)
        .text_color(foreground)
        .cursor_pointer()
        .hover(move |style| style.bg(strong))
        .children(self.icon.map(|icon| {
            Icon::new(icon)
                .size(theme.typography.size_xs)
                .color(foreground)
        }))
        .child(self.label)
        .child(Icon::new(IconName::Close).size(px(10.)).color(foreground))
        .tooltip(move |window, cx| crate::Tooltip::new(tooltip.clone()).build(window, cx))
        .when_some(self.on_reset, |chip, handler| chip.on_click(handler))
    }
}

/// A compact pill for a status bar that shows a live external connection — such as an external
/// coding agent bridged over MCP — and whether it is currently working.
///
/// Hide it when nothing is connected so the status bar stays quiet during ordinary offline work.
/// Idle connections pair a [`StatusDot`] with the client name or count; active work swaps the dot
/// for a [`Spinner`] and lifts the label into the active tone, so state is never colour alone.
///
/// ```ignore
/// live_connection.map(|conn| {
///     LiveIndicator::new("live-mcp", conn.label())
///         .active(conn.busy)
///         .tooltip(conn.tooltip())
/// })
/// ```
#[derive(IntoElement)]
pub struct LiveIndicator {
    id: ElementId,
    label: SharedString,
    active: bool,
    tone: Tone,
    active_tone: Tone,
    tooltip: Option<SharedString>,
    max_width: Pixels,
}

impl LiveIndicator {
    /// A live connection indicator labelled `label` (for example `"MCP · Claude Code"` or
    /// `"MCP (2)"`).
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            active: false,
            tone: Tone::Success,
            active_tone: Tone::Accent,
            tooltip: None,
            max_width: px(180.),
        }
    }

    /// Whether a request or tool call is running right now; swaps the dot for a [`Spinner`].
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Tone of the idle dot; defaults to [`Tone::Success`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Tone of the spinner and label while [`LiveIndicator::active`] is true; defaults to
    /// [`Tone::Accent`].
    pub fn active_tone(mut self, tone: Tone) -> Self {
        self.active_tone = tone;
        self
    }

    /// Tooltip listing the connected clients or what the connection is doing.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Maximum pill width before truncating the label; 180 px by default.
    pub fn max_width(mut self, max_width: Pixels) -> Self {
        self.max_width = max_width;
        self
    }
}

impl RenderOnce for LiveIndicator {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let idle_color = self.tone.colors(theme).0;
        let active_color = self.active_tone.colors(theme).0;
        let height = theme.typography.size_xs + theme.spacing.sm;
        let radius = if theme.shape.capsule_controls {
            height / 2.
        } else {
            theme.shape.radius_xs
        };
        let marker = if self.active {
            Spinner::new((self.id.clone(), "spinner"))
                .size(px(10.))
                .color(active_color)
                .into_any_element()
        } else {
            StatusDot::new(idle_color).size(px(6.)).into_any_element()
        };
        let text_color = if self.active {
            active_color
        } else {
            theme.colors.text_muted
        };
        crate::focus::selector(div().id(self.id.clone()), &self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.spacing.xs)
            .h(height)
            .max_w(self.max_width)
            .px(theme.spacing.sm - theme.spacing.xxs)
            .rounded(radius)
            .bg(theme.colors.sunken)
            .text_size(theme.typography.size_xs)
            .font_weight(theme.typography.label_weight)
            .text_color(text_color)
            .child(marker)
            .child(div().min_w_0().truncate().child(self.label))
            .when_some(self.tooltip, |pill, tip| {
                pill.tooltip(move |window, cx| crate::Tooltip::new(tip.clone()).build(window, cx))
            })
    }
}
