//! Who takes part in a study.

use gpui::{App, Div, SharedString, div, prelude::*};
use guild_app::StudyPage;

use super::asked::line;
use super::strong;
use crate::format::count;
use crate::parts::cut::cut;
use crate::parts::facts::fact;
use crate::parts::members::members;
use crate::parts::said::said;
use crate::parts::space::{L, S, XS, stack};
use crate::parts::style::TextStyles;
use crate::texts::{Language, language, study as words};
use crate::theme::theme;

/// Who takes part in one line: how many organizations, and of which group.
pub fn people_line(study: &StudyPage, invited: usize, language: Language) -> SharedString {
    let names = study.participants.as_ref().or(study.asked.as_ref());
    let organizations = names.map_or(invited, Vec::len);
    words::people_line(language, organizations, &study.group_name).into()
}

/// The group, its server and the names of the organizations.
pub fn people(study: &StudyPage, cx: &App) -> Div {
    let language = language(cx);
    let colors = &theme(cx);
    let known = match (&study.participants, &study.asked) {
        (Some(names), _) => Some((words::participants(language, count(names.len())), names)),
        (None, Some(names)) => Some((words::invited(language, count(names.len())), names)),
        (None, None) => None,
    };
    let list = match known {
        Some((title, names)) => div().child(strong(said(title))).child(
            div()
                .mt(XS)
                .text_color(colors.text_2)
                .child(members(names, language)),
        ),
        None => div()
            .text_color(colors.text_2)
            .child(said(words::unknown_people(language))),
    };
    div()
        .child(
            stack(S)
                .child(line(
                    "group",
                    fact(
                        words::group(language),
                        cut("group-name", study.group_name.clone()),
                        colors,
                    ),
                ))
                .child(line(
                    "server",
                    fact(
                        words::server(language),
                        cut("server-address", study.server.clone()),
                        colors,
                    ),
                )),
        )
        .child(list.mt(L))
}
