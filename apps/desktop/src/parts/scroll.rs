//! Areas that scroll, and their scrollbar.
//!
//! A scrollbar is over the margin of its area and takes no space, so nothing moves when it appears. The steps of the wheel and of the keys are smooth. The keys scroll the area that has the focus.

use std::time::Instant;

use gpui::{
    Along, App, Axis, Bounds, DispatchPhase, Div, ElementId, Entity, EntityId, Global, Hitbox,
    HitboxBehavior, InteractiveElement, MouseButton, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent,
    ScrollHandle, Stateful, StyleRefinement, Window, canvas, div, fill, point, prelude::*, px,
};

use crate::app::keys::{ScrollBy, Step};
use crate::theme::{ROOT, theme, u};

/// Width of the place where the thumb moves.
const TRACK: f32 = 8.0;
/// Space at each side of a vertical thumb.
const SIDE: f32 = 2.0;
/// Space at each side of a horizontal thumb.
const HORIZONTAL_SIDE: f32 = 1.0;
/// Shortest thumb, so that it is easy to hold.
const SHORTEST: f32 = 24.0;
/// A smaller distance than this comes from rounding, and needs no scrollbar.
const LEAST: f32 = 2.0;
/// How far an arrow key scrolls.
const KEY_STEP: f32 = 48.0;
/// The part of the visible area that a page key scrolls. The rest stays visible, so the reader does not get lost.
const PAGE_PART: f32 = 0.9;
/// Space around a control that becomes visible because it has the focus.
const AROUND: f32 = 16.0;
/// How fast a movement slows down: in this time, in seconds, it does about two thirds of what is left.
const EASE: f32 = 0.05;
/// A movement ends when less than this is left.
const REST: f32 = 0.5;
/// How much of the text color a floating thumb has.
const FLOATING: f32 = 0.22;
/// The same, under the pointer.
const FLOATING_HOVER: f32 = 0.55;

/// The part of a scrollbar that moves, from the start of its track.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Thumb {
    start: f32,
    length: f32,
}

impl Thumb {
    /// The thumb of an area that shows `visible` and can scroll `range` more. There is none if
    /// everything is visible.
    fn new(track: f32, visible: f32, range: f32, scrolled: f32, shortest: f32) -> Option<Self> {
        if range <= LEAST || track <= 0.0 {
            return None;
        }
        let length = (visible / (visible + range) * track)
            .max(shortest)
            .min(track);
        let progress = (scrolled / range).clamp(0.0, 1.0);
        Some(Self {
            start: progress * (track - length),
            length,
        })
    }

    fn has(self, place: f32) -> bool {
        (self.start..=self.start + self.length).contains(&place)
    }

    /// How much is scrolled when the middle of the thumb is at a place of the track.
    fn scrolled_at(self, place: f32, track: f32, range: f32) -> f32 {
        self.scrolled_by(place - self.length / 2.0, track, range)
            .clamp(0.0, range)
    }

    /// How much more is scrolled when the thumb moves a distance.
    fn scrolled_by(self, distance: f32, track: f32, range: f32) -> f32 {
        let free = track - self.length;
        if free > 0.0 {
            distance / free * range
        } else {
            0.0
        }
    }
}

/// Where the pointer took the thumb.
#[derive(Clone, Copy)]
struct Grab {
    pointer: f32,
    scrolled: f32,
}

/// How much more of an area there is than what is visible.
fn range(handle: &ScrollHandle, axis: Axis) -> f32 {
    f32::from(handle.max_offset().along(axis))
}

/// How much of an area is before the visible part.
fn scrolled(handle: &ScrollHandle, axis: Axis) -> f32 {
    -f32::from(handle.offset().along(axis))
}

fn scroll_to(handle: &ScrollHandle, axis: Axis, place: f32) {
    handle.set_offset(handle.offset().apply_along(axis, |_| px(-place)));
}

/// What a movement scrolls.
#[derive(Clone)]
enum Moved {
    /// What is under the pointer, as the wheel does.
    UnderPointer,
    /// An area that a key scrolls.
    Area {
        handle: ScrollHandle,
        axis: Axis,
        view: EntityId,
    },
}

