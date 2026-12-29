//! The form of a study, its check by the core, and what the study does beside it.

use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, EventEmitter, IntoElement, ParentElement, Render, Role,
    SharedString, Styled, Task, Window, div, prelude::*,
};
use guild_app::{DraftCheck, Fault, GroupId, Language, ProposalId, Template};
use guild_study::{Combine, PeriodUnit, RowUnit, limits};

use super::errors::{Errors, MeasureErrors, SegmentErrors, errors};
use super::fields::{Fields, MeasureFields, SegmentFields, Text};
use super::form::Written;
use super::outcome::outcome;
use crate::assets::Icon;
use crate::format::count;
use crate::parts::beside::Beside;
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::field::TextField;
use crate::parts::focus::reveal;
use crate::parts::heading::{section, small};
use crate::parts::late::Late;
use crate::parts::options::Choice;
use crate::parts::period::periods;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::segmented::Segmented;
use crate::parts::select::Select;
use crate::parts::style::TextStyles;
use crate::texts::{common, faults, language, propose};
use crate::theme::{ROOT, theme, u};
use crate::work::{Loaded, Work};

/// How long the form stays still before the core looks at the study.
const PAUSE: Duration = Duration::from_millis(300);
/// Years before the newest period that a study can begin.
const YEARS: i32 = 10;
/// From this width of the window on, what the study does stands beside the form.
const WIDE: f32 = 808.0;
/// Width of what the study does, and its space to the form.
const SIDE: f32 = 272.0;
const SPACE: f32 = 48.0;
/// Space between two controls, and between two controls of the same line.
const BETWEEN: f32 = 20.0;
const NEXT: f32 = 16.0;
/// The least width of a control beside another one.
const HALF: f32 = 200.0;

const ROWS: [RowUnit; 4] = [RowUnit::Record, RowUnit::Day, RowUnit::Week, RowUnit::Month];
const UNITS: [PeriodUnit; 3] = [PeriodUnit::Month, PeriodUnit::Quarter, PeriodUnit::Year];
const COMBINES: [Combine; 2] = [Combine::Sum, Combine::Mean];

/// The group has a new study.
pub struct Proposed(pub ProposalId);

/// What the core did with a study that the person proposes.
enum Answer {
    Proposed(ProposalId),
    /// The study has problems, so nothing left this computer.
    Wrong(DraftCheck),
}

/// The page where the administrator writes a study for one group.
pub struct ProposePage {
    group: GroupId,
    template: Template,
    fields: Loaded<Fields>,
    /// What the core said last about the study.
    check: Option<DraftCheck>,
    /// The check that comes next. Another one takes its place, so an old answer never replaces a newer one.
    checking: Option<Task<()>>,
    /// Why the core could not look at the study.
    fault: Option<Fault>,
    proposing: Doing,
    /// The person tried to propose the study, so the empty fields are problems now.
    is_tried: bool,
}

impl EventEmitter<Proposed> for ProposePage {}

impl ProposePage {
    pub fn new(
        group: GroupId,
        template: Template,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut page = Self {
            group,
            template,
            fields: Loaded::Waiting,
            check: None,
            checking: None,
            fault: None,
            proposing: Doing::default(),
            is_tried: false,
        };
        page.start(window, cx);
        page
    }

    /// Whether the page is the study of this group from this template.
    pub fn is_for(&self, group: GroupId, template: Template) -> bool {
        self.group == group && self.template == template
    }

