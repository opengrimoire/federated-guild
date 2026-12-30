//! What the app found in a file. Each finding stands beside the thing that it is about, with the answers that the person can give.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::str::FromStr;

use gpui::{App, Div, Entity, FocusHandle, Role, SharedString, Stateful, div, prelude::*};
use guild_app::{Answer, FileView, FindingView};
use guild_data::{
    ColumnRef, Dash, Factor, Filter, Finding, Keep, Mapping, Mark, Need, NumberSource, SegmentLink,
};
use guild_study::Study;

use super::FilePage;
use super::date::{in_order, orders};
use super::number::{column_of, number_column};
use super::steps::{Open, Step};
use crate::assets::Icon;
use crate::parts::button::Button;
use crate::parts::focus::place_of;
use crate::parts::icon::icon;
use crate::parts::space::{M, S};
use crate::parts::style::{PROSE, on_first_line};
use crate::texts::findings::{can_choose_mark, finding as sentence};
use crate::texts::{Language, file, language};
use crate::theme::{theme, u};

/// The part of the page that a finding is about.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// The date of each row.
    Date,
    /// A field of the study, by its identifier.
    Field(String),
    /// A list of categories of the study, by its identifier.
    Segment(String),
    /// Which rows of the file count.
    Rows,
    /// How the app reads the file.
    Reading,
}

impl Place {
    /// Every place of the page of a study, in the order of the steps and from the top of each one.
    pub fn all(study: &Study) -> Vec<Self> {
        let fields = study
            .fields
            .iter()
            .map(|field| Self::Field(field.id.clone()));
        let lists = study.segments.iter();
        let lists = lists.map(|list| Self::Segment(list.id.clone()));
        [Self::Reading, Self::Date]
            .into_iter()
            .chain(fields)
            .chain(lists)
            .chain([Self::Rows])
            .collect()
    }

    /// Where the person looks for a finding.
    fn of(finding: &Finding, study: &Study, mapping: &Mapping) -> Self {
        let has_field = |id: &String| study.fields.iter().any(|field| field.id == *id);
        let has_list = |id: &String| study.segments.iter().any(|list| list.id == *id);
        let place = match finding {
            Finding::ChangedField { field }
            | Finding::UnclearNumbers { field, .. }
            | Finding::MixedNumbers { field, .. }
            | Finding::MixedUnits { field, .. }
            | Finding::OtherUnit { field, .. }
            | Finding::Factor { field, .. }
            | Finding::ChangedSize { field, .. }
            | Finding::Dashes { field, .. }
            | Finding::NotNumbers { field, .. }
            | Finding::MissingValues { field, .. }
            | Finding::OutOfBounds { field, .. } => Self::Field(field.clone()),
            Finding::MonthColumns
            | Finding::WiderRows { .. }
            | Finding::ExtraCells { .. }
            | Finding::ShortRows { .. }
            | Finding::OtherSheet { .. }
            | Finding::SimilarSheets { .. }
            | Finding::UnknownSheets { .. } => Self::Reading,
            Finding::NoDate
            | Finding::UnclearDates { .. }
            | Finding::MixedDates { .. }
            | Finding::OnlyMonths { .. }
            | Finding::NumberDates { .. }
            | Finding::WithoutDate { .. } => Self::Date,
            Finding::NoSource { target } if has_field(target) => Self::Field(target.clone()),
            Finding::NoSource { target } => Self::Segment(target.clone()),
            Finding::UnknownTexts { segment, .. } => Self::Segment(segment.clone()),
            Finding::MissingColumn { column }
            | Finding::SameColumn { column }
            | Finding::TooManyTexts { column } => Self::of_column(column, mapping),
            Finding::OtherPeriods { .. }
            | Finding::Totals { .. }
            | Finding::MaybeTotals { .. }
            | Finding::Cancelled { .. }
            | Finding::EqualRows { .. }
            | Finding::UnknownFilterTexts { .. }
            | Finding::NoRows { .. }
            | Finding::TooManyRows { .. }
            | Finding::EmptyPeriods { .. }
            | Finding::PartialPeriod { .. } => Self::Rows,
        };
        // The page has no row for something that the study does not ask, and the person still has to see the finding.
        let is_there = match &place {
            Self::Field(id) => has_field(id),
            Self::Segment(id) => has_list(id),
            Self::Date | Self::Rows | Self::Reading => true,
        };
        if is_there { place } else { Self::Rows }
    }

