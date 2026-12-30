//! Where the file has the category of a row: a column with texts, or the same category for every row.

use std::collections::BTreeMap;

use gpui::{AnyElement, App, Context, Div, Entity, IntoElement, Window};
use guild_app::{Answer, FileView};
use guild_data::{ColumnRef, SegmentLink};
use guild_study::Segment;

use super::FilePage;
use super::asked::answer;
use super::columns::{Columns, examples, has};
use super::findings::Found;
use super::joins::{Of, joined};
use crate::parts::fold::Fold;
use crate::parts::options::Choice;
use crate::parts::select::Select;
use crate::texts::{file, language};

/// What the person can choose for a list of categories.
#[derive(Clone, PartialEq)]
enum Place {
    Column(ColumnRef),
    /// Every row of the file has this category of the study.
    Level(String),
}

impl FilePage {
    fn choose_segment(
        &mut self,
        id: String,
        place: &Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let place = place.clone();
        // The choice before can give the file other columns.
        let choice = move |file: &FileView| {
            let source = match place {
                Place::Level(level) => SegmentLink::Constant { level },
                Place::Column(column) if has(file, &column) => SegmentLink::Column {
                    column,
                    texts: BTreeMap::new(),
                },
                Place::Column(_) => return None,
            };
            Some(Answer::Segment {
                segment: id,
                source: Some(source),
            })
        };
        self.answer(choice, window, cx);
    }
}

/// The choice of the categories of one list with what the file has in its column, and what each of its texts is in the study.
pub fn segment(
    found: &Found,
    columns: &Columns,
    asked: &Segment,
    page: &FilePage,
    entity: &Entity<FilePage>,
    cx: &App,
) -> (Div, Option<AnyElement>) {
    let file = found.file;
    let language = language(cx);
    let id = &asked.id;
    let source = file.mapping.segments.get(id);
    let value = source.map(|source| match source {
        SegmentLink::Column { column, .. } => Place::Column(column.clone()),
        SegmentLink::Constant { level } => Place::Level(level.clone()),
    });
    let best = file
        .suggested
        .get(id)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut places = columns.choices(best, Place::Column);
    places.extend(asked.levels.iter().map(|level| {
        let label = file::all_rows(language, &level.label);
        Choice::new(Place::Level(level.id.clone()), label)
    }));
    let main = Select::new("segment", asked.label.clone(), places, value)
        .without_label()
        .empty(file::choose_column(language))
        .on_choose({
            let (page, id) = (entity.clone(), id.clone());
            move |place: &Place, window, cx| {
                let id = id.clone();
                page.update(cx, |page, cx| page.choose_segment(id, place, window, cx));
            }
        });
    let examples = match source {
        Some(SegmentLink::Column { column, .. }) => examples(file, column),
        Some(SegmentLink::Constant { .. }) | None => None,
    };
    let texts = match source {
        Some(SegmentLink::Column { column, .. }) => {
            let of = Of::Segment {
                segment: id.clone(),
                column: column.clone(),
            };
            let table = joined(&of, asked.label.clone(), found, page, entity, cx);
            table.map(|table| texts(of, table, page, entity, cx))
        }
        Some(SegmentLink::Constant { .. }) | None => None,
    };
    (answer(main, examples, Vec::new(), cx), texts)
}

/// The table of the texts of a column. While no text needs an answer, the table is behind a row that opens it.
fn texts(of: Of, table: Div, page: &FilePage, entity: &Entity<FilePage>, cx: &App) -> AnyElement {
    let Some(is_open) = page.folded_list(&of) else {
        return table.into_any_element();
    };
    let entity = entity.clone();
    Fold::new("texts-fold", file::texts_of(language(cx)))
        .detail(is_open.then_some(table))
        .on_press(move |_, _, cx| entity.update(cx, |page, cx| page.fold_list(&of, cx)))
        .into_any_element()
}
