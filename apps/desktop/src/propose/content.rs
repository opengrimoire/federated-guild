//! What each step of a new study shows.

use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Role, SharedString, Styled, div,
    prelude::*,
};
use guild_app::{DraftCheck, Language};
use guild_study::{Combine, PeriodUnit, RowUnit, limits};

use super::errors::{Errors, MeasureErrors, SegmentErrors};
use super::fields::{Fields, MeasureFields, SegmentFields, Text};
use super::form::{Written, levels};
use super::page::ProposePage;
use super::steps::Step;
use crate::assets::Icon;
use crate::format::{self, count};
use crate::parts::button::Button;
use crate::parts::facts::facts;
use crate::parts::field::TextField;
use crate::parts::focus::place_of;
use crate::parts::heading::section;
use crate::parts::options::Choice;
use crate::parts::period::periods;
use crate::parts::problem::problem;
use crate::parts::segmented::Segmented;
use crate::parts::select::Select;
use crate::parts::space::{L, M, Space, XXL, stack};
use crate::parts::style::LABEL;
use crate::texts::{faults::Said, propose};
use crate::theme::theme;

/// Years before the newest period that a study can begin.
const YEARS: i32 = 10;
/// Space between two rows of the form.
const BETWEEN: Space = L;
/// Largest width of the control for a short answer, such as a number.
const SHORT: f32 = 200.0;

const ROWS: [RowUnit; 4] = [RowUnit::Record, RowUnit::Day, RowUnit::Week, RowUnit::Month];
const UNITS: [PeriodUnit; 3] = [PeriodUnit::Month, PeriodUnit::Quarter, PeriodUnit::Year];
const COMBINES: [Combine; 2] = [Combine::Sum, Combine::Mean];

/// A row for a text, with its label at the left.
fn text(text: &Text, label: &'static str, error: &Option<Said>) -> TextField {
    TextField::new(&text.field, label)
        .beside(LABEL)
        .error(error.clone())
}

/// A part of a step with its name.
fn part(id: &'static str, name: &'static str, content: Div, cx: &App) -> AnyElement {
    stack(M)
        .id(id)
        .role(Role::Group)
        .aria_label(name)
        .child(section(name, cx))
        .child(content)
        .into_any_element()
}

/// The name that the person wrote, or another one while there is none.
fn name_or(written: &str, other: &'static str) -> SharedString {
    match written.trim() {
        "" => other.into(),
        name => name.to_owned().into(),
    }
}

/// The values of a control with their names.
fn named<T: Copy>(
    values: impl IntoIterator<Item = T>,
    name: impl Fn(T) -> &'static str,
) -> Vec<(T, SharedString)> {
    let values = values.into_iter();
    values.map(|value| (value, name(value).into())).collect()
}

/// The form with what the page needs to show it.
pub struct Shown<'a> {
    pub fields: &'a Fields,
    pub written: &'a Written,
    pub errors: &'a Errors,
    pub check: Option<&'a DraftCheck>,
    pub language: Language,
}

