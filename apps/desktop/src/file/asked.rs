//! One thing that the study asks for, beside the place where the person says where the file has it.

use gpui::{App, Div, IntoElement, Role, SharedString, Stateful, Window, div, prelude::*};

use crate::parts::heading::small;
use crate::parts::said::said;
use crate::parts::select::Select;
use crate::parts::space::{L, M, S, XXL};
use crate::parts::style::TextStyles;
use crate::theme::{ROOT, theme, u};

/// From this width of the window on, the name stands beside the answer.
const WIDE: f32 = 712.0;
/// Width of the name beside the answer.
const NAME: f32 = 192.0;
/// Usual width of a small choice below the main one, and its largest width.
const CHOICE: (f32, f32) = (200.0, 288.0);

/// A row with the name of what the study asks, what the study says about it, and the answer of the person.
pub fn asked(
    id: (&'static str, usize),
    label: impl Into<SharedString>,
    notes: impl IntoIterator<Item = SharedString>,
    answer: impl IntoElement,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme(cx);
    let label = label.into();
    let is_wide = window.viewport_size().width / window.rem_size() * ROOT >= WIDE;
    let notes = notes
        .into_iter()
        .map(|note| div().note().text_color(colors.text_2).child(said(note)));
    let name = div().min_w_0().child(small(label.clone())).children(notes);
    let answer = div().min_w_0().child(answer);
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(label)
        .py(L)
        .border_b_1()
        .border_color(colors.rule)
        .map(|row| {
            if is_wide {
                row.flex()
                    .gap(XXL)
                    .child(name.w(u(NAME)).flex_none())
                    .child(answer.flex_1())
            } else {
                row.child(name).child(answer.mt(S))
            }
        })
}

/// The answer of one row: the main choice, and below it what the file has there and the smaller choices.
pub fn answer<T: Clone + PartialEq + 'static>(
    main: Select<T>,
    examples: Option<SharedString>,
    more: Vec<gpui::AnyElement>,
    cx: &App,
) -> Div {
    let examples = examples.map(|text| div().note().text_color(theme(cx).text_2).child(said(text)));
    let more = (!more.is_empty()).then(|| {
        let choices = more.into_iter().map(|control| {
            div()
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .flex_basis(u(CHOICE.0))
                .max_w(u(CHOICE.1))
                .min_w_0()
                .child(control)
        });
        div().flex().flex_wrap().gap(L).children(choices)
    });
    div()
        .child(div().max_w(u(CHOICE.1 * 2.0)).child(main))
        .children(examples.map(|examples| div().mt(S).child(examples)))
        .children(more.map(|more| more.mt(M)))
}
