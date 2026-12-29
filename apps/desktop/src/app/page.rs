//! What each page has around its content.

use gpui::{Action, App, Div, IntoElement, ParentElement, SharedString, Styled, div};

use super::keys::Back;
use crate::assets::Icon;
use crate::parts::button::{Button, Look};
use crate::parts::heading::{question, title};
use crate::texts::{common, language};
use crate::theme::u;

/// Largest width of the content.
const WIDTH: f32 = 896.0;

/// The content of a page, with the space around it.
pub fn page(content: impl IntoElement) -> Div {
    div()
        .px(u(20.0))
        .pt(u(24.0))
        .pb(u(32.0))
        .child(div().max_w(u(WIDTH)).child(content))
}

/// A page inside its area, with the way back and its name.
pub fn step(name: impl Into<SharedString>, content: impl IntoElement, cx: &App) -> Div {
    inner(title(name), 24.0, content, cx)
}

/// The page of a study, with the way back and its question.
pub fn asks(text: impl Into<SharedString>, content: impl IntoElement, cx: &App) -> Div {
    inner(question(text), 8.0, content, cx)
}

fn inner(name: impl IntoElement, below: f32, content: impl IntoElement, cx: &App) -> Div {
    // The picture stands on the line of the texts, and the button has its space and its edge around it.
    let back = Button::new("back", common::back(language(cx)))
        .with_icon(Icon::Back)
        .look(Look::Plain)
        .on_press(|_, window, cx| window.dispatch_action(Back.boxed_clone(), cx));
    page(
        div()
            .child(div().flex().mb(u(4.0)).ml(u(-9.0)).child(back))
            .child(name)
            .child(div().mt(u(below)).child(content)),
    )
    .pt(u(12.0))
}
