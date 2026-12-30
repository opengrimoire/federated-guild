//! One thing that the study asks for, beside the place where the person says where the file has it.

use gpui::{App, Div, IntoElement, Role, SharedString, Stateful, Window, div, prelude::*};

use crate::parts::heading::small;
use crate::parts::help::help;
use crate::parts::said::said;
use crate::parts::select::Select;
use crate::parts::space::{L, M, S, XL, line};
use crate::parts::style::TextStyles;
use crate::theme::{ROOT, theme, u};

/// From this width of the window on, the name stands beside the answer.
const WIDE: f32 = 712.0;
/// Width of the name beside the answer.
const NAME: f32 = 192.0;
/// Usual width of a choice, and its largest width.
const CHOICE: (f32, f32) = (200.0, 288.0);
/// The least width of the examples beside the main choice. With less room they go below it.
const EXAMPLES: f32 = 160.0;

/// A row with the name of what the study asks and the answer of the person. What the study means by the name is behind a question mark, and its unit stands below the name.
pub fn asked(
    id: (&'static str, usize),
    label: impl Into<SharedString>,
    meaning: Option<SharedString>,
    unit: Option<SharedString>,
    answer: impl IntoElement,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme(cx);
    let label = label.into();
    let is_wide = window.viewport_size().width / window.rem_size() * ROOT >= WIDE;
    let meaning = meaning.map(|meaning| help("meaning", meaning));
    let unit = unit.map(|unit| div().note().text_color(colors.text_2).child(said(unit)));
    let name = div()
        .min_w_0()
        .child(
            line(S)
                .items_center()
                .child(small(label.clone()))
                .children(meaning),
        )
        .children(unit);
    let answer = div().min_w_0().child(answer);
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(label)
        .py(M)
        .border_b_1()
        .border_color(colors.rule)
        .map(|row| {
            if is_wide {
                row.flex()
                    .gap(XL)
                    .child(name.w(u(NAME)).flex_none())
                    .child(answer.flex_1())
            } else {
                row.child(name).child(answer.mt(S))
            }
        })
}

/// The answer of one row: the main choice with what the file has there beside it, and below them the smaller choices.
pub fn answer<T: Clone + PartialEq + 'static>(
    main: Select<T>,
    examples: Option<SharedString>,
    more: Vec<gpui::AnyElement>,
    cx: &App,
) -> Div {
    let examples = examples.map(|text| {
        div()
            .flex_1()
            .min_w(u(EXAMPLES))
            .note()
            .text_color(theme(cx).text_2)
            .child(said(text))
    });
    let choice = |control: gpui::AnyElement| {
        div()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(u(CHOICE.0))
            .max_w(u(CHOICE.1))
            .min_w_0()
            .child(control)
    };
    let more = (!more.is_empty()).then(|| {
        div()
            .flex()
            .flex_wrap()
            .gap(L)
            .children(more.into_iter().map(choice))
    });
    div()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(L)
                .gap_y(S)
                .child(choice(main.into_any_element()))
                .children(examples),
        )
        .children(more.map(|more| more.mt(M)))
}
