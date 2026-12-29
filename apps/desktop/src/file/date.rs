//! Where the file has the date of a row: one column, or one column for each part of the date.

use gpui::{App, Context, Div, Entity, IntoElement, Window};
use guild_app::{Answer, FileView};
use guild_data::{ColumnRef, DateOrder, DateSource};

use super::FilePage;
use super::asked::answer;
use super::columns::{Columns, examples, has};
use crate::parts::options::Choice;
use crate::parts::select::Select;
use crate::texts::{file, language};

/// The orders of a date that has only numbers.
const ORDERS: [DateOrder; 3] = [
    DateOrder::DayFirst,
    DateOrder::MonthFirst,
    DateOrder::YearFirst,
];
/// A year with this many digits shows its own place, so it cannot be the first part without the file saying so.
const LONG_YEAR: usize = 4;

/// What the person can choose for the date.
#[derive(Clone, PartialEq)]
enum Place {
    Column(ColumnRef),
    /// The year and the month have their own columns.
    Parts,
}

/// One part of a date that has its own column.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Year,
    Month,
    Day,
}

/// The columns of the parts of the date. The core needs the year and the month, so the page keeps them until both are there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    year: Option<ColumnRef>,
    month: Option<ColumnRef>,
    day: Option<ColumnRef>,
}

impl Parts {
    /// The parts that the core has.
    fn of(source: Option<&DateSource>) -> Option<Self> {
        match source {
            Some(DateSource::Parts { year, month, day }) => Some(Self {
                year: Some(year.clone()),
                month: Some(month.clone()),
                day: day.clone(),
            }),
            Some(DateSource::Column { .. }) | None => None,
        }
    }

    /// What the core can use, when the year and the month are there.
    pub fn source(&self) -> Option<DateSource> {
        Some(DateSource::Parts {
            year: self.year.clone()?,
            month: self.month.clone()?,
            day: self.day.clone(),
        })
    }

    fn place(&mut self, part: Part) -> &mut Option<ColumnRef> {
        match part {
            Part::Year => &mut self.year,
            Part::Month => &mut self.month,
            Part::Day => &mut self.day,
        }
    }
}

impl FilePage {
    /// The parts that the person sees: the ones that they choose now, or the ones of the core.
    fn shown_parts(&self) -> Option<Parts> {
        let known = || Parts::of(self.file()?.mapping.date.as_ref());
        self.parts.clone().or_else(known)
    }

    fn choose_date(&mut self, place: &Place, window: &mut Window, cx: &mut Context<Self>) {
        match place {
            Place::Parts => self.parts = Some(self.shown_parts().unwrap_or_default()),
            Place::Column(column) => {
                self.parts = None;
                let column = column.clone();
                // The choice before can give the file other columns.
                let choice = move |file: &FileView| {
                    has(file, &column).then(|| {
                        let order = None;
                        Answer::Date {
                            source: Some(DateSource::Column { column, order }),
                        }
                    })
                };
                self.answer(choice, window, cx);
            }
        }
        cx.notify();
    }

    fn choose_part(
        &mut self,
        part: Part,
        column: Option<ColumnRef>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut parts = self.shown_parts().unwrap_or_default();
        *parts.place(part) = column;
        let source = parts.source();
        self.parts = Some(parts);
        if let Some(source) = source {
            let choice = move |_: &FileView| {
                Some(Answer::Date {
                    source: Some(source),
                })
            };
            self.answer(choice, window, cx);
        }
        cx.notify();
    }

    pub(super) fn choose_order(
        &mut self,
        order: DateOrder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(file) = self.file() {
            let choice = in_order(file, order);
            self.answer(choice, window, cx);
        }
    }
}

/// The answer that reads the column of the date in an order. It is for the column that the person sees now. When its turn comes and the date has another column, it changes nothing.
pub(super) fn in_order(
    seen: &FileView,
    order: DateOrder,
) -> impl Fn(&FileView) -> Option<Answer> + use<> {
    let seen = seen.mapping.date.as_ref().and_then(source_column).cloned();
    move |file| {
        let column = source_column(file.mapping.date.as_ref()?)?;
        (Some(column) == seen.as_ref()).then(|| Answer::Date {
            source: Some(DateSource::Column {
                column: column.clone(),
                order: Some(order),
            }),
        })
    }
}

