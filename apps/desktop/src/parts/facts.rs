//! Names with their values, one below the other.

use gpui::{Div, FontWeight, InteractiveElement, ParentElement, SharedString, Styled, Text, div};

use crate::parts::said::said;
use crate::parts::style::TextStyles;
use crate::theme::{Theme, u};

/// Width of the names.
const NAMES: f32 = 144.0;
/// The least width of the values. With less space they go below their names.
const VALUES: f32 = 200.0;

/// A list of names with their values. The first value is the one that the others describe.
pub fn facts(list: impl IntoIterator<Item = (&'static str, SharedString)>, colors: &Theme) -> Div {
    let lines = list.into_iter().enumerate().map(|(index, (name, value))| {
        let value = div()
            .flex_1()
            .min_w(u(VALUES))
            .font_weight(if index == 0 {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .child(Text::new("value".into(), value));
        div()
            .id(name)
            .flex()
            .flex_wrap()
            .gap_x(u(32.0))
            .child(
                div()
                    .flex_none()
                    .w(u(NAMES))
                    .text_color(colors.text_2)
                    .child(said(name)),
            )
            .child(value)
    });
    div().body().flex().flex_col().gap(u(4.0)).children(lines)
}
