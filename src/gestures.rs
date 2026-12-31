//! What a press, a drag and a turn of the wheel mean, the same way in every view.
//!
//! The wheel scrolls; with Shift it scrolls across; with Ctrl or Alt it zooms about the
//! pointer (Ctrl is what a wheel does in every application, Alt is what it does in Logic). A
//! press becomes a drag once the pointer has travelled [`DRAG_THRESHOLD`]. A [`ZoomSlider`]
//! sets a scale on a logarithmic track, so halving and doubling are the same distance, and a
//! [`TileGrid`] lays out tiles that grow with that scale and fit as many columns as the width
//! takes.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, Modifiers, ParentElement,
    Pixels, Point, RenderOnce, SharedString, Styled, Window, canvas, div, prelude::FluentBuilder,
    px,
};

use crate::controls::Slider;
use crate::theme::ActiveTheme;

/// Minimum recommended hit target on direct touch surfaces (tablets and mobile GPUI).
pub const TOUCH_TARGET_MIN: Pixels = px(44.);

/// Transport-agnostic pointer lifecycle shared by mouse drags and direct touch drags, so canvas
/// and editor gesture state machines stay independent of desktop vs mobile input streams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    /// Finger touched down or primary mouse button pressed.
    Start,
    /// Active contact moved.
    Move,
    /// Contact lifted normally.
    End,
    /// Contact interrupted by the OS or an enclosing scroll container.
    Cancel,
}

/// Computes a smooth pinch-zoom multiplier from two consecutive two-finger spans (`previous` ->
/// `current`). Returns `None` when either span is non-positive or non-finite.
pub fn pinch_zoom_factor(previous_span: Pixels, current_span: Pixels) -> Option<f32> {
    let prev = f32::from(previous_span);
    let curr = f32::from(current_span);
    if !prev.is_finite() || !curr.is_finite() || prev <= 1. || curr <= 1. {
        return None;
    }
    let ratio = curr / prev;
    (ratio.is_finite() && ratio > 0.).then_some(ratio)
}

/// Snaps `value` onto `anchor` when the pointer lands within `tolerance` logical pixels of the
/// anchor, capped at `max_units` in content units so extreme zoom-out never grabs distant points
/// (for example, snapping ruler seeks near a bar line within 10 px, capped at a quarter of a beat).
pub fn ruler_snap(
    value: f64,
    anchor: f64,
    pixels_per_unit: f32,
    tolerance: Pixels,
    max_units: f64,
) -> f64 {
    if !pixels_per_unit.is_finite() || pixels_per_unit <= 0. || max_units <= 0. {
        return value;
    }
    let px_limit = (f32::from(tolerance).max(0.) / pixels_per_unit) as f64;
    let limit = px_limit.min(max_units);
    if (value - anchor).abs() <= limit {
        anchor
    } else {
        value
    }
}

/// How far the pointer must travel before a press counts as a drag: about the wobble a firm
/// click gives a trackpad, and well under what anyone would call a movement. Below it a press
/// that snaps to a grid would turn every selecting click into an edit.
pub const DRAG_THRESHOLD: Pixels = px(3.);

/// Whether the pointer has moved far enough from `from` to have meant a drag.
pub fn past_drag_threshold(from: Point<Pixels>, to: Point<Pixels>) -> bool {
    let dx = f32::from(to.x - from.x);
    let dy = f32::from(to.y - from.y);
    let limit = f32::from(DRAG_THRESHOLD);
    dx * dx + dy * dy >= limit * limit
}

/// What a turn of the wheel asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelIntent {
    /// Zoom about the pointer: Ctrl or Alt is held.
    Zoom,
    /// Scroll across: Shift is held.
    Across,
    /// Scroll the usual way.
    Scroll,
}

/// Which of the three a wheel event with `modifiers` is asking for. Ctrl is read as `control`
/// on every platform, ⌃ on a Mac too, because it is the zoom key rather than the command key.
pub fn wheel_intent(modifiers: Modifiers) -> WheelIntent {
    if modifiers.control || modifiers.alt {
        WheelIntent::Zoom
    } else if modifiers.shift {
        WheelIntent::Across
    } else {
        WheelIntent::Scroll
    }
}

/// One zoom step for a wheel's vertical movement: in for a turn up (positive), out for a turn
/// down, and `None` for no movement. macOS sends a stationary event when a trackpad gesture
/// ends; it must not undo the last step because zero fell on one side of a sign check.
pub fn zoom_factor(vertical: Pixels) -> Option<f32> {
    let vertical = f32::from(vertical);
    if !vertical.is_finite() {
        None
    } else if vertical > 0. {
        Some(ZOOM_STEP)
    } else if vertical < 0. {
        Some(1. / ZOOM_STEP)
    } else {
        None
    }
}

/// The ratio one turn of the wheel zooms by.
pub const ZOOM_STEP: f32 = 1.12;

/// Where `scale` sits on a logarithmic track from `min` to `max`, from 0 to 1.
pub fn zoom_to_fraction(scale: f32, min: f32, max: f32) -> f32 {
    ((scale / min).ln() / (max / min).ln()).clamp(0., 1.)
}

