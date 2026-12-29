//! The state of a study: what it is, why, and what comes next.

use gpui::{App, SharedString, Text, div, prelude::*};
use guild_app::StudyLine;

use super::strong;
use crate::parts::news::news;
use crate::parts::space::XS;
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{faults, language, studies};
use crate::theme::{theme, u};

/// The state of a study with its sentences. A screen reader says it when it changes.
pub fn state(line: &StudyLine, now: i64, cx: &App) -> impl IntoElement + use<> {
    let language = language(cx);
    let colors = theme(cx);
    let situation: SharedString = studies::situation(language, line, now).into();
    let reason = studies::reason(language, line.situation).map(str::to_owned);
    let sentences = reason
        .into_iter()
        .chain(studies::next(language, line, now))
        .enumerate()
        .map(|(index, sentence)| {
            div()
                .mt(XS)
                .child(Text::new(("sentence", index).into(), sentence.into()))
        });
    let trouble = line.fault.as_ref().map(|fault| {
        let trouble = faults::trouble(language, fault);
        div()
            .mt(XS)
            .text_color(colors.text_2)
            .child(Text::new("trouble".into(), trouble.into()))
    });
    div()
        .body()
        .max_w(u(PROSE))
        .child(strong(news("situation", Some(situation))))
        .children(sentences)
        .children(trouble)
}
