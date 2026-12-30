//! A row of a form: a name, a hint of a few words and the control.

use gpui::{App, Div, IntoElement, ParentElement, Styled, div, prelude::*};

use crate::parts::style::TextStyles;
use crate::theme::{theme, u};

/// A setting with its control: in one line, or below the name when there is less room.
pub fn setting(
    name: &'static str,
    hint: impl IntoElement,
    control: impl IntoElement,
    is_wide: bool,
    cx: &App,
) -> Div {
    div()
        .flex()
        .map(|row| {
            if is_wide {
                row.items_center().justify_between().gap(u(16.0))
            } else {
                row.flex_col().gap(u(6.0))
            }
        })
        .p(u(4.0))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(u(2.0))
                // The control says this name to a screen reader.
                .child(name)
                .child(div().note().text_color(theme(cx).text_2).child(hint)),
        )
        .child(div().flex().flex_none().gap(u(6.0)).child(control))
}
