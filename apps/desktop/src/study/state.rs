//! The state of a study: what it is, why, and what comes next.

use gpui::{App, Div, SharedString, Text, div, prelude::*};
use guild_app::StudyLine;

use super::strong;
use crate::parts::help::help;
use crate::parts::news::news;
use crate::parts::space::{S, XS, stack};
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{faults, language, studies};
use crate::theme::{theme, u};

/// The sentences of the state of a study. The first one is the state itself, for a page that says it nowhere else. A screen reader says it when it changes.
pub fn state(line: &StudyLine, situation: Option<SharedString>, now: i64, cx: &App) -> Option<Div> {
    let language = language(cx);
    let colors = theme(cx);
    let reason = studies::reason(language, line.situation);
    let mut more = studies::more(language, line, now).map(|more| help("more", more));
    let sentences: Vec<_> = reason
        .into_iter()
        .chain(studies::next(language, line, now))
        .enumerate()
        .map(|(index, sentence)| {
            let text = Text::new(("sentence", index).into(), sentence.in_sight());
            // The rest about a study that runs is behind a mark beside its first line.
            div()
                .flex()
                .items_center()
                .gap(S)
                .child(div().min_w_0().child(text))
                .children(more.take())
        })
        .collect();
    let trouble = line.fault.as_ref().map(|fault| {
        let trouble = faults::trouble(language, fault);
        div()
            .text_color(colors.text_2)
            .child(Text::new("trouble".into(), trouble.in_sight()))
    });
    if situation.is_none() && sentences.is_empty() && trouble.is_none() {
        return None;
    }
    let situation = situation.map(|text| strong(news("situation", Some(text))));
    Some(
        stack(XS)
            .body()
            .max_w(u(PROSE))
            .children(situation)
            .children(sentences)
            .children(trouble),
    )
}
