//! Who sees what of a study, and what the others can still find out. Both always stay in sight, because the person decides with them.

use gpui::{App, Role, Text, div, prelude::*};
use guild_app::StudyPage;

use super::asked::line;
use super::part;
use crate::parts::facts::fact;
use crate::parts::said::said;
use crate::parts::space::{S, stack};
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{language, study as words};
use crate::theme::{theme, u};

/// The part of the page with what the server, the organizations and the administrator see.
pub fn sees(study: &StudyPage, cx: &App) -> impl IntoElement + use<> {
    let language = language(cx);
    let colors = &theme(cx);
    let unit = words::unit_words(language, study.content.row);
    let members_see = words::members_see(language, unit);
    let seers = [
        (words::server(language), words::server_sees(language)),
        (words::members(language), members_see),
        (
            words::administrator(language),
            words::administrator_sees(language),
        ),
    ];
    let seers = seers.map(|(who, what)| {
        let what = div().max_w(u(PROSE)).child(said(what.in_sight()));
        line(who, fact(who, what, colors))
    });
    part("sees", words::sees(language), cx)
        .body()
        .child(stack(S).children(seers))
}

/// The part of the page with what no protection hides.
pub fn exposed(study: &StudyPage, cx: &App) -> impl IntoElement + use<> {
    let language = language(cx);
    let row = study.content.row;
    let list = study.exposures.iter().enumerate();
    let list = list.map(|(index, exposure)| {
        let text = words::exposure(language, *exposure, row);
        div()
            .id(("exposure", index))
            .role(Role::ListItem)
            .flex()
            .child(div().flex_none().w(u(16.0)).child("•"))
            .child(
                div()
                    .min_w_0()
                    .child(Text::new("text".into(), text.in_sight())),
            )
    });
    let name = words::exposed(language);
    part("exposed", name, cx).body().child(
        stack(S)
            .id("exposures")
            .role(Role::List)
            .aria_label(name)
            .max_w(u(PROSE))
            .children(list),
    )
}
