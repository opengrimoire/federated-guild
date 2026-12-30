//! What the file of this organization is for a study. It stays on this computer.

use gpui::{Div, SharedString, Text, prelude::*};
use guild_app::FileView;
use guild_data::{NumberSource, SegmentLink};
use guild_study::Study;

use super::asked::line;
use crate::file::columns::Columns;
use crate::format::list;
use crate::parts::cut::cut;
use crate::parts::facts::fact;
use crate::parts::space::{S, stack};
use crate::texts::{Language, file as file_texts, study as words};
use crate::theme::Theme;

/// How many columns of the file the study uses.
pub fn columns_in_use(file: &FileView, study: &Study) -> usize {
    let date = file.mapping.date.as_ref();
    let date = date.map_or(0, |date| date.columns().count());
    let fields = study.fields.iter().filter(|field| {
        let link = file.mapping.fields.get(&field.id);
        link.is_some_and(|link| matches!(link.source, NumberSource::Column { .. }))
    });
    let segments = study.segments.iter().filter(|segment| {
        let link = file.mapping.segments.get(&segment.id);
        matches!(link, Some(SegmentLink::Column { .. }))
    });
    date + fields.count() + segments.count()
}

/// The file, and the column of each thing that the study asks for.
pub fn own_file(file: &FileView, study: &Study, language: Language, colors: &Theme) -> Div {
    let columns = Columns::new(file, language);
    let value = |text: SharedString| Text::new("column".into(), text);
    let date = file.mapping.date.as_ref().map(|date| {
        let names: Vec<SharedString> = date.columns().map(|column| columns.name(column)).collect();
        let names = value(list(language, &names).into());
        line("date", fact(file_texts::date(language), names, colors))
    });
    let fields = study
        .fields
        .iter()
        .enumerate()
        .filter_map(|(index, field)| {
            let source = match &file.mapping.fields.get(&field.id)?.source {
                NumberSource::Column { column, .. } => columns.name(column),
                NumberSource::Rows => file_texts::count_rows(language).into(),
            };
            let fact = fact(field.label.clone(), value(source), colors);
            Some(line(("field", index), fact))
        });
    let segments = study.segments.iter().enumerate();
    let segments = segments.filter_map(|(index, segment)| {
        let source = match file.mapping.segments.get(&segment.id)? {
            SegmentLink::Column { column, .. } => columns.name(column),
            SegmentLink::Constant { level } => {
                let known = segment.levels.iter().find(|known| known.id == *level)?;
                file_texts::all_rows(language, &known.label).into()
            }
        };
        let fact = fact(segment.label.clone(), value(source), colors);
        Some(line(("segment", index), fact))
    });
    let name = cut("file-name", file.name.clone());
    stack(S)
        .child(line("file", fact(words::file(language), name, colors)))
        .children(date)
        .children(fields)
        .children(segments)
}
