//! What a study asks for: its numbers, its groups, its time and what stays hidden.

use gpui::{App, Div, SharedString, Text, div, prelude::*};
use guild_study::{Field, RowUnit, Study};

use crate::format::{count, list, period};
use crate::parts::detail::paragraphs;
use crate::parts::facts::fact;
use crate::parts::said::said;
use crate::parts::space::{S, stack};
use crate::parts::style::TextStyles;
use crate::texts::{Language, language, study as words};
use crate::theme::theme;

/// The rules about one number, as sentences in one line.
fn rules(field: &Field, row: RowUnit, language: Language) -> SharedString {
    let [low, high] = words::limits(field);
    let high = words::with_unit(&high, &field.unit);
    let mark = if field.commercial {
        words::commercial(language)
    } else {
        words::not_commercial(language)
    };
    let sentences = [
        Some(words::accepted(language, low, high)),
        Some(words::row(language, row).to_owned()),
        words::combine(language, row, field.combine).map(str::to_owned),
        Some(mark.to_owned()),
    ];
    let sentences = sentences.into_iter().flatten();
    let sentences: Vec<String> = sentences.map(|sentence| sentence + ".").collect();
    sentences.join(" ").into()
}

/// What the study asks for in one line: its numbers and its time.
pub fn asked_line(study: &Study, language: Language) -> SharedString {
    let fields: Vec<&str> = study.fields.iter().map(|field| &*field.label).collect();
    let times = words::times(
        language,
        study.first_period.unit(),
        period(language, study.first_period),
        period(language, study.last_period),
    );
    words::asked_line(language, list(language, &fields), times).into()
}

/// What the study asks for, with the rules of each number.
pub fn asked(study: &Study, cx: &App) -> Div {
    let language = language(cx);
    let colors = &theme(cx);
    let fields = study.fields.iter().enumerate().map(|(index, field)| {
        let meaning = (!field.meaning.is_empty())
            .then(|| div().child(Text::new("meaning".into(), field.meaning.clone().into())));
        let rules = div()
            .note()
            .text_color(colors.text_2)
            .child(Text::new("rules".into(), rules(field, study.row, language)));
        let about = div().children(meaning).child(rules);
        line(("field", index), fact(field.label.clone(), about, colors))
    });
    let segments = study.segments.iter().enumerate().map(|(index, segment)| {
        let levels: Vec<&str> = segment.levels.iter().map(|level| &*level.label).collect();
        let levels = Text::new("levels".into(), levels.join(", ").into());
        line(
            ("segment", index),
            fact(segment.label.clone(), levels, colors),
        )
    });
    let times = words::times(
        language,
        study.first_period.unit(),
        period(language, study.first_period),
        period(language, study.last_period),
    );
    let hidden = words::enough(
        language,
        study.row,
        count(study.rules.min_organizations),
        count(study.rules.min_rows),
    );
    stack(S)
        .children(fields)
        .children(segments)
        .child(line(
            "time",
            fact(words::time(language), said(times), colors),
        ))
        .child(line(
            "hidden",
            fact(words::hidden(language), paragraphs(&hidden), colors),
        ))
}

/// One line of the facts. Two parts of a study can have the same name, so each line has its own identity.
pub fn line(id: impl Into<gpui::ElementId>, fact: impl IntoElement) -> impl IntoElement {
    let line: Div = div();
    line.id(id).child(fact)
}
