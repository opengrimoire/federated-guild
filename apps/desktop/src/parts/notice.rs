//! A quiet line with one action at most.

use gpui::{App, Div, ElementId, ParentElement, SharedString, Stateful, Styled, div, prelude::*};

use crate::parts::button::Button;
use crate::parts::said::said;
use crate::parts::space::{M, S};
use crate::parts::style::TextStyles;
use crate::theme::{theme, u};

/// The least width of the text. With less room the button goes under it.
const TEXT_LEAST: f32 = 240.0;

/// One line of text, with a button at the right when there is something to do about it, such as a reminder. It is not for a problem: a problem keeps its own part.
pub fn notice(
    text: impl Into<SharedString>,
    action: impl Into<Option<Button>>,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme(cx);
    let text = text.into();
    div()
        .id(ElementId::Name(text.clone()))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(M)
        .gap_y(S)
        .px(M)
        .py(S)
        .rounded(u(6.0))
        .border_1()
        .border_color(colors.rule)
        .body()
        .text_color(colors.text_2)
        .child(
            div()
                .flex_grow_1()
                .flex_basis(u(TEXT_LEAST))
                .min_w_0()
                .child(said(text)),
        )
        .children(
            action
                .into()
                .map(|action| div().flex().flex_none().ml_auto().child(action)),
        )
}
