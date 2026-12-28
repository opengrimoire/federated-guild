//! A problem in a sentence.

use gpui::{App, Div, ParentElement, SharedString, Styled, div};

use crate::assets::Icon;
use crate::parts::icon::icon;
use crate::parts::style::TextStyles;
use crate::theme::{theme, u};

/// A problem in a sentence. The icon has the color, so the text stays easy to read.
pub fn problem(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex()
        .gap(u(8.0))
        .body()
        .child(icon(Icon::Warning).mt(u(2.0)).text_color(theme(cx).problem))
        .child(div().flex_1().min_w_0().child(text.into()))
}
