//! Names with their values, one below the other.

use gpui::{
    Div, ElementId, FontWeight, IntoElement, ParentElement, SharedString, Stateful, Text, div,
    prelude::*,
};

use crate::parts::said::said;
use crate::parts::space::{XS, XXL, stack};
use crate::parts::style::{LABEL, LINE, SMALL_CONTROL, TextStyles};
use crate::theme::{Theme, u};

/// The least width of the values beside their names. With less space they go below them.
const VALUES: f32 = 200.0;

/// One name with its value.
pub fn fact(
    name: impl Into<SharedString>,
    value: impl IntoElement,
    colors: &Theme,
) -> Stateful<Div> {
    let name = name.into();
    named(name.clone(), said(name), value, colors)
}

/// A label with its value at the right.
fn named(
    id: SharedString,
    label: impl IntoElement,
    value: impl IntoElement,
    colors: &Theme,
) -> Stateful<Div> {
    div()
        .id(ElementId::Name(id))
        .flex()
        .flex_wrap()
        .gap_x(XXL)
        .child(
            div()
                .flex_none()
                .w(u(LABEL))
                .text_color(colors.text_2)
                .child(label),
        )
        .child(
            div()
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .flex_basis(u(VALUES))
                .min_w_0()
                .child(value),
        )
}

/// One name with a list whose rows have small buttons. The name stands in one line with the first row.
pub fn fact_with_buttons(
    name: impl Into<SharedString>,
    rows: impl IntoElement,
    colors: &Theme,
) -> Stateful<Div> {
    // A row with a button is higher than a line of text, so the name is in the middle of the same height.
    let above = (SMALL_CONTROL - LINE) / 2.0;
    let name = name.into();
    let label = div().pt(u(above)).child(said(name.clone()));
    named(name, label, rows, colors)
}

/// A list of names with their values. The first value is the one that the others describe.
pub fn facts(list: impl IntoIterator<Item = (&'static str, SharedString)>, colors: &Theme) -> Div {
    let lines = list.into_iter().enumerate().map(|(index, (name, value))| {
        let value = div()
            .when(index == 0, |value| value.font_weight(FontWeight::SEMIBOLD))
            .child(Text::new("value".into(), value));
        fact(name, value, colors)
    });
    stack(XS).body().children(lines)
}
