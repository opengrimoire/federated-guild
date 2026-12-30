//! The first lines of the file as they are, so a person recognizes the columns while the page asks about them.

use gpui::{App, SharedString};
use guild_app::FileView;
use guild_data::{ColumnRef, DateSource, Header, Mapping, NumberSource, SegmentLink};

use super::findings::Place;
use crate::format::count;
use crate::parts::table::{Cell, Table};
use crate::texts::{file, language};

/// The first lines of the file, with the line of the names in strong letters. The columns that a part of the page uses stand out.
///
/// It shows the lines that the core gives for the page and nothing else of the file.
pub fn lines(
    file: &FileView,
    name: impl Into<SharedString>,
    part: Option<&Place>,
    cx: &App,
) -> Table {
    let language = language(cx);
    let longest = file.lines.iter().map(|line| line.cells.len()).max();
    let columns = file.columns.len().max(longest.unwrap_or_default());
    let numbers = (1..=columns).map(|number| file::unnamed(language, count(number)).into());
    let heads: Vec<SharedString> = [file::line(language).into()]
        .into_iter()
        .chain(numbers)
        .collect();
    let rows = file.lines.iter().map(|line| {
        let cells = line.cells.iter().map(|cell| Cell::new(cell.clone()));
        [Cell::new(count(line.line))]
            .into_iter()
            .chain(cells)
            .collect()
    });
    let strong = match file.header {
        Header::Line { line } => file.lines.iter().position(|shown| shown.line == line),
        Header::None => None,
    };
    let marked = part.map(|part| places(file, &used(part, &file.mapping)));
    Table::new("preview", name, heads, rows.collect())
        .texts()
        .strong(strong)
        .marked(marked.unwrap_or_default())
}

/// The columns of the file that a part of the page uses now.
fn used<'a>(part: &Place, mapping: &'a Mapping) -> Vec<&'a ColumnRef> {
    match part {
        Place::Date => match &mapping.date {
            Some(DateSource::Column { column, .. }) => vec![column],
            Some(DateSource::Parts { year, month, day }) => [Some(year), Some(month), day.as_ref()]
                .into_iter()
                .flatten()
                .collect(),
            None => Vec::new(),
        },
        Place::Field(id) => match mapping.fields.get(id).map(|link| &link.source) {
            Some(NumberSource::Column { column, .. }) => vec![column],
            Some(NumberSource::Rows) | None => Vec::new(),
        },
        Place::Segment(id) => match mapping.segments.get(id) {
            Some(SegmentLink::Column { column, .. }) => vec![column],
            Some(SegmentLink::Constant { .. }) | None => Vec::new(),
        },
        Place::Rows | Place::Reading => Vec::new(),
    }
}

/// Where the table of the first lines has these columns. Its first column counts the lines, so the columns of the file come after it.
fn places(file: &FileView, columns: &[&ColumnRef]) -> Vec<usize> {
    let places = file.columns.iter().enumerate();
    let places = places.filter(|(_, view)| columns.contains(&&view.column));
    places.map(|(place, _)| place + 1).collect()
}
