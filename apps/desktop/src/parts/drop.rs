//! A place that takes the files that a person drops on the window.

use gpui::{
    App, DispatchPhase, Div, Entity, ExternalPaths, HitboxBehavior, Hsla, MouseUpEvent, Window,
    canvas, div, prelude::*,
};

/// The files over the place, from the moment they are over it until they fall or leave. Nothing here opens them or reads where they are.
pub type Held = Entity<Option<ExternalPaths>>;

/// Lets a place take dropped files, and gives it another background while files are over it.
///
/// GPUI gives a drop only to an element under the pointer, and after a key it says that no element is under the pointer until the mouse moves. A drag from another program moves no mouse in this window, so a person who wrote something and then dropped a file got nothing. This place listens to the drag and to the end of the press itself. It asks which element is under the point of the drop, so a dialog in front still keeps the files away.
pub fn takes_files(
    held: &Held,
    over: Hsla,
    on_drop: impl Fn(&ExternalPaths, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let is_over = cx.has_active_drag() && held.read(cx).is_some();
    let moved = held.clone();
    let left = held.clone();
    let fallen = held.clone();
    let ends = canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, place, window, _| {
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || !cx.has_active_drag() {
                    return;
                }
                let Some(files) = hold(&fallen, None, cx) else {
                    return;
                };
                if place.is_hovered_at(event.position, window) {
                    cx.stop_active_drag(window);
                    on_drop(&files, window, cx);
                    cx.stop_propagation();
                }
            });
        },
    );
    div()
        .relative()
        .when(is_over, |place| place.bg(over))
        .on_drag_move::<ExternalPaths>(move |event, _, cx| {
            let is_inside = event.bounds.contains(&event.event.position);
            let files = is_inside.then(|| event.drag(cx).clone());
            hold(&moved, files, cx);
        })
        .on_file_drop_exit(move |_, _, cx| {
            hold(&left, None, cx);
        })
        .child(ends.absolute().size_full())
}

/// Changes the files over the place and gives the ones before. The place draws itself again only when something changed.
fn hold(held: &Held, files: Option<ExternalPaths>, cx: &mut App) -> Option<ExternalPaths> {
    held.update(cx, |held, cx| {
        if *held != files {
            cx.notify();
        }
        std::mem::replace(held, files)
    })
}
