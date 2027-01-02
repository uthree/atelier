//! The scrollbar: where in a scrolled panel you are, and a handle to move there.
//!
//! gpui scrolls a `div` with `overflow_y_scroll` but draws nothing to say so. A [`Scrollbar`]
//! reads the panel's [`ScrollHandle`] and draws a thin track along its edge with a thumb the size
//! of the part in view. Dragging the thumb scrolls; a press on the track pages towards the press.

use gpui::{
    App, Axis, ElementId, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, RenderOnce, ScrollHandle, StatefulInteractiveElement, Styled,
    Window, canvas, div, prelude::FluentBuilder, px,
};

use crate::theme::ActiveTheme;

/// How thick the bar is, its track included.
pub const SCROLLBAR_THICKNESS: Pixels = px(9.);

/// The shortest a thumb is drawn, so a long panel's thumb can still be caught.
const MIN_THUMB: f32 = 24.;

/// Where the thumb sits along a track `track` long, as (start, length), for a panel scrolled
/// `scrolled` of `max` past a viewport `viewport` long. `None` when nothing is hidden.
pub fn scrollbar_thumb(scrolled: f32, max: f32, viewport: f32, track: f32) -> Option<(f32, f32)> {
    if max <= 0.5 || viewport <= 0. || track <= 0. {
        return None;
    }
    let length = (track * viewport / (viewport + max)).clamp(MIN_THUMB.min(track), track);
    let start = (scrolled / max).clamp(0., 1.) * (track - length);
    Some((start, length))
}

/// How far the panel is scrolled once a thumb grabbed at `from` (how far it was scrolled then)
/// has moved `delta` along the track.
pub fn scrollbar_dragged(from: f32, delta: f32, max: f32, viewport: f32, track: f32) -> f32 {
    let Some((_, length)) = scrollbar_thumb(from, max, viewport, track) else {
        return 0.;
    };
    let travel = (track - length).max(1.);
    (from + delta / travel * max).clamp(0., max)
}

/// How far the panel is scrolled after a press at `at` along the track, outside the thumb: one
/// viewport towards the press.
pub fn scrollbar_paged(scrolled: f32, at: f32, max: f32, viewport: f32, track: f32) -> f32 {
    let Some((start, _)) = scrollbar_thumb(scrolled, max, viewport, track) else {
        return scrolled;
    };
    let step = if at < start { -viewport } else { viewport };
    (scrolled + step).clamp(0., max)
}

#[derive(Default)]
struct Grab {
    /// Where along the axis the pointer pressed the thumb, and how far the panel was scrolled.
    from: Option<(Pixels, f32)>,
}

/// A thin bar along the edge of a scrolled panel. Put it in the same `relative()` parent as the
/// panel that `track_scroll`s `handle`; it lays itself along the parent's right edge (vertical)
/// or bottom edge (horizontal) and draws nothing while everything fits.
///
/// ```ignore
/// div().relative().flex_1().min_h_0()
///     .child(div().id("rows").size_full().overflow_y_scroll().track_scroll(&self.scroll).children(rows))
///     .child(Scrollbar::vertical("rows-bar", &self.scroll))
/// ```
#[derive(IntoElement)]
pub struct Scrollbar {
    id: ElementId,
    handle: ScrollHandle,
    axis: Axis,
}

impl Scrollbar {
    /// A bar along the right edge, for a panel that scrolls up and down.
    pub fn vertical(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            axis: Axis::Vertical,
        }
    }

    /// A bar along the bottom edge, for a panel that scrolls sideways.
    pub fn horizontal(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            axis: Axis::Horizontal,
        }
    }
}

/// Convenience scrollable container that wraps its children with `overflow_y_scroll`,
/// `track_scroll(&handle)`, and an overlay [`Scrollbar::vertical`] in one element.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    handle: ScrollHandle,
    horizontal: bool,
    children: Vec<gpui::AnyElement>,
}

impl ScrollArea {
    /// Creates a vertically scrollable container backed by `handle`.
    pub fn new(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            horizontal: false,
            children: Vec::new(),
        }
    }

    /// Also enables horizontal scrolling and overlays [`Scrollbar::horizontal`].
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let id_base = self.id;
        let scroll = div()
            .id(ElementId::Name(format!("{id_base}-viewport").into()))
            .size_full()
            .when(self.horizontal, |el| el.overflow_scroll())
            .when(!self.horizontal, |el| el.overflow_y_scroll())
            .track_scroll(&self.handle)
            .children(self.children);

        div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .child(scroll)
            .child(Scrollbar::vertical(
                ElementId::Name(format!("{id_base}-vbar").into()),
                &self.handle,
            ))
            .when(self.horizontal, |el| {
                el.child(Scrollbar::horizontal(
                    ElementId::Name(format!("{id_base}-hbar").into()),
                    &self.handle,
                ))
            })
    }
}