    /// The last thing that uses a column.
    fn of_column(column: &ColumnRef, mapping: &Mapping) -> Self {
        let field = mapping.fields.iter().rev().find(|(_, link)| {
            matches!(&link.source, NumberSource::Column { column: used, .. } if used == column)
        });
        let list = mapping.segments.iter().rev().find(|(_, source)| {
            matches!(source, SegmentLink::Column { column: used, .. } if used == column)
        });
        match (field, list) {
            (Some((id, _)), _) => Self::Field(id.clone()),
            (None, Some((id, _))) => Self::Segment(id.clone()),
            (None, None)
                if mapping
                    .filters
                    .iter()
                    .any(|filter| filter.column == *column) =>
            {
                Self::Rows
            }
            (None, None) => Self::Date,
        }
    }
}

/// Whether a finding still waits for the person.
pub fn is_open(view: &FindingView) -> bool {
    view.need != Need::Nothing && !view.is_confirmed
}

/// An answer of the person to a finding. It gets the file as it is when its turn comes.
type Change = Rc<dyn Fn(&FileView) -> Option<Answer>>;

/// An answer about the rows of the table that the person sees now. Another sheet or another way to read the file gives another table, and then the answer changes nothing.
pub(super) fn about_table(
    seen: &FileView,
    answer: Answer,
) -> impl Fn(&FileView) -> Option<Answer> + use<> {
    let seen = seen.mapping.choices.clone();
    move |file| (file.mapping.choices == seen).then(|| answer.clone())
}

/// Changes how the app reads the column of a field. The finding is about the column that the person sees now. When its turn comes and the field has another column, the answer changes nothing.
fn read(
    seen: &FileView,
    field: &str,
    change: impl Fn(&mut Option<Mark>, &mut Option<Dash>, &mut Factor) + 'static,
) -> Change {
    let field = field.to_owned();
    let seen = number_column(seen, &field).cloned();
    Rc::new(move |file| {
        if number_column(file, &field) != seen.as_ref() {
            return None;
        }
        let mut source = column_of(file, &field)?.clone();
        if let NumberSource::Column {
            mark, dash, factor, ..
        } = &mut source
        {
            change(mark, dash, factor);
        }
        Some(Answer::Field {
            field: field.clone(),
            source: Some(source),
        })
    })
}

/// The answers that a finding offers, each with its name.
fn answers(language: Language, file: &FileView, view: &FindingView) -> Vec<(SharedString, Change)> {
    let keeps = |answer: fn(Keep) -> Answer| {
        let keeps = [
            (Keep::Keep, file::keep(language)),
            (Keep::LeaveOut, file::leave_out(language)),
        ];
        let keeps = keeps.map(|(keep, name)| {
            let change: Change = Rc::new(about_table(file, answer(keep)));
            (name.into(), change)
        });
        Vec::from(keeps)
    };
    let mut answers: Vec<(SharedString, Change)> = match &view.finding {
        // Only one reading gives numbers, so there is nothing to choose.
        Finding::MixedNumbers { point, comma, .. } if !can_choose_mark(point, comma) => Vec::new(),
        Finding::MixedNumbers { field, .. } | Finding::UnclearNumbers { field, .. } => {
            let marks = [Mark::Point, Mark::Comma].map(|mark| {
                let change = read(file, field, move |known, _, _| *known = Some(mark));
                (file::marks(language, mark).into(), change)
            });
            Vec::from(marks)
        }
        Finding::Dashes { field, .. } => {
            let dashes = [
                (Dash::Zero, file::zero(language)),
                (Dash::Missing, file::missing_value(language)),
            ];
            let dashes = dashes.map(|(dash, name)| {
                let change = read(file, field, move |_, known, _| *known = Some(dash));
                (name.into(), change)
            });
            Vec::from(dashes)
        }
        Finding::Factor { field, factor, .. } => {
            let name = file::multiply(language, factor).into();
            let factor = Factor::from_str(factor).ok();
            let change = factor.map(|factor| {
                let change = read(file, field, move |_, _, known| *known = factor.clone());
                (name, change)
            });
            change.into_iter().collect()
        }
        Finding::UnclearDates { example } => {
            let orders = orders(Some(&example.text)).iter().map(|order| {
                let change: Change = Rc::new(in_order(file, *order));
                (file::orders(language, *order).into(), change)
            });
            orders.collect()
        }
        Finding::MaybeTotals { .. } => keeps(|keep| Answer::Totals { keep }),
        Finding::EqualRows { .. } => keeps(|keep| Answer::EqualRows { keep }),
        Finding::Cancelled { column, .. } => {
            let column = column.clone();
            let change: Change = Rc::new(move |file| {
                let mut filters = file.mapping.filters.clone();
                if filters.iter().any(|filter| filter.column == column) {
                    return None;
                }
                filters.push(Filter {
                    column: column.clone(),
                    texts: BTreeMap::new(),
                });
                Some(Answer::Filters { filters })
            });
            vec![(file::choose_rows(language).into(), change)]
        }
        _ => Vec::new(),
    };
    if view.need == Need::Confirm {
        let finding = view.finding.clone();
        let change: Change = Rc::new(move |_| {
            Some(Answer::Confirm {
                finding: finding.clone(),
            })
        });
        // The button says what happens to the rows, where the finding is about their use.
        let name = match &view.finding {
            Finding::Cancelled { .. } => file::keep(language),
            Finding::Totals { .. } => file::leave_out(language),
            _ => file::confirm(language),
        };
        answers.push((name.into(), change));
    }
    answers
}