impl Shown<'_> {
    /// The content of a step of the form.
    pub fn step(&self, step: Step, cx: &Context<ProposePage>) -> Div {
        let step_content = stack(XXL);
        match step {
            // The templates have their own page.
            Step::Template => step_content,
            Step::Question => step_content.child(self.question()).child(self.numbers(cx)),
            Step::Parts => step_content
                .child(self.categories(cx))
                .child(self.time(cx))
                .children(self.study_problems(cx)),
            Step::Rules => step_content
                .child(self.participation())
                .child(self.summary(cx)),
        }
    }

    fn question(&self) -> Div {
        let (fields, errors, language) = (self.fields, self.errors, self.language);
        stack(BETWEEN)
            .child(text(
                &fields.title,
                propose::question(language),
                &errors.title,
            ))
            .child(text(
                &fields.purpose,
                propose::purpose(language),
                &errors.purpose,
            ))
    }

    /// The controls of one number to compare.
    fn measure(
        &self,
        index: usize,
        fields: &MeasureFields,
        errors: &MeasureErrors,
        cx: &Context<ProposePage>,
    ) -> AnyElement {
        let language = self.language;
        let is_one_of_many = self.fields.measures.len() > 1;
        let name = name_or(
            &self.written.measures[index].label,
            propose::new_number(language),
        );
        let label = text(&fields.label, propose::label(language), &errors.label);
        let label = if is_one_of_many {
            let remove = propose::remove(language, name.clone());
            label.after(
                Button::icon("remove", Icon::Close, remove).on_press(cx.listener(
                    move |page, _, window, cx| {
                        page.arrange(window, cx, |fields, window, cx| {
                            fields.measures.remove(index);
                            window.focus(&fields.add_measure, cx);
                        });
                    },
                )),
            )
        } else {
            label
        };
        let decimals = (0..=limits::DECIMALS).map(|count| Choice::new(count, count.to_string()));
        let decimals = Select::new(
            "decimals",
            propose::decimals(language),
            decimals.collect(),
            Some(fields.decimals),
        )
        .beside(LABEL)
        .width(SHORT)
        .on_choose(cx.listener(move |page, &decimals, _, cx| {
            page.change_measure(index, |measure| measure.decimals = decimals, cx);
        }));
        let together = propose::together(language, self.fields.row).map(|label| {
            let choices = named(COMBINES, |value| propose::combines(language, value));
            Segmented::new("together", label, choices, fields.combine)
                .beside(LABEL)
                .on_choose(cx.listener(move |page, &combine, _, cx| {
                    page.change_measure(index, |measure| measure.combine = combine, cx);
                }))
        });
        let answers = named([true, false], |is_yes| {
            if is_yes {
                propose::yes(language)
            } else {
                propose::no(language)
            }
        });
        let commercial = Segmented::new(
            "commercial",
            propose::commercial(language),
            answers,
            fields.commercial,
        )
        .beside(LABEL)
        .help("commercial-help", propose::commercial_note(language))
        .on_choose(cx.listener(move |page, &commercial, _, cx| {
            page.change_measure(index, |measure| measure.commercial = commercial, cx);
        }));
        let meaning = text(&fields.meaning, propose::meaning(language), &errors.meaning)
            .help("meaning-help", propose::meaning_note(language));
        let min = text(&fields.min, propose::min(language), &errors.min)
            .width(SHORT)
            .help("bounds-help", propose::bounds_note(language));
        let max = text(&fields.max, propose::max(language), &errors.max)
            .width(SHORT)
            .help("highest-help", propose::bounds_note(language));
        let unit = text(&fields.unit, propose::unit(language), &errors.unit).width(SHORT);
        // The controls of a number keep their state when another number goes away.
        let controls = stack(BETWEEN)
            .id(("measure", fields.label.field.entity_id()))
            .when(index > 0, |controls| {
                controls
                    .pt(BETWEEN)
                    .border_t_1()
                    .border_color(theme(cx).rule)
            })
            .child(label)
            .child(meaning)
            .child(unit)
            .child(decimals)
            .child(min)
            .child(max)
            .children(together)
            .child(commercial);
        if is_one_of_many {
            let controls = controls.role(Role::Group).aria_label(name);
            controls.into_any_element()
        } else {
            controls.into_any_element()
        }
    }

    fn numbers(&self, cx: &Context<ProposePage>) -> AnyElement {
        let language = self.language;
        let rows = named(ROWS, |row| propose::rows(language, row)).into_iter();
        let rows = rows.map(|(row, name)| Choice::new(row, name)).collect();
        let row = Select::new("row", propose::row(language), rows, Some(self.fields.row))
            .beside(LABEL)
            .width(SHORT)
            .on_choose(cx.listener(|page, &row, _, cx| page.change(|fields| fields.row = row, cx)));
        let measures = self.fields.measures.iter().zip(&self.errors.measures);
        let measures = measures.enumerate();
        let measures =
            measures.map(|(index, (fields, errors))| self.measure(index, fields, errors, cx));
        let has_room = self.fields.measures.len() < limits::FIELDS;
        let add = has_room.then(|| {
            Button::new("add-number", propose::add_number(language))
                .focus(&self.fields.add_measure)
                .on_press(cx.listener(|page, _, window, cx| {
                    page.arrange(window, cx, Fields::add_measure);
                }))
        });
        let content = stack(BETWEEN)
            .child(row)
            .children(measures)
            .children(add.map(|add| div().flex().child(add)));
        part("numbers", propose::numbers(language), content, cx)
    }

    /// The controls of one list of categories.
    fn segment(
        &self,
        index: usize,
        fields: &SegmentFields,
        errors: &SegmentErrors,
        cx: &Context<ProposePage>,
    ) -> AnyElement {
        let language = self.language;
        let name = name_or(
            &self.written.segments[index].label,
            propose::categories(language),
        );
        let remove = Button::icon(
            "remove",
            Icon::Close,
            propose::remove(language, name.clone()),
        )
        .on_press(cx.listener(move |page, _, window, cx| {
            page.arrange(window, cx, |fields, window, cx| {
                fields.segments.remove(index);
                window.focus(&fields.add_segment, cx);
            });
        }));
        stack(BETWEEN)
            .id(("segment", fields.label.field.entity_id()))
            .role(Role::Group)
            .aria_label(name)
            .when(index > 0, |controls| {
                controls
                    .pt(BETWEEN)
                    .border_t_1()
                    .border_color(theme(cx).rule)
            })
            .child(text(&fields.label, propose::category(language), &errors.label).after(remove))
            .child(
                text(&fields.lines, propose::levels(language), &errors.levels)
                    .help("levels-help", propose::levels_note(language)),
            )
            .into_any_element()
    }

    fn categories(&self, cx: &Context<ProposePage>) -> AnyElement {
        let language = self.language;
        let segments = self.fields.segments.iter().zip(&self.errors.segments);
        let segments = segments.enumerate();
        let segments =
            segments.map(|(index, (fields, errors))| self.segment(index, fields, errors, cx));
        let has_room = self.fields.segments.len() < limits::SEGMENTS;
        let add = has_room.then(|| {
            Button::new("add-category", propose::add_category(language))
                .focus(&self.fields.add_segment)
                .on_press(cx.listener(|page, _, window, cx| {
                    page.arrange(window, cx, Fields::add_segment);
                }))
        });
        let content = stack(BETWEEN)
            .children(segments)
            .children(add.map(|add| div().flex().child(add)));
        part("categories", propose::categories(language), content, cx)
    }

    fn time(&self, cx: &Context<ProposePage>) -> AnyElement {
        let language = self.language;
        let time = self.fields.time;
        let units = named(UNITS, |unit| propose::units(language, unit));
        let unit = Segmented::new(
            "unit-of-time",
            propose::unit_of_time(language),
            units,
            time.unit(),
        )
        .beside(LABEL)
        .on_choose(cx.listener(|page, &unit, _, cx| {
            page.change(|fields| fields.time.set_unit(unit), cx);
        }));
        // Right after another length of the periods, the core has not said the newest one yet.
        let newest = self.check.map(|check| check.newest);
        let newest = newest.filter(|newest| newest.unit() == time.unit());
        let newest = newest.unwrap_or(time.last);
        let choices = periods(newest, YEARS, &[time.first, time.last], language);
        let first = Select::new(
            "first",
            propose::first(language),
            choices.clone(),
            Some(time.first),
        )
        .beside(LABEL)
        .width(SHORT)
        .on_choose(cx.listener(|page, &first, _, cx| {
            page.change(|fields| fields.time.first = first, cx);
        }));
        let last = Select::new("last", propose::last(language), choices, Some(time.last))
            .beside(LABEL)
            .width(SHORT)
            .focus(&self.fields.last)
            .error(self.errors.periods.clone())
            .on_choose(cx.listener(|page, &last, _, cx| {
                page.change(|fields| fields.time.last = last, cx);
            }));
        let content = stack(BETWEEN).child(unit).child(first).child(last);
        part("time", propose::time(language), content, cx)
    }

    /// The problems of the study as a whole, which belong to no field.
    fn study_problems(&self, cx: &App) -> Option<AnyElement> {
        let texts = &self.errors.study;
        let focus = &self.fields.study;
        (!texts.is_empty()).then(|| {
            stack(M)
                .id("study-problems")
                .role(Role::Group)
                .aria_label(texts.iter().map(Said::lines).collect::<Vec<_>>().join("\n"))
                .track_focus(focus)
                .relative()
                .child(place_of(focus))
                .children(texts.iter().map(|text| problem(text.clone(), cx)))
                .into_any_element()
        })
    }

    fn participation(&self) -> Div {
        let (fields, errors, language) = (self.fields, self.errors, self.language);
        let members = self.check.map(|check| count(check.members));
        let members = members.map(|members| propose::group_note(language, members).into());
        stack(BETWEEN)
            .child(
                text(&fields.min_group, propose::group(language), &errors.group)
                    .width(SHORT)
                    .note(members),
            )
            .child(
                text(
                    &fields.decision_days,
                    propose::decision(language),
                    &errors.decision,
                )
                .width(SHORT),
            )
            .child(
                text(
                    &fields.exchange_hours,
                    propose::exchange(language),
                    &errors.exchange,
                )
                .width(SHORT)
                .help("exchange-help", propose::exchange_note(language)),
            )
    }

    /// The study in short, to look at before the person proposes it.
    fn summary(&self, cx: &App) -> AnyElement {
        let (written, language) = (self.written, self.language);
        let numbers = written.measures.iter().map(|measure| {
            let (label, unit) = (measure.label.trim(), measure.unit.trim());
            match unit {
                "" => label.to_owned(),
                unit => format!("{label} ({unit})"),
            }
        });
        let categories = written.segments.iter().map(|segment| {
            let options = levels(&segment.lines).len();
            propose::options(language, options, segment.label.trim())
        });
        let lines = |lines: Vec<String>| SharedString::from(lines.join("\n"));
        let time = written.time;
        let all = [
            (
                propose::question(language),
                written.title.trim().to_owned().into(),
            ),
            (propose::asked(language), lines(numbers.collect())),
            (
                propose::row(language),
                propose::rows(language, written.row).into(),
            ),
            (propose::categories(language), lines(categories.collect())),
            (
                propose::time(language),
                format::periods(language, time.first, time.last).into(),
            ),
        ];
        let known = all.into_iter().filter(|(_, value)| !value.is_empty());
        let content = facts(known, &theme(cx));
        part("summary", propose::summary(language), content, cx)
    }
}
