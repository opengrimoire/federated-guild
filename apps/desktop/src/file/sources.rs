//! What the study asks for, each thing with the place of the file that has it.

use gpui::{App, Div, Entity, SharedString, Window, div, prelude::*};

use super::FilePage;
use super::asked::asked;
use super::columns::Columns;
use super::date::date;
use super::findings::{Found, Place};
use super::number::number;
use super::segment::segment;
use crate::texts::{file, language};
use crate::theme::u;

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
    // The findings stand below the answer. A list of categories has them above, because its texts can be many.
    let with_found = |place: &Place, answer: Div, is_above: bool| {
        let found = found.show(place, page, entity, cx);
        let (above, below) = if is_above {
            (found.map(|found| found.mb(u(12.0))), None)
        } else {
            (None, found.map(|found| found.mt(u(12.0))))
        };
        div().children(above).child(answer).children(below)
    };
    let in_place = |row: gpui::Stateful<Div>, place: &Place| {
        row.when_some(page.place(place), |row, focus| row.track_focus(focus))
    };
    let place = Place::Date;
    let answer = date(file, columns, page.parts.as_ref(), entity, cx);
    let when = asked(
        ("date", 0),
        file::date(language),
        [],
        with_found(&place, answer, false),
        window,
        cx,
    );
    let when = in_place(when, &place);
    let fields = study.fields.iter().enumerate().map(|(number_of, field)| {
        let notes = [&field.meaning, &field.unit].into_iter();
        let notes = notes.filter(|note| !note.is_empty());
        let factor = page.factors.get(&field.id);
        let place = Place::Field(field.id.clone());
        let answer = number(file, columns, field, factor, entity, cx);
        let row = asked(
            ("field", number_of),
            field.label.clone(),
            notes.map(SharedString::from).collect::<Vec<_>>(),
            with_found(&place, answer, false),
            window,
            cx,
        );
        in_place(row, &place)
    });
    let segments = study.segments.iter().enumerate().map(|(number_of, list)| {
        let place = Place::Segment(list.id.clone());
        let answer = segment(found, columns, list, page, entity, cx);
        let row = asked(
            ("segment", number_of),
            list.label.clone(),
            [],
            with_found(&place, answer, true),
            window,
            cx,
        );
        in_place(row, &place)
    });
    // The first row stands right below the line of the heading.
    div()
        .mt(u(-12.0))
        .child(when)
        .children(fields)
        .children(segments)
}