/// The findings of a file, each with its place on the page of a study.
pub struct Found<'a> {
    pub(super) file: &'a FileView,
    pub(super) study: &'a Study,
    places: Vec<(Place, &'a FindingView)>,
    /// The first one from the top of the page that waits for the person.
    first: Option<usize>,
}

impl<'a> Found<'a> {
    pub fn new(file: &'a FileView, study: &'a Study) -> Self {
        let places = file.findings.iter();
        let places = places.map(|view| (Place::of(&view.finding, study, &file.mapping), view));
        let mut found = Self {
            file,
            study,
            places: places.collect(),
            first: None,
        };
        let all = Place::all(study);
        let mut from_top = all.iter().flat_map(|place| found.at(place));
        found.first = from_top.find_map(|(number, view)| is_open(view).then_some(number));
        found
    }

    /// The findings of one place with their numbers. The ones that wait for an answer come first.
    fn at(&self, place: &Place) -> Vec<(usize, &'a FindingView)> {
        let here = self.places.iter().enumerate();
        let here = here.filter(|(_, (known, _))| known == place);
        let mut here: Vec<_> = here.map(|(number, (_, view))| (number, *view)).collect();
        here.sort_by_key(|(_, view)| (view.is_confirmed, view.need));
        here
    }

    /// Whether a finding that waits says that the column of a filter is not in the file or has too many texts. Only taking the column back answers it.
    pub fn names_filter(&self, filter: &ColumnRef) -> bool {
        let mut waiting = self.places.iter().filter(|(_, view)| is_open(view));
        waiting.any(|(_, view)| match &view.finding {
            Finding::MissingColumn { column } | Finding::TooManyTexts { column } => {
                column == filter
            }
            _ => false,
        })
    }

    /// How many findings wait for the person.
    pub fn open(&self) -> usize {
        let views = self.places.iter();
        views.filter(|(_, view)| is_open(view)).count()
    }

    /// How many findings wait for the person in each step.
    pub fn open_by_step(&self) -> Open {
        let mut open = Open::default();
        let waiting = self.places.iter().filter(|(_, view)| is_open(view));
        for (place, _) in waiting {
            open[Step::of(place).number()] += 1;
        }
        open
    }

    /// The findings of one place, if it has some.
    pub fn show(
        &self,
        place: &Place,
        page: &FilePage,
        entity: &Entity<FilePage>,
        cx: &App,
    ) -> Option<Stateful<Div>> {
        let here = self.at(place);
        if here.is_empty() {
            return None;
        }
        let lines = here.into_iter().enumerate().map(|(line, (number, view))| {
            let focus = (self.first == Some(number)).then_some(&page.open);
            self.line(number, view, place, focus, entity, cx)
                .when(line > 0, |line| line.mt(M))
        });
        Some(div().id("findings").role(Role::List).children(lines))
    }