/// The scale at `fraction` of a logarithmic track from `min` to `max`.
pub fn fraction_to_zoom(fraction: f32, min: f32, max: f32) -> f32 {
    (min * (max / min).powf(fraction.clamp(0., 1.))).clamp(min, max)
}

/// The point that stays under the pointer when a view drawn at `offset` (where its origin lands
/// on screen) zooms by `factor` about `pointer`: the new offset.
pub fn zoom_about(offset: Point<Pixels>, pointer: Point<Pixels>, factor: f32) -> Point<Pixels> {
    pointer - (pointer - offset) * factor
}

type ScaleHandler = Rc<dyn Fn(&f32, &mut Window, &mut App) + 'static>;

/// A scale on a logarithmic track, with its percentage beside it: tile size, zoom.
///
/// ```ignore
/// ZoomSlider::new("tile-size", self.scale)
///     .range(0.5, 2.5)
///     .on_change(cx.listener(|this, scale: &f32, _, cx| {
///         this.scale = *scale;
///         cx.notify();
///     }))
/// ```
///
/// Double-click returns it to 100 % when that is inside the range.
#[derive(IntoElement)]
pub struct ZoomSlider {
    id: ElementId,
    scale: f32,
    min: f32,
    max: f32,
    label: Option<SharedString>,
    on_change: Option<ScaleHandler>,
}

impl ZoomSlider {
    /// A slider at `scale`, from 0.5 to 2.5 unless [`ZoomSlider::range`] says otherwise.
    pub fn new(id: impl Into<ElementId>, scale: f32) -> Self {
        Self {
            id: id.into(),
            scale,
            min: 0.5,
            max: 2.5,
            label: None,
            on_change: None,
        }
    }

    /// The smallest and largest scale.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min.max(f32::EPSILON);
        self.max = max.max(self.min * 1.01);
        self
    }

    /// A name before the track.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Called with the new scale.
    pub fn on_change(mut self, handler: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ZoomSlider {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let (min, max) = (self.min, self.max);
        let mut slider = Slider::new(zoom_to_fraction(self.scale, min, max))
            .id(self.id)
            .readout_with(move |fraction| {
                format!("{:.0} %", fraction_to_zoom(fraction, min, max) * 100.).into()
            });
        if (min..=max).contains(&1.) {
            slider = slider.default_value(zoom_to_fraction(1., min, max));
        }
        if let Some(label) = self.label {
            slider = slider.label(label);
        }
        if let Some(handler) = self.on_change {
            slider = slider.on_change(move |fraction: &f32, window, cx| {
                handler(&fraction_to_zoom(*fraction, min, max), window, cx)
            });
        }
        slider
    }
}

/// How many tiles `tile` wide fit across `width` with `gap` between them: at least one.
pub fn tile_columns(width: Pixels, tile: Pixels, gap: Pixels) -> usize {
    let across = (f32::from(width) + f32::from(gap)) / (f32::from(tile) + f32::from(gap)).max(1.);
    (across.floor() as usize).max(1)
}

/// Tiles in as many columns as the width takes, each at least [`TileGrid::min_tile_width`]
/// times [`TileGrid::scale`] wide and stretched to share the row. Pair it with a
/// [`ZoomSlider`] and Ctrl-wheel ([`wheel_intent`], [`zoom_factor`]) to resize the tiles.
#[derive(IntoElement)]
pub struct TileGrid {
    id: ElementId,
    min_tile_width: Pixels,
    scale: f32,
    gap: Option<Pixels>,
    tiles: Vec<AnyElement>,
}

