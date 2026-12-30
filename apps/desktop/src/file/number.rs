//! Where the file has the numbers of one field of the study, and how the app reads them.

use std::collections::BTreeMap;

use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, IntoElement, Subscription, Window, div,
    prelude::*,
};
use guild_app::{Answer, FileView};
use guild_data::{ColumnRef, Dash, Factor, Mark, NumberSource};
use guild_study::{Combine, Field as Asked};

use super::FilePage;
use super::asked::answer;
use super::columns::{Columns, examples, has};
use crate::parts::field::{Field, FieldEvent, Lines, TextField};
use crate::parts::help::help;
use crate::parts::options::Choice;
use crate::parts::select::Select;
use crate::parts::space::{S, line};
use crate::parts::style::CONTROL;
use crate::texts::{file, language};
use crate::theme::u;

/// More letters than any factor has. The core says which texts are factors.
const FACTOR_LETTERS: usize = 32;
const MARKS: [Mark; 2] = [Mark::Point, Mark::Comma];
const DASHES: [Dash; 2] = [Dash::Zero, Dash::Missing];

/// What the person can choose for a field.
#[derive(Clone, PartialEq)]
enum Place {
    Column(ColumnRef),
    /// Each row of the file counts as one.
    Rows,
}

/// The place where a person writes the factor of one field of the study.
pub struct FactorField {
    field: Entity<Field>,
    _changes: [Subscription; 2],
}

impl FactorField {
    fn new(id: &str, window: &mut Window, cx: &mut Context<FilePage>) -> Self {
        let field = cx.new(|cx| Field::new(Lines::One, Some(FACTOR_LETTERS), window, cx));
        let typed = cx.subscribe(&field, |_, _, event, cx| {
            // The problem of the text follows each letter.
            if matches!(event, FieldEvent::Changed) {
                cx.notify();
            }
        });
        let id = id.to_owned();
        let focus = field.focus_handle(cx);
        let left = cx.on_blur(&focus, window, move |page, window, cx| {
            page.multiply(&id, window, cx);
        });
        Self {
            field,
            _changes: [typed, left],
        }
    }

    /// The factor that the person wrote, if the text is one.
    fn written(&self, cx: &App) -> Option<Factor> {
        self.field.read(cx).text().parse().ok()
    }

    /// Shows the factor of the core, unless the person writes now or already wrote the same number.
    fn show(&self, factor: &Factor, window: &Window, cx: &mut App) {
        let is_writing = self.field.focus_handle(cx).is_focused(window);
        if !is_writing && self.written(cx).as_ref() != Some(factor) {
            let text = factor.to_string();
            self.field.update(cx, |field, cx| field.set_text(&text, cx));
        }
    }
}

/// The column of a field with everything about its reading.
pub(super) fn column_of<'a>(file: &'a FileView, field: &str) -> Option<&'a NumberSource> {
    let source = &file.mapping.fields.get(field)?.source;
    matches!(source, NumberSource::Column { .. }).then_some(source)
}

/// The column of a field. A choice about its reading is for the column that the person sees, and for no other one.
pub(super) fn number_column<'a>(file: &'a FileView, field: &str) -> Option<&'a ColumnRef> {
    match column_of(file, field)? {
        NumberSource::Column { column, .. } => Some(column),
        NumberSource::Rows => None,
    }
}

impl FilePage {
    /// The column that a field has on the page now.
    fn seen_column(&self, field: &str) -> Option<ColumnRef> {
        let file = self.file()?;
        number_column(file, field).cloned()
    }

    /// Gives each field that has a column a place for its factor, with the factor that the core has.
    pub(super) fn arrange_factors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let known: Vec<(String, Factor)> = self
            .file()
            .map(|file| {
                let fields = file.mapping.fields.iter();
                let fields = fields.filter_map(|(id, link)| match &link.source {
                    NumberSource::Column { factor, .. } => Some((id.clone(), factor.clone())),
                    NumberSource::Rows => None,
                });
                fields.collect()
            })
            .unwrap_or_default();
        let mut factors = BTreeMap::new();
        for (id, factor) in known {
            let place = self.factors.remove(&id);
            let place = place.unwrap_or_else(|| FactorField::new(&id, window, cx));
            place.show(&factor, window, cx);
            factors.insert(id, place);
        }
        self.factors = factors;
    }

    /// Sends the factor that the person wrote, when it is a factor and another one than the core has.
    fn multiply(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let written = self.factors.get(id).and_then(|place| place.written(cx));
        let Some(written) = written else {
            return;
        };
        let known = self.file().and_then(|file| column_of(file, id));
        if !matches!(known, Some(NumberSource::Column { factor, .. }) if *factor != written) {
            return;
        }
        let id = id.to_owned();
        let seen = self.seen_column(&id);
        let choice = move |file: &FileView| {
            let NumberSource::Column {
                column, mark, dash, ..
            } = column_of(file, &id)?
            else {
                return None;
            };
            if Some(column) != seen.as_ref() {
                return None;
            }
            let source = NumberSource::Column {
                column: column.clone(),
                mark: *mark,
                factor: written,
                dash: *dash,
            };
            Some(Answer::Field {
                field: id,
                source: Some(source),
            })
        };
        self.answer(choice, window, cx);
    }

    fn choose_number(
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
                Place::Rows => NumberSource::Rows,
                Place::Column(column) if has(file, &column) => NumberSource::column(column),
                Place::Column(_) => return None,
            };
            Some(Answer::Field {
                field: id,
                source: Some(source),
            })
        };
        self.answer(choice, window, cx);
    }

    /// Changes how the app reads the column of a field.
    pub(super) fn read_number(
        &mut self,
        id: String,
        change: impl FnOnce(&mut Option<Mark>, &mut Option<Dash>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seen = self.seen_column(&id);
        let choice = move |file: &FileView| {
            if number_column(file, &id) != seen.as_ref() {
                return None;
            }
            let mut source = column_of(file, &id)?.clone();
            if let NumberSource::Column { mark, dash, .. } = &mut source {
                change(mark, dash);
            }
            Some(Answer::Field {
                field: id,
                source: Some(source),
            })
        };
        self.answer(choice, window, cx);
    }
}

