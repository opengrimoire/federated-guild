//! A setting that is on or off.

use gpui::{
    App, ClickEvent, Div, ElementId, Role, SharedString, Stateful, Toggled, Window, div, prelude::*,
};

use crate::parts::focus::{own_focus, place_of};
use crate::theme::{theme, u};

/// Size of the track.
const TRACK: (f32, f32) = (40.0, 24.0);
/// Size of the thumb.
const THUMB: f32 = 18.0;
/// Space between the thumb and the edge of the track.
const SPACE: f32 = 2.0;

/// A control that is on or off. The row around it shows the label, and a screen reader says it.
pub fn switch(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_on: bool,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let colors = theme(cx);
    let id = id.into();
    let selector = id.to_string();
    let focus = own_focus(&id, window, cx);
    let track = div()
        .flex()
        .items_center()
        .when(is_on, Styled::justify_end)
        .w(u(TRACK.0))
        .h(u(TRACK.1))
        .p(u(SPACE))
        .rounded_full()
        .border_1()
        .map(|track| {
            if is_on {
                track.border_color(colors.accent).bg(colors.accent)
            } else {
                track
                    .border_color(colors.rule_strong)
                    .bg(colors.text.opacity(0.1))
            }
        })
        .child(div().size(u(THUMB)).rounded_full().bg(if is_on {
            colors.on_accent
        } else {
            colors.text_2
        }));
    div()
        .id(id)
        .debug_selector(move || selector)
        .relative()
        .flex_none()
        .child(place_of(&focus))
        .role(Role::Switch)
        .aria_label(label)
        .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
        .track_focus(&focus)
        // The line of the focus stands apart from the track, which has the same color when it is on. It takes no space in the row.
        .p(u(SPACE))
        .m(u(-SPACE - 1.0))
        .rounded_full()
        .border_1()
        .border_color(gpui::transparent_black())
        .focus_visible(move |style| style.border_color(colors.select))
        .on_click(press)
        .child(track)
}