    /// Asks the core for a new study.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fields = Loaded::Waiting;
        cx.notify();
        let (group, template) = (self.group, self.template);
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { core.start_draft(&group, template).await });
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            // The page or the window can be closed.
            let _ = page.update_in(cx, |page, window, cx| {
                let start = propose::start(language(cx), template);
                let fields = answer.map(|draft| Fields::new(&draft, start.as_ref(), window, cx));
                page.fields = fields.into();
                page.look(Duration::ZERO, cx);
            });
        })
        .detach();
    }

    /// After a change of the person. The first check comes at once.
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        self.proposing.forget();
        let pause = if self.check.is_some() {
            PAUSE
        } else {
            Duration::ZERO
        };
        self.look(pause, cx);
    }

    /// Asks the core what is wrong with the study now, after a pause.
    fn look(&mut self, pause: Duration, cx: &mut Context<Self>) {
        cx.notify();
        self.checking = None;
        let written = self.fields.ready().map(|fields| fields.written(cx));
        // Without a number in each of its fields, the page says the problem alone.
        let Some(draft) = written.and_then(|written| written.draft()) else {
            return;
        };
        let work = cx.global::<Work>().clone();
        let group = self.group;
        self.checking = Some(cx.spawn(async move |page, cx| {
            if !pause.is_zero() {
                cx.background_executor().timer(pause).await;
            }
            let answer =
                work.run(move |core| async move { core.check_draft(&group, &draft).await });
            let answer = answer.await;
            let _ = page.update(cx, |page, cx| page.checked(answer, cx));
        }));
    }

    fn checked(&mut self, answer: Result<DraftCheck, Fault>, cx: &mut Context<Self>) {
        self.checking = None;
        cx.notify();
        match answer {
            Ok(check) => {
                self.fault = None;
                let newest = check.newest;
                let is_limited = match &mut self.fields {
                    Loaded::Ready(fields) => fields.time.limit(newest),
                    Loaded::Waiting | Loaded::Fault(_) => false,
                };
                if is_limited {
                    // The answer was about months that the study does not have now.
                    self.look(Duration::ZERO, cx);
                } else {
                    self.check = Some(check);
                }
            }
            Err(fault) => self.fault = Some(fault),
        }
    }

    /// Changes something that is no text.
    fn change(&mut self, change: impl FnOnce(&mut Fields), cx: &mut Context<Self>) {
        if let Loaded::Ready(fields) = &mut self.fields {
            change(fields);
            self.changed(cx);
        }
    }

    /// Changes one number to compare.
    fn change_measure(
        &mut self,
        index: usize,
        change: impl FnOnce(&mut MeasureFields),
        cx: &mut Context<Self>,
    ) {
        let change = |fields: &mut Fields| {
            if let Some(measure) = fields.measures.get_mut(index) {
                change(measure);
            }
        };
        self.change(change, cx);
    }

    /// Adds or removes a part of the study. The answers before counted the parts in another way.
    fn arrange(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        arrange: impl FnOnce(&mut Fields, &mut Window, &mut Context<Self>),
    ) {
        if let Loaded::Ready(fields) = &mut self.fields {
            arrange(fields, window, cx);
            if let Some(check) = &mut self.check {
                check.problems.clear();
            }
            self.proposing.forget();
            self.look(Duration::ZERO, cx);
            reveal(cx);
        }
    }

    /// Proposes the study, or shows the first problem that it still has.
    pub fn propose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Loaded::Ready(fields) = &self.fields else {
            return;
        };
        if self.proposing.is_running() {
            return;
        }
        self.is_tried = true;
        cx.notify();
        let Some(draft) = fields.written(cx).draft() else {
            self.show_problem(window, cx);
            return;
        };
        // The core looks at the study as it is now, before it proposes it.
        self.checking = None;
        let group = self.group;
        self.proposing.starts(
            |page: &mut Self| &mut page.proposing,
            move |core| async move {
                let check = core.check_draft(&group, &draft).await?;
                if check.problems.is_empty() {
                    core.propose(&group, &draft).await.map(Answer::Proposed)
                } else {
                    Ok(Answer::Wrong(check))
                }
            },
            |page, answer, window, cx| match answer {
                Answer::Proposed(study) => cx.emit(Proposed(study)),
                // The person changed the study in the meantime, and its next check is on its way.
                Answer::Wrong(_) if page.checking.is_some() => {}
                Answer::Wrong(check) => {
                    page.checked(Ok(check), cx);
                    page.show_problem(window, cx);
                }
            },
            window,
            cx,
        );
    }

    /// What each field says now.
    fn errors(&self, written: &Written, language: Language) -> Errors {
        errors(language, written, self.check.as_ref(), self.is_tried)
    }

    /// Goes to the first field with a problem.
    fn show_problem(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Loaded::Ready(fields) = &self.fields else {
            return;
        };
        let errors = self.errors(&fields.written(cx), language(cx));
        if let Some(focus) = fields.first_wrong(&errors, cx) {
            window.focus(&focus, cx);
            reveal(cx);
        }
    }

    /// The form that the person writes in.
    #[cfg(any(test, feature = "scenes"))]
    pub fn fields(&self) -> Option<&Fields> {
        self.fields.ready()
    }

    /// Whether the person tried to propose the study.
    #[cfg(any(test, feature = "scenes"))]
    pub fn is_tried(&self) -> bool {
        self.is_tried
    }
}