/// The column of a date that is in one column.
pub(super) fn source_column(source: &DateSource) -> Option<&ColumnRef> {
    match source {
        DateSource::Column { column, .. } => Some(column),
        DateSource::Parts { .. } => None,
    }
}

/// The orders that the dates of a column can have, by its examples.
pub(super) fn orders(examples: Option<&str>) -> &'static [DateOrder] {
    let has_long_year = examples.is_some_and(|text| {
        let digits = text.split(|letter: char| !letter.is_ascii_digit());
        digits.into_iter().any(|digits| digits.len() >= LONG_YEAR)
    });
    if has_long_year { &ORDERS[..2] } else { &ORDERS }
}

/// The choice of the date, with what belongs to it.
pub fn date(
    file: &FileView,
    columns: &Columns,
    parts: Option<&Parts>,
    page: &Entity<FilePage>,
    cx: &App,
) -> Div {
    let language = language(cx);
    let source = file.mapping.date.as_ref();
    let known = Parts::of(source);
    let parts = parts.or(known.as_ref());
    let value = match (parts, source) {
        (Some(_), _) => Some(Place::Parts),
        (None, Some(source)) => source_column(source).cloned().map(Place::Column),
        (None, None) => None,
    };
    let mut places = columns.choices(&file.dates, Place::Column);
    places.push(Choice::new(Place::Parts, file::parts(language)));
    let main = Select::new("date", file::date(language), places, value)
        .without_label()
        .empty(file::choose_column(language))
        .on_choose({
            let page = page.clone();
            move |place: &Place, window, cx| {
                page.update(cx, |page, cx| page.choose_date(place, window, cx));
            }
        });
    if let Some(parts) = parts {
        let part = |id, label: &'static str, part, value: &Option<ColumnRef>| {
            let page = page.clone();
            let choices = columns.choices(&file.dates, |column| column);
            Select::new(id, label, choices, value.clone())
                .empty(file::choose_column(language))
                .on_choose(move |column: &ColumnRef, window, cx| {
                    let column = Some(column.clone());
                    page.update(cx, |page, cx| page.choose_part(part, column, window, cx));
                })
                .into_any_element()
        };
        let mut days = vec![Choice::new(None, file::no_day(language))];
        days.extend(columns.choices(&file.dates, Some));
        let day =
            Select::new("day", file::day(language), days, Some(parts.day.clone())).on_choose({
                let page = page.clone();
                move |column: &Option<ColumnRef>, window, cx| {
                    let column = column.clone();
                    page.update(cx, |page, cx| {
                        page.choose_part(Part::Day, column, window, cx)
                    });
                }
            });
        let more = vec![
            part("year", file::year(language), Part::Year, &parts.year),
            part("month", file::month(language), Part::Month, &parts.month),
            day.into_any_element(),
        ];
        return answer(main, None, more, cx);
    }
    let Some(DateSource::Column { column, order }) = source else {
        return answer(main, None, Vec::new(), cx);
    };
    let examples = examples(file, column);
    let order = order.map(|order| {
        let choices = orders(examples.as_deref()).iter();
        let choices = choices.map(|order| Choice::new(*order, file::orders(language, *order)));
        let page = page.clone();
        Select::new(
            "order",
            file::chosen_order(language),
            choices.collect(),
            Some(order),
        )
        .on_choose(move |order: &DateOrder, window, cx| {
            let order = *order;
            page.update(cx, |page, cx| page.choose_order(order, window, cx));
        })
        .into_any_element()
    });
    answer(main, examples, order.into_iter().collect(), cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_year_with_four_digits_cannot_be_the_first_part_by_choice() {
        assert_eq!(orders(Some("03/04/25 · 05/06/25")), ORDERS);
        assert_eq!(orders(None), ORDERS);
        assert_eq!(
            orders(Some("03/04/2025 · 05/06/2025")),
            [DateOrder::DayFirst, DateOrder::MonthFirst]
        );
    }
}
