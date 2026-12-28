//! Names with their values, one below the other.

use gpui::{
    Div, ElementId, FontWeight, IntoElement, ParentElement, SharedString, Stateful, Text, div,
    prelude::*,
};

use crate::parts::said::said;
use crate::parts::style::TextStyles;
use crate::theme::{Theme, u};

/// Width of the names.
const NAMES: f32 = 144.0;
/// The least width of the values. With less space they go below their names.
const VALUES: f32 = 200.0;

/// One name with its value.
pub fn fact(
    name: impl Into<SharedString>,
    value: impl IntoElement,
    colors: &Theme,
) -> Stateful<Div> {
    let name = name.into();
    div()
        .id(ElementId::Name(name.clone()))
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
        .child(div().flex_1().min_w(u(VALUES)).child(value))
}

/// A list of names with their values. The first value is the one that the others describe.
pub fn facts(list: impl IntoIterator<Item = (&'static str, SharedString)>, colors: &Theme) -> Div {
    let lines = list.into_iter().enumerate().map(|(index, (name, value))| {
        let value = div()
            .when(index == 0, |value| value.font_weight(FontWeight::SEMIBOLD))
            .child(Text::new("value".into(), value));
        fact(name, value, colors)
    });
    div().body().flex().flex_col().gap(u(4.0)).children(lines)
}