/// A movement that did not end yet.
struct Motion {
    moved: Moved,
    left: Point<f32>,
    last: Instant,
}

/// What is left after another step. A step to the other side does not wait for the one before.
fn joined(left: f32, more: f32) -> f32 {
    if left * more < 0.0 { more } else { left + more }
}

/// The part of a movement for a time in seconds.
fn part(left: f32, seconds: f32) -> f32 {
    if left.abs() < REST {
        left
    } else {
        left * (1.0 - (-seconds / EASE).exp())
    }
}

/// The movement of the window. There is only one, because a person does one thing at a time.
#[derive(Default)]
struct Glide(Option<Motion>);

impl Global for Glide {}

/// Takes the steps of the wheel before anything else and makes them smooth. A touchpad is smooth already. It has to come before everything that scrolls.
pub fn smooth_wheel() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |_, (), window, _| {
            let line = window.line_height();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && !event.delta.precise() {
                    cx.stop_propagation();
                    let more = event.delta.pixel_delta(line).map(f32::from);
                    push(Moved::UnderPointer, more, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// Adds a step to the movement.
fn push(moved: Moved, more: Point<f32>, window: &Window, cx: &mut App) {
    let glide = cx.default_global::<Glide>();
    if let Some(motion) = glide.0.as_mut() {
        // It waits for a frame already.
        let goes_on = matches!(
            (&motion.moved, &moved),
            (Moved::UnderPointer, Moved::UnderPointer)
        );
        motion.left = if goes_on {
            point(joined(motion.left.x, more.x), joined(motion.left.y, more.y))
        } else {
            more
        };
        motion.moved = moved;
        return;
    }
    glide.0 = Some(Motion {
        moved,
        left: more,
        last: Instant::now(),
    });
    window.on_next_frame(advance);
}

/// Ends the movement where it is. What opens over the window needs it, because the wheel moves what is under the pointer.
pub fn stop_scrolling(cx: &mut App) {
    cx.default_global::<Glide>().0 = None;
}

/// How much is left of a movement of the keys in an area of a view, in an axis.
fn left_of_keys(area: &ScrollHandle, axis: Axis, view: EntityId, cx: &mut App) -> f32 {
    match &cx.default_global::<Glide>().0 {
        Some(Motion {
            moved:
                Moved::Area {
                    handle,
                    axis: same,
                    view: other,
                },
            left,
            ..
        }) if *same == axis && *other == view && handle.bounds() == area.bounds() => {
            left.along(axis)
        }
        _ => 0.0,
    }
}

/// Does the part of a movement for this frame.
fn advance(window: &mut Window, cx: &mut App) {
    // The global has no movement while the views scroll.
    let Some(mut motion) = cx.default_global::<Glide>().0.take() else {
        return;
    };
    let now = Instant::now();
    let seconds = now.duration_since(motion.last).as_secs_f32();
    let step = if cx.reduce_motion() {
        motion.left
    } else {
        motion.left.map(|left| part(left, seconds))
    };
    motion.last = now;
    motion.left -= step;
    match &motion.moved {
        Moved::UnderPointer => {
            let event = ScrollEvent {
                position: window.mouse_position(),
                delta: ScrollDelta::Pixels(step.map(px)),
                modifiers: window.modifiers(),
                ..ScrollEvent::default()
            };
            window.dispatch_event(PlatformInput::Scroll(event), cx);
        }
        Moved::Area { handle, axis, view } => {
            let place = scrolled(handle, *axis) + step.along(*axis);
            scroll_to(handle, *axis, place);
            cx.notify(*view);
        }
    }
    if motion.left != Point::default() {
        cx.default_global::<Glide>().0 = Some(motion);
        window.on_next_frame(advance);
    }
}

/// Where a key takes an area that shows `visible`, can scroll `range` more, and scrolls to `going`.
fn place_after(step: Step, going: f32, visible: f32, range: f32, scale: f32) -> f32 {
    let place = match step {
        Step::Up | Step::Left => going - KEY_STEP * scale,
        Step::Down | Step::Right => going + KEY_STEP * scale,
        Step::PageUp => going - visible * PAGE_PART,
        Step::PageDown => going + visible * PAGE_PART,
        Step::Top => 0.0,
        Step::Bottom => range,
    };
    place.clamp(0.0, range)
}

/// Makes the keys scroll an area while the focus is in an element. An area that has nothing more to show leaves the key to what is around it.
pub fn keys_scroll<E: InteractiveElement>(element: E, handle: &ScrollHandle, view: EntityId) -> E {
    let handle = handle.clone();
    element.on_action(move |action: &ScrollBy, window, cx| {
        let axis = match action.0 {
            Step::Left | Step::Right => Axis::Horizontal,
            _ => Axis::Vertical,
        };
        let range = range(&handle, axis);
        if range <= LEAST {
            cx.propagate();
            return;
        }
        let visible = f32::from(handle.bounds().size.along(axis));
        let scale = window.rem_size() / px(ROOT);
        let now = scrolled(&handle, axis);
        let going = now + left_of_keys(&handle, axis, view, cx);
        let more = place_after(action.0, going, visible, range, scale) - now;
        let moved = Moved::Area {
            handle: handle.clone(),
            axis,
            view,
        };
        push(
            moved,
            Point::default().apply_along(axis, |_| more),
            window,
            cx,
        );
    })
}

/// How far an area has to move to show a control. A control that is larger than the area shows its start.
fn distance_to_show(
    (start, end): (Pixels, Pixels),
    (area_start, area_end): (Pixels, Pixels),
    around: Pixels,
) -> Pixels {
    let (start, end) = (start - around, end + around);
    if start < area_start || end - start > area_end - area_start {
        start - area_start
    } else if end > area_end {
        end - area_end
    } else {
        px(0.0)
    }
}

/// Shows the control that just got the focus, when it is outside of the visible part.
fn show_the_focus(handle: &ScrollHandle, view: EntityId, window: &mut Window) {
    let Some(control) = window.take_autoscroll() else {
        return;
    };
    let around = px(AROUND * (window.rem_size() / px(ROOT)));
    let area = handle.bounds();
    let distance = distance_to_show(
        (control.top(), control.bottom()),
        (area.top(), area.bottom()),
        around,
    );
    let before = scrolled(handle, Axis::Vertical);
    let place = (before + f32::from(distance)).clamp(0.0, range(handle, Axis::Vertical));
    if place != before {
        scroll_to(handle, Axis::Vertical, place);
        window.on_next_frame(move |_, cx| cx.notify(view));
    }
    // An area around this one can have to scroll too.
    let moved = point(px(0.0), px(before - place));
    window.request_autoscroll(Bounds::new(control.origin + moved, control.size));
}

/// What the pointer does with a scrollbar.
#[derive(Default)]
struct Pointer {
    over: bool,
    grab: Option<Grab>,
}

/// A scrollbar over the edge of its parent, which needs a relative position. It has to come after the area that scrolls.
#[derive(IntoElement)]
pub struct Scrollbar {
    id: ElementId,
    handle: ScrollHandle,
    axis: Axis,
    inset: f32,
    outside: f32,
    floating: bool,
}

impl Scrollbar {
    /// The scrollbar at the right of an area.
    pub fn new(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            axis: Axis::Vertical,
            inset: SIDE,
            outside: 0.0,
            floating: false,
        }
    }

    /// Puts it at the bottom, to scroll to the sides.
    pub fn horizontal(mut self) -> Self {
        self.axis = Axis::Horizontal;
        self
    }
}

/// What a frame needs to draw a scrollbar and to use it.
#[derive(Clone)]
struct Placed {
    hitbox: Hitbox,
    track: Bounds<Pixels>,
    thumb: Thumb,
    range: f32,
}

/// The controls of a scrollbar, for the events of the pointer.
#[derive(Clone)]
struct Controls {
    handle: ScrollHandle,
    axis: Axis,
    pointer: Entity<Pointer>,
    view: EntityId,
    placed: Placed,
}

impl Controls {
    fn track(&self) -> f32 {
        f32::from(self.placed.track.size.along(self.axis))
    }

    fn scrolled(&self) -> f32 {
        scrolled(&self.handle, self.axis)
    }

    fn scroll_to(&self, scrolled: f32, cx: &mut App) {
        let scrolled = scrolled.clamp(0.0, self.placed.range);
        scroll_to(&self.handle, self.axis, scrolled);
        cx.notify(self.view);
    }

    fn set_grab(&self, grab: Option<Grab>, cx: &mut App) {
        self.pointer.update(cx, |pointer, cx| {
            pointer.grab = grab;
            cx.notify();
        });
    }

    fn set_over(&self, over: bool, cx: &mut App) {
        self.pointer.update(cx, |pointer, cx| {
            if pointer.over != over {
                pointer.over = over;
                cx.notify();
            }
        });
    }

    fn press(&self, event: &MouseDownEvent, window: &mut Window, cx: &mut App) {
        if event.button != MouseButton::Left || !self.placed.hitbox.is_hovered(window) {
            return;
        }
        cx.stop_propagation();
        window.prevent_default();
        let pointer = f32::from(event.position.along(self.axis));
        let place = pointer - f32::from(self.placed.track.origin.along(self.axis));
        let scrolled = if self.placed.thumb.has(place) {
            self.scrolled()
        } else {
            let there = self
                .placed
                .thumb
                .scrolled_at(place, self.track(), self.placed.range);
            self.scroll_to(there, cx);
            there
        };
        self.set_grab(Some(Grab { pointer, scrolled }), cx);
    }

    fn drag(&self, event: &MouseMoveEvent, window: &Window, cx: &mut App) {
        let Some(grab) = self.pointer.read(cx).grab else {
            return self.set_over(self.placed.hitbox.is_hovered(window), cx);
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // The button went up where the window does not see it.
            return self.set_grab(None, cx);
        }
        cx.stop_propagation();
        let distance = f32::from(event.position.along(self.axis)) - grab.pointer;
        let more = self
            .placed
            .thumb
            .scrolled_by(distance, self.track(), self.placed.range);
        self.scroll_to(grab.scrolled + more, cx);
    }

    fn release(&self, event: &MouseUpEvent, cx: &mut App) {
        if event.button == MouseButton::Left && self.pointer.read(cx).grab.is_some() {
            cx.stop_propagation();
            self.set_grab(None, cx);
        }
    }

    /// Scrolls with the wheel over the scrollbar, which can be outside its area.
    fn wheel(&self, event: &ScrollEvent, window: &Window, cx: &mut App) {
        if !self.placed.hitbox.should_handle_scroll(window) {
            return;
        }
        let distance = f32::from(
            event
                .delta
                .pixel_delta(window.line_height())
                .along(self.axis),
        );
        if distance != 0.0 {
            // The area can be below the pointer too, and would scroll a second time.
            cx.stop_propagation();
            self.scroll_to(self.scrolled() - distance, cx);
        }
    }

    fn listen(self, window: &mut Window) {
        let (press, drag, release, leave) =
            (self.clone(), self.clone(), self.clone(), self.clone());
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                self.wheel(event, window, cx);
            }
        });
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                press.press(event, window, cx);
            }
        });
        // While the thumb moves, nothing else sees the pointer.
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                drag.drag(event, window, cx);
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                release.release(event, cx);
            }
        });
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                leave.set_over(false, cx);
            }
        });
    }
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let pointer = window.use_keyed_state(self.id, cx, |_, _| Pointer::default());
        let view = window.current_view();
        let (usual, active) = if self.floating {
            (
                colors.text.opacity(FLOATING),
                colors.text.opacity(FLOATING_HOVER),
            )
        } else {
            (colors.thumb, colors.thumb_hover)
        };
        let (axis, handle, inset) = (self.axis, self.handle, self.inset);
        let measured = handle.clone();
        let bar = canvas(
            move |place: Bounds<Pixels>, window: &mut Window, _: &mut App| {
                let scale = window.rem_size() / px(ROOT);
                // It starts and ends with the area, which can be smaller than the parent.
                let area = measured.bounds();
                let range = range(&measured, axis);
                let track = match axis {
                    Axis::Vertical => Bounds::from_corners(
                        gpui::point(place.left(), area.top() + px(inset * scale)),
                        gpui::point(place.right(), area.bottom() - px(inset * scale)),
                    ),
                    Axis::Horizontal => Bounds::from_corners(
                        gpui::point(area.left() + px(inset * scale), place.top()),
                        gpui::point(area.right() - px(inset * scale), place.bottom()),
                    ),
                };
                let thumb = Thumb::new(
                    f32::from(track.size.along(axis)),
                    f32::from(area.size.along(axis)),
                    range,
                    scrolled(&measured, axis),
                    SHORTEST * scale,
                )?;
                Some(Placed {
                    hitbox: window.insert_hitbox(track, HitboxBehavior::BlockMouseExceptScroll),
                    track,
                    thumb,
                    range,
                })
            },
            move |_, placed: Option<Placed>, window, cx| {
                let Some(placed) = placed else {
                    return;
                };
                let scale = window.rem_size() / px(ROOT);
                let (start, length) = (px(placed.thumb.start), px(placed.thumb.length));
                let mut thumb = placed.track;
                match axis {
                    Axis::Vertical => {
                        thumb.origin.y += start;
                        thumb.size.height = length;
                        thumb.origin.x += px(SIDE * scale);
                        thumb.size.width -= px(2.0 * SIDE * scale);
                    }
                    Axis::Horizontal => {
                        thumb.origin.x += start;
                        thumb.size.width = length;
                        thumb.origin.y += px(HORIZONTAL_SIDE * scale);
                        thumb.size.height -= px(2.0 * HORIZONTAL_SIDE * scale);
                    }
                }
                let state = pointer.read(cx);
                let color = if state.over || state.grab.is_some() {
                    active
                } else {
                    usual
                };
                let radius = thumb.size.width.min(thumb.size.height) / 2.0;
                window.paint_quad(fill(thumb, color).corner_radii(radius));
                Controls {
                    handle,
                    axis,
                    pointer,
                    view,
                    placed,
                }
                .listen(window);
            },
        )
        .absolute();
        match axis {
            Axis::Vertical => bar.top_0().bottom_0().right(u(-self.outside)).w(u(TRACK)),
            Axis::Horizontal => bar.left_0().right_0().bottom(u(-self.outside)).h(u(TRACK)),
        }
    }
}

