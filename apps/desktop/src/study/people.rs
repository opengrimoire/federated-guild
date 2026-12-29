//! Who takes part in a study.

use gpui::{App, div, prelude::*};
use guild_app::StudyPage;

use super::asked::line;
use super::{part, strong};
use crate::format::count;
use crate::parts::cut::cut;
use crate::parts::facts::fact;
use crate::parts::members::members;
use crate::parts::said::said;
use crate::parts::space::{L, S, XS, stack};
use crate::parts::style::TextStyles;
use crate::texts::{language, study as words};
use crate::theme::theme;

/// The part of the page with the group, its server and the names of the organizations.
pub fn people(study: &StudyPage, cx: &App) -> impl IntoElement + use<> {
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
    part("people", words::people(language), cx)
        .body()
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
