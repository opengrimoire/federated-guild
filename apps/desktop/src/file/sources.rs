//! What the study asks for, each thing with the place of the file that has it.

use gpui::{App, Div, Entity, ParentElement, SharedString, Styled, Window, div};
use guild_app::FileView;
use guild_study::Study;

use super::FilePage;
use super::asked::asked;
use super::columns::Columns;
use super::date::date;
use super::number::number;
use super::segment::segment;
use crate::texts::{file, language};
use crate::theme::u;

/// One row for the date, one for each field and one for each list of categories of the study.
pub fn sources(
    file: &FileView,
    study: &Study,
    page: &FilePage,
    entity: &Entity<FilePage>,
    window: &Window,
    cx: &App,
) -> Div {
    let language = language(cx);
    let columns = Columns::new(file, language);
    let when = asked(
        ("date", 0),
        file::date(language),
        [],
        date(file, &columns, page.parts.as_ref(), entity, cx),
        window,
        cx,
    );
    let fields = study.fields.iter().enumerate().map(|(place, field)| {
        let notes = [&field.meaning, &field.unit].into_iter();
        let notes = notes.filter(|note| !note.is_empty());
        let factor = page.factors.get(&field.id);
        asked(
            ("field", place),
            field.label.clone(),
            notes.map(SharedString::from).collect::<Vec<_>>(),
            number(file, &columns, field, factor, entity, cx),
            window,
            cx,
        )
    });
    let segments = study.segments.iter().enumerate().map(|(place, list)| {
        asked(
            ("segment", place),
            list.label.clone(),
            [],
            segment(file, &columns, list, entity, cx),
            window,
            cx,
        )
    });
    // The first row stands right below the line of the heading.
    div()
        .mt(u(-12.0))
        .child(when)
        .children(fields)
        .children(segments)
}
