//! What the study asks for, each thing with the place of the file that has it.

use gpui::{App, Div, Entity, SharedString, Window, div, prelude::*};

use super::FilePage;
use super::asked::asked;
use super::columns::Columns;
use super::date::date;
use super::findings::{Found, Place};
use super::number::number;
use super::segment::segment;
use crate::parts::heading::at_line;
use crate::parts::space::M;
use crate::texts::{file, language};

/// One row for the date, one for each field and one for each list of categories of the study. Each row has what the app found about it.
pub fn sources(
    found: &Found,
    columns: &Columns,
    page: &FilePage,
    entity: &Entity<FilePage>,
    window: &Window,
    cx: &App,
) -> Div {
    let language = language(cx);
    let (file, study) = (found.file, found.study);
    // The findings stand below the answer, and above the texts of a list of categories, which can be many.
    let with_found = |place: &Place, answer: Div, texts: Option<gpui::AnyElement>| {
        let found = found.show(place, page, entity, cx);
        div()
            .child(answer)
            .children(found.map(|found| found.mt(M)))
            .children(texts.map(|texts| div().mt(M).child(texts)))
    };
    let in_place = |row: gpui::Stateful<Div>, place: &Place| {
        row.when_some(page.place(place), |row, focus| row.track_focus(focus))
    };
    let place = Place::Date;
    let answer = date(file, columns, page.parts.as_ref(), entity, cx);
    let when = asked(
        ("date", 0),
        file::date(language),
        None,
        None,
        with_found(&place, answer, None),
        window,
        cx,
    );
    let when = in_place(when, &place);
    let fields = study.fields.iter().enumerate().map(|(number_of, field)| {
        let note = |note: &String| (!note.is_empty()).then(|| SharedString::from(note));
        let factor = page.factors.get(&field.id);
        let place = Place::Field(field.id.clone());
        let answer = number(file, columns, field, factor, entity, cx);
        let row = asked(
            ("field", number_of),
            field.label.clone(),
            note(&field.meaning),
            note(&field.unit),
            with_found(&place, answer, None),
            window,
            cx,
        );
        in_place(row, &place)
    });
    let segments = study.segments.iter().enumerate().map(|(number_of, list)| {
        let place = Place::Segment(list.id.clone());
        let (answer, texts) = segment(found, columns, list, page, entity, cx);
        let row = asked(
            ("segment", number_of),
            list.label.clone(),
            None,
            None,
            with_found(&place, answer, texts),
            window,
            cx,
        );
        in_place(row, &place)
    });
    // The first row stands right below the line of the heading.
    at_line().child(when).children(fields).children(segments)
}
