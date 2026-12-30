//! The page of an organization without a group: the three ways to begin.

use gpui::{App, ClickEvent, Div, Entity, ParentElement, SharedString, Styled, Window, div};

use super::JoinForm;
use crate::copies::RestoreForm;
use crate::parts::button::Button;
use crate::parts::heading::section;
use crate::parts::said::said;
use crate::parts::space::{M, XXL};
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{copies, groups, language};
use crate::theme::u;

/// Joining a group, creating one, or going on from a copy.
pub fn start(
    join: Entity<JoinForm>,
    restore: Entity<RestoreForm>,
    create: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let language = language(cx);
    let text = |text: SharedString| div().max_w(u(PROSE)).mb(M).child(said(text));
    div()
        .body()
        .flex()
        .flex_col()
        .gap(XXL)
        .child(
            div()
                .child(section(groups::join_title(language), cx))
                .child(text(groups::why(language).in_sight()))
                .child(join),
        )
        .child(
            div()
                .child(section(groups::create_title(language), cx))
                .child(text(groups::create_who(language).into()))
                .child(div().flex().child(
                    Button::new("open-create", groups::create_title(language)).on_press(create),
                )),
        )
        .child(
            div()
                .child(section(copies::go_on(language), cx))
                .child(restore),
        )
}