/// An area that scrolls down, with its scrollbar. Its styles are those of the outer part, which does not scroll. The focus can be on it, and then the keys scroll it.
#[derive(IntoElement)]
pub struct Scroll {
    id: ElementId,
    area: Stateful<Div>,
    handle: Option<ScrollHandle>,
    inset: f32,
    outside: f32,
    floating: bool,
    takes_focus: bool,
    style: StyleRefinement,
}

impl Scroll {
    /// The margins belong to the area, so that the scrollbar has a place at the right.
    pub fn new(id: impl Into<ElementId>, area: Stateful<Div>) -> Self {
        Self {
            id: id.into(),
            area,
            handle: None,
            inset: SIDE,
            outside: 0.0,
            floating: false,
            takes_focus: true,
            style: StyleRefinement::default(),
        }
    }

    /// Uses this handle, for a view that has to know or to change the position.
    pub fn track(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Space above and below the scrollbar, for an area with round corners.
    pub fn inset(mut self, inset: f32) -> Self {
        self.inset = inset;
        self
    }

    /// Puts the scrollbar out of the area, over the margin of what has it.
    pub fn outside(mut self, outside: f32) -> Self {
        self.outside = outside;
        self
    }

    /// Uses the colors for a menu or a dialog.
    pub fn floating(mut self) -> Self {
        self.floating = true;
        self
    }

    /// Leaves the focus and the keys to what is around it, such as a list that has its own keys.
    pub fn without_focus(mut self) -> Self {
        self.takes_focus = false;
        self
    }
}

impl Styled for Scroll {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Scroll {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = self.handle.unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let view = window.current_view();
        let (shown, inside) = (handle.clone(), focus.clone());
        let mut bar = Scrollbar::new((self.id.clone(), "bar"), &handle);
        bar.inset = self.inset;
        bar.outside = self.outside;
        bar.floating = self.floating;
        let outer = div().id(self.id);
        let outer = if self.takes_focus {
            keys_scroll(outer.track_focus(&focus), &handle, view)
        } else {
            outer
        };
        let mut outer = outer.relative().flex().flex_col().min_w_0().min_h_0();
        outer.style().refine(&self.style);
        outer
            .child(
                self.area
                    .flex_auto()
                    .min_h_0()
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&handle),
            )
            .child(
                // It comes after the area, so it sees what the area wants to show.
                canvas(
                    move |_, window, cx| {
                        if inside.contains_focused(window, cx) {
                            show_the_focus(&shown, view, window);
                        }
                    },
                    |_, (), _, _| (),
                )
                .absolute()
                .size_0(),
            )
            .child(bar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_never_leaves_the_area() {
        let after = |step, going| place_after(step, going, 200.0, 1000.0, 1.0);
        assert_eq!(after(Step::Down, 0.0), KEY_STEP);
        assert_eq!(after(Step::Up, 10.0), 0.0);
        assert_eq!(after(Step::PageDown, 100.0), 280.0);
        assert_eq!(after(Step::PageDown, 900.0), 1000.0);
        assert_eq!(after(Step::Bottom, 0.0), 1000.0);
        assert_eq!(after(Step::Top, 700.0), 0.0);
    }

    #[test]
    fn an_area_moves_only_as_far_as_the_focus_needs() {
        let area = (px(100.0), px(300.0));
        let distance = |start, end| distance_to_show((px(start), px(end)), area, px(10.0));
        assert_eq!(distance(150.0, 180.0), px(0.0));
        assert_eq!(distance(290.0, 320.0), px(30.0));
        assert_eq!(distance(80.0, 110.0), px(-30.0));
        assert_eq!(distance(200.0, 500.0), px(90.0));
    }

    #[test]
    fn a_movement_slows_down_and_arrives() {
        let frame = 1.0 / 60.0;
        let (mut left, mut done, mut before) = (KEY_STEP, 0.0, f32::INFINITY);
        let mut frames = 0;
        while left != 0.0 {
            let step = part(left, frame);
            assert!(step > 0.0 && (step < before || step == left));
            before = step;
            left -= step;
            done += step;
            frames += 1;
        }
        assert!((done - KEY_STEP).abs() < 0.01);
        assert!((5..30).contains(&frames));
    }

    #[test]
    fn a_step_to_the_other_side_starts_at_once() {
        assert_eq!(joined(30.0, 48.0), 78.0);
        assert_eq!(joined(30.0, -48.0), -48.0);
        assert_eq!(joined(0.0, -48.0), -48.0);
    }

    #[test]
    fn a_thumb_shows_the_visible_part() {
        let thumb = |scrolled| Thumb::new(200.0, 100.0, 300.0, scrolled, SHORTEST);
        let place = |start| {
            Some(Thumb {
                start,
                length: 50.0,
            })
        };
        assert_eq!(thumb(0.0), place(0.0));
        assert_eq!(thumb(150.0), place(75.0));
        assert_eq!(thumb(300.0), place(150.0));
    }

    #[test]
    fn a_thumb_is_never_too_short_and_never_leaves_the_track() {
        let end = Thumb::new(200.0, 100.0, 100_000.0, 200_000.0, SHORTEST);
        assert_eq!(
            end,
            Some(Thumb {
                start: 200.0 - SHORTEST,
                length: SHORTEST,
            })
        );
        let small = Thumb::new(10.0, 10.0, 100.0, 50.0, SHORTEST);
        assert_eq!(
            small,
            Some(Thumb {
                start: 0.0,
                length: 10.0,
            })
        );
    }

    #[test]
    fn there_is_no_thumb_without_a_place_to_go() {
        assert_eq!(Thumb::new(200.0, 100.0, 0.0, 0.0, SHORTEST), None);
        assert_eq!(Thumb::new(200.0, 100.0, LEAST, 0.0, SHORTEST), None);
        assert_eq!(Thumb::new(0.0, 100.0, 300.0, 0.0, SHORTEST), None);
    }

    #[test]
    fn a_press_on_the_track_goes_there() {
        let thumb = Thumb {
            start: 0.0,
            length: 50.0,
        };
        assert_eq!(thumb.scrolled_at(100.0, 200.0, 300.0), 150.0);
        assert_eq!(thumb.scrolled_at(0.0, 200.0, 300.0), 0.0);
        assert_eq!(thumb.scrolled_at(200.0, 200.0, 300.0), 300.0);
        assert_eq!(thumb.scrolled_by(15.0, 200.0, 300.0), 30.0);
    }
}
