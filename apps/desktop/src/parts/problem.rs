//! A problem in one or two lines, with its cause behind a question mark.

use gpui::{App, Div, ElementId, ParentElement, SharedString, Stateful, Styled, div};

use crate::assets::Icon;
use crate::parts::help::{Help, help};
use crate::parts::icon::icon;
use crate::parts::news::silent_news;
use crate::parts::space::{S, XS, line};
use crate::parts::style::{TextStyles, on_first_line};
use crate::texts::faults::Said;
use crate::theme::theme;

/// A problem in one or two lines. A screen reader says it when it appears. The icon has the color, so the text stays easy to read.
pub fn problem(said: impl Into<Said>, cx: &App) -> Stateful<Div> {
    let said = said.into();
    let text = said.lines();
    silent_news(ElementId::Name(text.clone()), text)
        .max_w_full()
        .flex()
        .gap(S)
        .body()
        .child(on_first_line(
            icon(Icon::Warning).text_color(theme(cx).problem),
        ))
        .child(in_lines(&said))
}

/// The lines of a problem without the icon, and the mark that opens its cause.
pub(super) fn in_lines(said: &Said) -> Div {
    line(XS)
        .items_start()
        .flex_1()
        .min_w_0()
        .child(div().min_w_0().child(said.lines()))
        .children(cause(said))
}

/// The mark that opens the cause of a problem.
pub fn cause(said: &Said) -> Option<Help> {
    let cause = said.cause.clone()?;
    // Two problems can be in sight, and each one has its own mark.
    let id = (ElementId::Name(said.lines()), "cause");
    Some(help(id, cause))
}

/// The lines and the cause as one text, for a screen reader at a control.
pub(super) fn whole(said: &Said) -> SharedString {
    match &said.cause {
        Some(cause) => format!("{} {}", said.lines(), cause.in_one_line()).into(),
        None => said.lines(),
    }
}