/// A place for a text with its label.
fn text(text: &Text, label: &'static str, error: &Option<SharedString>) -> TextField {
    TextField::new(&text.field, label).error(error.clone())
}

/// Two controls beside each other. In a narrow place the second one goes below.
fn pair(first: impl IntoElement, second: impl IntoElement) -> Div {
    let half = |control: AnyElement| {
        div()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(u(HALF))
            .min_w_0()
            .child(control)
    };
    div()
        .flex()
        .flex_wrap()
        .items_start()
        .gap_x(u(NEXT))
        .gap_y(u(BETWEEN))
        .child(half(first.into_any_element()))
        .child(half(second.into_any_element()))
}

/// Controls one below the other.
fn column() -> Div {
    div().flex().flex_col().gap(u(BETWEEN))
}

/// A part of the form with its name.
fn part(id: &'static str, name: &'static str, content: Div, cx: &App) -> AnyElement {
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(name)
        .mt(u(32.0))
        .child(section(name, cx).mb(u(16.0)))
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
struct Shown<'a> {
    fields: &'a Fields,
    written: &'a Written,
    errors: &'a Errors,
    check: Option<&'a DraftCheck>,
    language: Language,
}

impl Shown<'_> {
    fn question(&self) -> Div {
        let (fields, errors, language) = (self.fields, self.errors, self.language);
        column()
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
        let top = is_one_of_many.then(|| {
            let remove = propose::remove(language, name.clone());
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(u(8.0))
                .pt(u(12.0))
                .border_t_1()
                .border_color(theme(cx).rule)
                .child(small(name.clone()))
                .child(
                    Button::icon("remove", Icon::Close, remove).on_press(cx.listener(
                        move |page, _, window, cx| {
                            page.arrange(window, cx, |fields, window, cx| {
                                fields.measures.remove(index);
                                window.focus(&fields.add_measure, cx);
                            });
                        },
                    )),
                )
        });
        let decimals = (0..=limits::DECIMALS).map(|count| Choice::new(count, count.to_string()));
        let decimals = Select::new(
            "decimals",
            propose::decimals(language),
            decimals.collect(),
            Some(fields.decimals),
        )
        .on_choose(cx.listener(move |page, &decimals, _, cx| {
            page.change_measure(index, |measure| measure.decimals = decimals, cx);
        }));
        let limits = div()
            .flex()
            .flex_col()
            .gap(u(4.0))
            .child(pair(
                text(&fields.min, propose::min(language), &errors.min),
                text(&fields.max, propose::max(language), &errors.max),
            ))
            .child(
                div()
                    .note()
                    .text_color(theme(cx).text_3)
                    .child(said(propose::bounds_note(language))),
            );
        let together = propose::together(language, self.fields.row).map(|label| {
            let choices = named(COMBINES, |value| propose::combines(language, value));
            Segmented::new("together", label, choices, fields.combine).on_choose(cx.listener(
                move |page, &combine, _, cx| {
                    page.change_measure(index, |measure| measure.combine = combine, cx);
                },
            ))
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
        .note((fields.commercial).then(|| propose::commercial_note(language).into()))
        .on_choose(cx.listener(move |page, &commercial, _, cx| {
            page.change_measure(index, |measure| measure.commercial = commercial, cx);
        }));
        let meaning = text(&fields.meaning, propose::meaning(language), &errors.meaning)
            .note(Some(propose::meaning_note(language).into()));
        // The controls of a number keep their state when another number goes away.
        let controls = column()
            .id(("measure", fields.label.field.entity_id()))
            .children(top)
            .child(text(&fields.label, propose::label(language), &errors.label))
            .child(meaning)
            .child(pair(
                text(&fields.unit, propose::unit(language), &errors.unit),
                decimals,
            ))
            .child(limits)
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
        let content = column()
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
        let label = div()
            .flex()
            .items_start()
            .gap(u(8.0))
            .child(div().flex_1().min_w_0().child(text(
                &fields.label,
                propose::category(language),
                &errors.label,
            )))
            // The button stands beside the control, below the line of the label.
            .child(div().flex_none().mt(u(24.0)).child(remove));
        column()
            .id(("segment", fields.label.field.entity_id()))
            .role(Role::Group)
            .aria_label(name)
            .pb(u(BETWEEN))
            .border_b_1()
            .border_color(theme(cx).rule)
            .child(label)
            .child(
                text(&fields.lines, propose::levels(language), &errors.levels)
                    .note(Some(propose::levels_note(language).into())),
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
        let content = column()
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
        .on_choose(cx.listener(|page, &first, _, cx| {
            page.change(|fields| fields.time.first = first, cx);
        }));
        let last = Select::new("last", propose::last(language), choices, Some(time.last))
            .focus(&self.fields.last)
            .error(self.errors.periods.clone())
            .on_choose(cx.listener(|page, &last, _, cx| {
                page.change(|fields| fields.time.last = last, cx);
            }));
        let content = column().child(unit).child(pair(first, last));
        part("time", propose::time(language), content, cx)
    }

    fn participation(&self, cx: &App) -> AnyElement {
        let (fields, errors, language) = (self.fields, self.errors, self.language);
        let members = self.check.map(|check| count(check.members));
        let members = members.map(|members| propose::group_note(language, members).into());
        let content = column()
            .child(text(&fields.min_group, propose::group(language), &errors.group).note(members))
            .child(text(
                &fields.decision_days,
                propose::decision(language),
                &errors.decision,
            ))
            .child(
                text(
                    &fields.exchange_hours,
                    propose::exchange(language),
                    &errors.exchange,
                )
                .note(Some(propose::exchange_note(language).into())),
            );
        let name = propose::participation(language);
        part("participation", name, content, cx)
    }
}

impl ProposePage {
    /// The whole form, with what the study does beside it.
    fn form(&self, fields: &Fields, window: &Window, cx: &Context<Self>) -> AnyElement {
        let language = language(cx);
        let written = fields.written(cx);
        let errors = self.errors(&written, language);
        let shown = Shown {
            fields,
            written: &written,
            errors: &errors,
            check: self.check.as_ref(),
            language,
        };
        let form = div()
            .child(shown.question())
            .child(shown.numbers(cx))
            .child(shown.categories(cx))
            .child(shown.time(cx))
            .child(shown.participation(cx));
        let send = Button::new("propose", propose::propose(language))
            .look(Look::Main)
            .busy(common::loading(language), self.proposing.is_running())
            .on_press(cx.listener(|page, _, window, cx| page.propose(window, cx)));
        let fault = self.proposing.fault().or(self.fault.as_ref());
        let fault = fault.map(|fault| faults::fault(language, fault).into());
        let problems = errors.study.iter().cloned();
        let end = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(u(12.0))
            .children(problems.map(|text| problem(text, cx)))
            .child(send)
            .children(fault.map(|text: SharedString| problem(text, cx)));
        let outcome = outcome(&written, shown.check, cx);
        let is_wide = window.viewport_size().width / window.rem_size() * ROOT >= WIDE;
        if is_wide {
            let left = div().flex_1().min_w_0().child(form).child(end.mt(u(32.0)));
            div()
                .flex()
                .gap(u(SPACE))
                .child(left)
                .child(Beside::new(u(SIDE), u(0.0), outcome))
                .into_any_element()
        } else {
            column()
                .gap(u(32.0))
                .child(form)
                .child(outcome)
                .child(end)
                .into_any_element()
        }
    }
}

impl Render for ProposePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let content = match &self.fields {
            Loaded::Waiting => Late::new("start", common::loading(language))
                .in_line()
                .into_any_element(),
            Loaded::Ready(fields) => self.form(fields, window, cx),
            Loaded::Fault(fault) => {
                let again = faults::is_passing(fault).then(|| {
                    Button::new("start-again", common::try_again(language))
                        .on_press(cx.listener(|page, _, window, cx| page.start(window, cx)))
                });
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(u(12.0))
                    .child(problem(faults::fault(language, fault), cx))
                    .children(again)
                    .into_any_element()
            }
        };
        div().body().child(content)
    }
}
