//! A menu that opens beside its control.

use gpui::{
    Anchor, App, Div, ParentElement, Stateful, Styled, Window, anchored, deferred, div, point,
    prelude::*, px,
};

use crate::parts::dialog::LARGEST_PART;
use crate::theme::{theme, u};

/// Layer of a popup, which can be on a dialog.
pub const POPUP: usize = 3;
/// Space between a popup and its control.
pub const SPACE: f32 = 6.0;
/// Space around the lines of a popup. Its scrollbar is there.
pub const EDGE: f32 = 6.0;
/// Space between a popup and the edge of the window.
const MARGIN: f32 = 16.0;

/// Where a popup opens, next to its control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Below its left side.
    Left,
    /// Below its right side.
    Right,
}

/// A popup below its control, over everything else. The control needs a relative position.
///
/// A press outside of it only closes it. If the press also reached the control, it would open the popup again.
pub fn popup(
    menu: Stateful<Div>,
    side: Side,
    close: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> Div {
    let colors = theme(cx);
    let size = window.viewport_size();
    let scale = window.rem_size() / px(crate::theme::ROOT);
    div()
        .absolute()
        .top_full()
        .map(|place| match side {
            Side::Left => place.left_0(),
            Side::Right => place.right_0(),
        })
        .child(
            deferred(
                anchored().position(point(px(0.0), px(0.0))).child(
                    div()
                        .occlude()
                        .w(size.width)
                        .h(size.height)
                        .on_any_mouse_down(move |_, window, cx| {
                            cx.stop_propagation();
                            close(window, cx);
                        }),
                ),
            )
            .with_priority(POPUP),
        )
        .child(
            deferred(
                anchored()
                    .anchor(match side {
                        Side::Left => Anchor::TopLeft,
                        Side::Right => Anchor::TopRight,
                    })
                    .offset(point(px(0.0), px(SPACE * scale)))
                    .snap_to_window_with_margin(px(MARGIN))
                    .child(
                        menu.occlude()
                            .max_w(size.width * LARGEST_PART)
                            .p(u(EDGE))
                            .rounded(u(8.0))
                            .border_1()
                            .border_color(colors.rule)
                            .bg(colors.raised)
                            .text_color(colors.text)
                            .shadow_md(),
                    ),
            )
            .with_priority(POPUP + 1),
        )
}
