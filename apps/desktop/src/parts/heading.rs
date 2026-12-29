//! The names of a page and of its parts.

use gpui::{App, Div, ElementId, Role, SharedString, Stateful, div, prelude::*};

use crate::parts::style::TextStyles;
use crate::theme::{theme, u};

/// Space below the line of a section.
const BELOW: f32 = 12.0;
/// Space below a section without a line.
const BELOW_PLAIN: f32 = 8.0;

fn heading(text: SharedString, level: usize) -> Stateful<Div> {
    div()
        .id(ElementId::Name(text.clone()))
        .role(Role::Heading)
        .aria_level(level)
        .aria_label(text.clone())
        .min_w_0()
        .child(text)
}

/// The name of a page.
pub fn title(text: impl Into<SharedString>) -> Stateful<Div> {
    heading(text.into(), 1).title()
}

/// The question of a study, which is the name of its page.
pub fn question(text: impl Into<SharedString>) -> Stateful<Div> {
    heading(text.into(), 1).question()
}

/// The name of a part of a page, with a line below it.
pub fn section(text: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    heading(text.into(), 2)
        .section()
        .mb(u(BELOW))
        .pb(u(6.0))
        .border_b_1()
        .border_color(theme(cx).rule_strong)
}

/// The name of a small part, such as a group of settings.
pub fn small(text: impl Into<SharedString>) -> Stateful<Div> {
    heading(text.into(), 3)
        .body()
        .font_weight(gpui::FontWeight::SEMIBOLD)
}

/// The name of a part of a page without a line below it. The part has its own edge.
pub fn plain_section(text: impl Into<SharedString>) -> Stateful<Div> {
    heading(text.into(), 2).section().mb(u(BELOW_PLAIN))
}

/// A place for rows that bring their own space. The first row starts at the line of the section above it.
pub fn at_line() -> Div {
    div().mt(u(-BELOW))
}