    /// One finding: what it is, its sentence and its answers.
    fn line(
        &self,
        number: usize,
        view: &FindingView,
        place: &Place,
        focus: Option<&FocusHandle>,
        entity: &Entity<FilePage>,
        cx: &App,
    ) -> Stateful<Div> {
        let language = language(cx);
        let colors = theme(cx);
        let is_open = is_open(view);
        let text: SharedString =
            sentence(language, &view.finding, self.study, &self.file.columns).into();
        let (picture, spoken, answers) = if view.is_confirmed {
            let spoken = format!("{text} {}", file::confirmed(language)).into();
            (Icon::Check, spoken, Vec::new())
        } else {
            let picture = if is_open { Icon::Warning } else { Icon::Info };
            (picture, text.clone(), answers(language, self.file, view))
        };
        let picture = icon(picture).text_color(if is_open {
            colors.problem
        } else {
            colors.text_2
        });
        let buttons = answers
            .into_iter()
            .enumerate()
            .map(|(place_in_line, (name, change))| {
                let (entity, place) = (entity.clone(), place.clone());
                Button::new(("answer", place_in_line), name).on_press(move |_, window, cx| {
                    let change = change.clone();
                    entity.update(cx, |page, cx| {
                        page.answer_at(&place, move |file| change(file), window, cx);
                    });
                })
            });
        let buttons: Vec<Button> = buttons.collect();
        let buttons =
            (!buttons.is_empty()).then(|| div().mt(S).flex().flex_wrap().gap(S).children(buttons));
        let text = div()
            .max_w(u(PROSE))
            .when(!is_open, |text| text.text_color(colors.text_2))
            .child(text);
        div()
            .id(("finding", number))
            .role(Role::ListItem)
            .aria_label(spoken)
            .relative()
            .flex()
            .gap(S)
            .min_w_0()
            .child(on_first_line(picture))
            .child(div().flex_1().min_w_0().child(text).children(buttons))
            // The button to go on gives the focus to the first finding that waits.
            .when_some(focus, |line, focus| {
                line.track_focus(focus).child(place_of(focus))
            })
    }
}

#[cfg(test)]
mod tests {
    use guild_data::{Example, FieldLink, Rows};

    use super::*;
    use crate::scenes::Example as Scenes;

    fn column(name: &str, number: u32) -> ColumnRef {
        ColumnRef {
            name: Some(name.to_owned()),
            number,
        }
    }

    fn example() -> Example {
        Example {
            line: 2,
            text: "1.234".to_owned(),
        }
    }

    fn rows() -> Rows {
        Rows {
            count: 1,
            of: 10,
            first: example(),
        }
    }

    #[test]
    fn a_finding_stands_beside_the_thing_that_it_is_about() {
        let study = Scenes::asked();
        let mapping = Mapping::default();
        let field = || "spend".to_owned();
        let place = |finding: &Finding| Place::of(finding, &study, &mapping);
        let dashes = Finding::Dashes {
            field: field(),
            example: example(),
        };
        assert_eq!(place(&dashes), Place::Field(field()));
        let no_field = Finding::NoSource { target: field() };
        assert_eq!(place(&no_field), Place::Field(field()));
        let no_list = Finding::NoSource {
            target: "kind".to_owned(),
        };
        assert_eq!(place(&no_list), Place::Segment("kind".to_owned()));
        let dates = Finding::UnclearDates { example: example() };
        assert_eq!(place(&dates), Place::Date);
        assert_eq!(place(&Finding::EqualRows { rows: rows() }), Place::Rows);
        assert_eq!(place(&Finding::ShortRows { rows: rows() }), Place::Reading);
    }

    #[test]
    fn a_finding_about_something_that_the_study_does_not_ask_is_still_on_the_page() {
        let study = Scenes::asked();
        let other = Finding::ChangedField {
            field: "other".to_owned(),
        };
        assert_eq!(Place::of(&other, &study, &Mapping::default()), Place::Rows);
    }

    #[test]
    fn a_finding_about_a_column_stands_beside_what_uses_the_column() {
        let study = Scenes::asked();
        let used = column("Importe", 2);
        let finding = Finding::MissingColumn {
            column: used.clone(),
        };
        let mut mapping = Mapping::default();
        assert_eq!(Place::of(&finding, &study, &mapping), Place::Date);
        mapping.filters.push(Filter {
            column: used.clone(),
            texts: BTreeMap::new(),
        });
        assert_eq!(Place::of(&finding, &study, &mapping), Place::Rows);
        let list = SegmentLink::Column {
            column: used.clone(),
            texts: BTreeMap::new(),
        };
        mapping.segments.insert("kind".to_owned(), list);
        let beside_list = Place::Segment("kind".to_owned());
        assert_eq!(Place::of(&finding, &study, &mapping), beside_list);
        let asked = study.fields.iter().find(|field| field.id == "spend");
        let link = FieldLink::new(asked.unwrap(), NumberSource::column(used));
        mapping.fields.insert("spend".to_owned(), link);
        let beside_field = Place::Field("spend".to_owned());
        assert_eq!(Place::of(&finding, &study, &mapping), beside_field);
    }
}