/// The choice of the numbers of one field, with what belongs to it.
pub fn number(
    file: &FileView,
    columns: &Columns,
    asked: &Asked,
    factor: Option<&FactorField>,
    page: &Entity<FilePage>,
    cx: &App,
) -> Div {
    let language = language(cx);
    let id = &asked.id;
    let source = file.mapping.fields.get(id).map(|link| &link.source);
    let value = source.map(|source| match source {
        NumberSource::Column { column, .. } => Place::Column(column.clone()),
        NumberSource::Rows => Place::Rows,
    });
    let best = file
        .suggested
        .get(id)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut places = columns.choices(best, Place::Column);
    // Only a sum can count: the average of rows that count as one is always one.
    if asked.combine == Combine::Sum || value == Some(Place::Rows) {
        places.push(Choice::new(Place::Rows, file::count_rows(language)));
    }
    let main = Select::new("number", asked.label.clone(), places, value)
        .without_label()
        .empty(file::choose_column(language))
        .on_choose({
            let (page, id) = (page.clone(), id.clone());
            move |place: &Place, window, cx| {
                let id = id.clone();
                page.update(cx, |page, cx| page.choose_number(id, place, window, cx));
            }
        });
    let Some(NumberSource::Column {
        column, mark, dash, ..
    }) = source
    else {
        return answer(main, None, Vec::new(), cx);
    };
    let factor = factor.map(|place| {
        let is_wrong = place.written(cx).is_none();
        let (page, id) = (page.downgrade(), id.clone());
        let field = TextField::new(&place.field, file::factor(language))
            .error(is_wrong.then(|| file::factor_error(language).into()))
            .on_enter(move |window, cx| {
                // The page is there, because its field has the focus.
                let _ = page.update(cx, |page, cx| page.multiply(&id, window, cx));
            });
        // The question mark stands at the height of the field. A wrong text has its own sentence below, which says what to write.
        let note = (!is_wrong).then(|| {
            div()
                .flex()
                .items_center()
                .h(u(CONTROL))
                .child(help("factor-note", file::factor_note(language)))
        });
        line(S)
            .items_end()
            .child(div().flex_1().min_w_0().child(field))
            .children(note)
            .into_any_element()
    });
    let mark = mark.map(|mark| {
        let marks = MARKS.map(|mark| Choice::new(mark, file::marks(language, mark)));
        let (page, id) = (page.clone(), id.clone());
        Select::new(
            "mark",
            file::chosen_mark(language),
            marks.to_vec(),
            Some(mark),
        )
        .on_choose(move |mark: &Mark, window, cx| {
            let (id, mark) = (id.clone(), *mark);
            page.update(cx, |page, cx| {
                page.read_number(id, move |now, _| *now = Some(mark), window, cx);
            });
        })
        .into_any_element()
    });
    let dash = dash.map(|dash| {
        let dashes = DASHES.map(|dash| {
            let label = match dash {
                Dash::Zero => file::zero(language),
                Dash::Missing => file::missing_value(language),
            };
            Choice::new(dash, label)
        });
        let (page, id) = (page.clone(), id.clone());
        Select::new(
            "dash",
            file::chosen_dash(language),
            dashes.to_vec(),
            Some(dash),
        )
        .on_choose(move |dash: &Dash, window, cx| {
            let (id, dash) = (id.clone(), *dash);
            page.update(cx, |page, cx| {
                page.read_number(id, move |_, now| *now = Some(dash), window, cx);
            });
        })
        .into_any_element()
    });
    let more = factor.into_iter().chain(mark).chain(dash).collect();
    answer(main, examples(file, column), more, cx)
}