impl TileGrid {
    /// An empty grid.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            min_tile_width: px(240.),
            scale: 1.,
            gap: None,
            tiles: Vec::new(),
        }
    }

    /// The narrowest a tile gets at scale 1. Defaults to 240 px.
    pub fn min_tile_width(mut self, width: Pixels) -> Self {
        self.min_tile_width = width;
        self
    }

    /// How much larger than [`TileGrid::min_tile_width`] the tiles are.
    pub fn scale(mut self, scale: f32) -> Self {
        if scale.is_finite() && scale > 0. {
            self.scale = scale;
        }
        self
    }

    /// The space between tiles. Defaults to the theme's medium spacing.
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = Some(gap);
        self
    }

    /// One tile.
    pub fn tile(mut self, tile: impl IntoElement) -> Self {
        self.tiles.push(tile.into_any_element());
        self
    }

    /// Several tiles.
    pub fn tiles(mut self, tiles: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.tiles
            .extend(tiles.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl RenderOnce for TileGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = self.gap.unwrap_or(cx.theme().spacing.md);
        // The width the grid had last frame; the first frame lays out one tile per row's worth.
        let width = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "width".into()),
            cx,
            |_, _| None::<Pixels>,
        );
        let known = *width.read(cx);
        let narrowest = self.min_tile_width * self.scale;
        let columns = known.map_or(1, |width| tile_columns(width, narrowest, gap));
        let tile_width = known.map(|width| (width - gap * (columns as f32 - 1.)) / columns as f32);
        let mut rows = Vec::new();
        let mut tiles = self.tiles.into_iter().peekable();
        while tiles.peek().is_some() {
            let row: Vec<AnyElement> = tiles.by_ref().take(columns).collect();
            let missing = columns - row.len();
            rows.push(
                div()
                    .flex()
                    .gap(gap)
                    .children(row.into_iter().map(|tile| {
                        div()
                            .flex_none()
                            .map(|cell| match tile_width {
                                Some(width) => cell.w(width),
                                None => cell.w(narrowest),
                            })
                            .child(tile)
                    }))
                    .children(
                        (0..missing).map(|_| div().flex_none().w(tile_width.unwrap_or(narrowest))),
                    ),
            );
        }
        div()
            .id(self.id)
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(gap)
            .children(rows)
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let changed = width.update(cx, |known, _| {
                            let changed = *known != Some(bounds.size.width);
                            *known = Some(bounds.size.width);
                            changed
                        });
                        if changed {
                            window.refresh();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_that_has_not_travelled_is_not_a_drag() {
        let from = Point::new(px(10.), px(10.));
        assert!(!past_drag_threshold(from, Point::new(px(12.), px(11.))));
        assert!(past_drag_threshold(from, Point::new(px(13.), px(10.))));
    }

    #[test]
    fn the_wheel_zooms_under_either_key_the_hand_reaches_for() {
        let held = |control, alt, shift| Modifiers {
            control,
            alt,
            shift,
            ..Default::default()
        };
        assert_eq!(wheel_intent(held(true, false, false)), WheelIntent::Zoom);
        assert_eq!(wheel_intent(held(false, true, false)), WheelIntent::Zoom);
        assert_eq!(wheel_intent(held(true, false, true)), WheelIntent::Zoom);
        assert_eq!(wheel_intent(held(false, false, true)), WheelIntent::Across);
        assert_eq!(wheel_intent(Modifiers::default()), WheelIntent::Scroll);
    }

    #[test]
    fn a_stationary_wheel_event_does_not_zoom() {
        assert_eq!(zoom_factor(px(0.)), None);
        assert_eq!(zoom_factor(px(-0.)), None);
        assert_eq!(zoom_factor(px(3.)), Some(ZOOM_STEP));
        assert_eq!(zoom_factor(px(-3.)), Some(1. / ZOOM_STEP));
    }

    #[test]
    fn the_zoom_track_is_logarithmic_and_bounded() {
        assert!((zoom_to_fraction(0.5, 0.5, 2.5)).abs() < 1e-6);
        assert!((zoom_to_fraction(2.5, 0.5, 2.5) - 1.).abs() < 1e-6);
        assert!((fraction_to_zoom(zoom_to_fraction(1.3, 0.5, 2.5), 0.5, 2.5) - 1.3).abs() < 1e-4);
        assert_eq!(fraction_to_zoom(2., 0.5, 2.5), 2.5);
        // Halving and doubling from 1 are the same distance along the track.
        let one = zoom_to_fraction(1., 0.25, 4.);
        assert!(
            ((zoom_to_fraction(2., 0.25, 4.) - one) - (one - zoom_to_fraction(0.5, 0.25, 4.)))
                .abs()
                < 1e-6
        );
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let offset = Point::new(px(100.), px(50.));
        let pointer = Point::new(px(300.), px(250.));
        let next = zoom_about(offset, pointer, 2.);
        // A content point at (pointer - offset) lands, scaled, back under the pointer.
        assert_eq!(next + (pointer - offset) * 2., pointer);
    }

    #[test]
    fn columns_fit_the_width() {
        assert_eq!(tile_columns(px(100.), px(240.), px(12.)), 1);
        assert_eq!(tile_columns(px(492.), px(240.), px(12.)), 2);
        assert_eq!(tile_columns(px(491.), px(240.), px(12.)), 1);
        assert_eq!(tile_columns(px(1000.), px(240.), px(12.)), 4);
        assert_eq!(tile_columns(px(995.), px(240.), px(12.)), 3);
    }

    #[test]
    fn pinch_zoom_and_ruler_snap_behave_at_boundaries() {
        assert_eq!(pinch_zoom_factor(px(0.), px(50.)), None);
        assert_eq!(pinch_zoom_factor(px(100.), px(150.)), Some(1.5));
        // 10 px at 100 px/beat = 0.1 beat; within 0.1 beat snaps to anchor 4.0.
        assert_eq!(ruler_snap(4.08, 4.0, 100., px(10.), 0.25), 4.0);
        assert_eq!(ruler_snap(4.12, 4.0, 100., px(10.), 0.25), 4.12);
        // Zoomed far out (10 px/beat -> 1.0 beat), capped at max_units (0.25).
        assert_eq!(ruler_snap(4.20, 4.0, 10., px(10.), 0.25), 4.0);
        assert_eq!(ruler_snap(4.30, 4.0, 10., px(10.), 0.25), 4.30);
    }
}