/// The part of `point` along `axis`.
fn along(point: Point<Pixels>, axis: Axis) -> Pixels {
    match axis {
        Axis::Vertical => point.y,
        Axis::Horizontal => point.x,
    }
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let axis = self.axis;
        let handle = self.handle;
        let bounds = handle.bounds();
        let (scrolled, max, viewport) = match axis {
            Axis::Vertical => (
                -f32::from(handle.offset().y),
                f32::from(handle.max_offset().y),
                f32::from(bounds.size.height),
            ),
            Axis::Horizontal => (
                -f32::from(handle.offset().x),
                f32::from(handle.max_offset().x),
                f32::from(bounds.size.width),
            ),
        };
        let grab = window.use_keyed_state(self.id.clone(), cx, |_, _| Grab::default());
        let held = grab.read(cx).from.is_some();
        // The track runs the panel's length, inset a little at both ends.
        let inset = 2.;
        let track = viewport - inset * 2.;
        let bar = div().id(self.id.clone()).absolute().map(|bar| match axis {
            Axis::Vertical => bar.top_0().bottom_0().right_0().w(SCROLLBAR_THICKNESS),
            Axis::Horizontal => bar.left_0().right_0().bottom_0().h(SCROLLBAR_THICKNESS),
        });
        let Some((start, length)) = scrollbar_thumb(scrolled, max, viewport, track) else {
            return bar;
        };
        let colors = &cx.theme().colors;
        let thumb_color = if held {
            colors.text_muted.opacity(0.7)
        } else {
            colors.text_muted.opacity(0.38)
        };
        let hover_color = colors.text_muted.opacity(0.6);
        let thumb = div()
            .absolute()
            .rounded(px(3.))
            .bg(thumb_color)
            .map(|thumb| match axis {
                Axis::Vertical => thumb
                    .top(px(inset + start))
                    .h(px(length))
                    .right(px(2.))
                    .w(px(5.)),
                Axis::Horizontal => thumb
                    .left(px(inset + start))
                    .w(px(length))
                    .bottom(px(2.))
                    .h(px(5.)),
            });
        let press_handle = handle.clone();
        let press_grab = grab.clone();
        let origin = along(bounds.origin, axis);
        let bar = bar
            .group("atelier-scrollbar")
            .child(thumb.group_hover("atelier-scrollbar", move |style| style.bg(hover_color)))
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let at = f32::from(along(event.position, axis) - origin) - inset;
                    if at >= start && at <= start + length {
                        press_grab.update(cx, |grab, _| {
                            grab.from = Some((along(event.position, axis), scrolled))
                        });
                    } else {
                        let to = scrollbar_paged(scrolled, at, max, viewport, track);
                        set_scrolled(&press_handle, axis, to);
                    }
                    window.refresh();
                },
            );
        if !held {
            return bar;
        }
        bar.child(
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let (handle, grab_move) = (handle.clone(), grab.clone());
                    window.on_mouse_event(
                        move |event: &gpui::MouseMoveEvent, phase, window, cx| {
                            if !phase.bubble() {
                                return;
                            }
                            let Some((pressed, from)) = grab_move.read(cx).from else {
                                return;
                            };
                            let delta = f32::from(along(event.position, axis) - pressed);
                            let to = scrollbar_dragged(from, delta, max, viewport, track);
                            set_scrolled(&handle, axis, to);
                            window.refresh();
                        },
                    );
                    window.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, window, cx| {
                        if phase.bubble() {
                            grab.update(cx, |grab, _| grab.from = None);
                            window.refresh();
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        )
    }
}

/// Scroll `handle` to `scrolled` along `axis`, keeping the other axis where it is.
fn set_scrolled(handle: &ScrollHandle, axis: Axis, scrolled: f32) {
    let mut offset = handle.offset();
    match axis {
        Axis::Vertical => offset.y = px(-scrolled),
        Axis::Horizontal => offset.x = px(-scrolled),
    }
    handle.set_offset(offset);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_is_the_part_in_view_and_never_shorter_than_a_grip() {
        assert_eq!(scrollbar_thumb(0., 0., 300., 296.), None);
        let (start, length) = scrollbar_thumb(0., 300., 300., 300.).unwrap();
        assert_eq!((start, length), (0., 150.));
        let (start, _) = scrollbar_thumb(300., 300., 300., 300.).unwrap();
        assert_eq!(start, 150.);
        let (_, length) = scrollbar_thumb(0., 100_000., 300., 300.).unwrap();
        assert_eq!(length, MIN_THUMB);
    }

    #[test]
    fn dragging_the_thumb_its_whole_travel_scrolls_the_whole_way() {
        assert_eq!(scrollbar_dragged(0., 150., 300., 300., 300.), 300.);
        assert_eq!(scrollbar_dragged(0., 75., 300., 300., 300.), 150.);
        assert_eq!(scrollbar_dragged(150., -1000., 300., 300., 300.), 0.);
    }

    #[test]
    fn a_press_on_the_track_pages_towards_it() {
        assert_eq!(scrollbar_paged(0., 250., 600., 300., 300.), 300.);
        assert_eq!(scrollbar_paged(600., 10., 600., 300., 300.), 300.);
        assert_eq!(scrollbar_paged(500., 290., 600., 300., 300.), 600.);
    }
}
