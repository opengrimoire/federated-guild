//! The title bar of the window.

use gpui::{App, Div, IntoElement, ParentElement, Window, div, prelude::*, px};

use crate::parts::frame::{moves_window, round_bottom_as_window, window_buttons};
use crate::theme::{theme, u};

/// Height of the title bar.
const HEIGHT: f32 = 34.0;
/// Part of the title bar that always moves the window.
const SPACE: f32 = 32.0;
/// Radius of the page below the title bar.
const PAGE_RADIUS: f32 = 8.0;

/// The title bar.
pub fn bar(window: &Window, cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(HEIGHT))
        .px(u(6.0))
        .child(
            moves_window(div().id("title-space"))
                .flex_1()
                .h_full()
                .min_w(u(SPACE)),
        )
        .child(window_buttons(window, cx))
}

/// The page below the title bar.
pub fn page(content: impl IntoElement, window: &Window, cx: &App) -> Div {
    let colors = theme(cx);
    round_bottom_as_window(div(), window)
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .overflow_hidden()
        .rounded_t(u(PAGE_RADIUS))
        .border_t_1()
        .border_color(colors.rule)
        .bg(colors.surface)
        .child(content)
}
