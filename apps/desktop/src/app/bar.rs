//! The title bar of the window.

use gpui::{App, Div, IntoElement, ParentElement, Window, div, prelude::*, px};

use crate::app::choices::choices;
use crate::app::keys::OpenSettings;
use crate::app::tabs::Space;
use crate::app::toggle_theme;
use crate::assets::Icon;
use crate::parts::button::{Button, Look};
use crate::parts::frame::{moves_window, round_bottom_as_window, window_buttons};
use crate::parts::space::{S, XS};
use crate::texts::{common, language, settings};
use crate::theme::{is_dark, theme, u};

/// Height of the title bar.
const HEIGHT: f32 = 34.0;
/// Part of the title bar that always moves the window, and what is left of it in the smallest one.
const SPACE: f32 = 32.0;
const LEAST_SPACE: f32 = 4.0;
/// Radius of the page below the title bar.
const PAGE_RADIUS: f32 = 8.0;

/// The title bar with the tabs.
pub fn bar(tabs: impl IntoElement, window: &Window, cx: &App) -> Div {
    let has_space = Space::in_window(window) > Space::Least;
    let is_dark = is_dark(choices(cx).theme, window.appearance());
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(HEIGHT))
        .px(S)
        .child(tabs)
        .child(
            moves_window(div().id("title-space"))
                .flex_1()
                .h_full()
                .min_w(u(if has_space { SPACE } else { LEAST_SPACE })),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(XS)
                .when(has_space, |buttons| {
                    let icon = if is_dark { Icon::Sun } else { Icon::Moon };
                    buttons.child(
                        Button::icon("theme", icon, settings::theme(language(cx)))
                            .look(Look::Frame)
                            .on_press(|_, window, cx| toggle_theme(window, cx)),
                    )
                })
                .child(
                    Button::icon(
                        "open-settings",
                        Icon::Settings,
                        common::settings(language(cx)),
                    )
                    .look(Look::Frame)
                    .on_press(|_, window, cx| {
                        window.dispatch_action(Box::new(OpenSettings), cx);
                    }),
                )
                .child(window_buttons(window, cx)),
        )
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
