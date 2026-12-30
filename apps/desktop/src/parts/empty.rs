//! A list without content.

use gpui::{App, Div, ParentElement, SharedString, Styled, div};

use crate::parts::button::Button;
use crate::parts::said::said;
use crate::parts::space::{M, stack};
use crate::parts::style::TextStyles;
use crate::theme::theme;

/// One line that says that a list has nothing, with at most one button for what a person can do about it.
pub fn empty(text: impl Into<SharedString>, action: Option<Button>, cx: &App) -> Div {
    stack(M)
        .items_start()
        .body()
        .child(div().text_color(theme(cx).text_2).child(said(text)))
        .children(action)
}
