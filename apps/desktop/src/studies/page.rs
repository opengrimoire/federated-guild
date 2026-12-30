//! The list of the studies: the ones that need a decision, the ones in progress and the ones that ended.

use gpui::{
    AnyElement, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Role,
    SharedString, Styled, Window, div, prelude::*,
};
use guild_app::{GroupView, Overview, Situation, StudyLine};
use guild_member::Membership;

use crate::app::route::{Opens, View};
use crate::copies::{Copies, offer};
use crate::format::period;
use crate::parts::button::Button;
use crate::parts::heading::{section, title};
use crate::parts::row::{BETWEEN, Row};
use crate::parts::said::said;
use crate::parts::space::{M, XS, XXL};
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::faults::trouble;
use crate::texts::{Language, common, groups, language, propose, result, studies};
use crate::theme::{theme, u};
use crate::work::Desk;

/// Smallest width of a side of a line. In a narrower place the state stands below the name.
const SIDE: f32 = 240.0;

/// A part of the list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// The studies that wait for the decision of this organization.
    Decide,
    /// The studies that wait for others or that the computers work on.
    Current,
    /// The studies with a result, and the ones that ended without one.
    Ended,
}

/// The parts in their order on the page.
const PARTS: [Part; 3] = [Part::Decide, Part::Current, Part::Ended];

impl Part {
    /// The part in which a study stands.
    fn of(situation: Situation) -> Self {
        match situation {
            Situation::Proposed => Self::Decide,
            Situation::Open | Situation::Approved | Situation::Running => Self::Current,
            Situation::Missed
            | Situation::Declined
            | Situation::LeftOut
            | Situation::Elsewhere
            | Situation::Stopped { .. }
            | Situation::Done
            | Situation::Finished
            | Situation::Failed { .. }
            | Situation::Expired => Self::Ended,
        }
    }

    fn name(self, language: Language) -> &'static str {
        match self {
            Self::Decide => studies::decide(language),
            Self::Current => studies::current(language),
            Self::Ended => studies::ended(language),
        }
    }
}

/// The page of the studies.
pub struct StudiesPage {
    desk: Entity<Desk>,
    copies: Entity<Copies>,
}

impl EventEmitter<Opens> for StudiesPage {}

/// The months of a study in words.
fn time(language: Language, study: &StudyLine) -> String {
    let first = period(language, study.first_period);
    if study.first_period == study.last_period {
        return first;
    }
    result::range(language, first, period(language, study.last_period))
}

/// The texts of one line: the name, the months and the group, then where the study is and why.
fn texts(
    language: Language,
    study: &StudyLine,
    group: Option<&GroupView>,
    now: i64,
) -> (Vec<String>, Vec<String>) {
    let mut name = vec![study.title.clone(), time(language, study)];
    name.extend(group.map(|group| group.name.clone()));
    let mut state = vec![
        studies::situation(language, study, now)
            .in_sight()
            .to_string(),
    ];
    let reason = studies::reason(language, study.situation);
    state.extend(reason.map(|reason| reason.in_sight().to_string()));
    let fault = study.fault.as_ref();
    state.extend(fault.map(|fault| trouble(language, fault).in_sight().to_string()));
    (name, state)
}

/// What a person can do when there is no study.
enum Empty<'a> {
    /// The person administers this group and it has members, so a study can begin here.
    Propose(&'a GroupView),
    /// No group has let the organization in yet.
    Waiting,
    /// The administrator of a group has to propose one.
    Nothing,
}

impl<'a> Empty<'a> {
    fn of(overview: &'a Overview) -> Self {
        let mut own = overview.groups.iter();
        let own = own.find(|group| group.is_administrator && !group.members.is_empty());
        let mut groups = overview.groups.iter();
        match own {
            Some(group) => Self::Propose(group),
            None if groups.all(|group| group.membership == Membership::Waiting) => Self::Waiting,
            None => Self::Nothing,
        }
    }
}

impl StudiesPage {
    pub fn new(desk: Entity<Desk>, copies: Entity<Copies>) -> Self {
        Self { desk, copies }
    }

    /// One study. The whole line opens its page.
    fn line(
        index: usize,
        study: &StudyLine,
        overview: &Overview,
        now: i64,
        cx: &Context<Self>,
    ) -> AnyElement {
        let language = language(cx);
        let colors = theme(cx);
        let group = overview.groups.iter().find(|group| group.id == study.group);
        let (name, state) = texts(language, study, group, now);
        let spoken = [name.as_slice(), state.as_slice()].concat().join("\n");
        // The first text of a side is the one that a person looks for.
        let side = |texts: Vec<String>| {
            let texts = texts.into_iter().enumerate().map(move |(place, text)| {
                let text = div().child(text);
                if place == 0 {
                    text
                } else {
                    text.note().text_color(colors.text_2)
                }
            });
            div()
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .flex_basis(u(SIDE))
                .min_w_0()
                .children(texts)
        };
        let view = View::Study(study.id);
        let row = Row::new(("study", index), spoken)
            .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(view))))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(XXL)
                    .gap_y(XS)
                    .child(side(name))
                    .child(side(state)),
            );
        div()
            .id(("line", index))
            .role(Role::ListItem)
            .child(row)
            .into_any_element()
    }

    /// The studies of one part, under its name.
    fn part(part: Part, overview: &Overview, now: i64, cx: &Context<Self>) -> Option<AnyElement> {
        let name = part.name(language(cx));
        let studies = overview.studies.iter().enumerate();
        let lines: Vec<AnyElement> = studies
            .filter(|(_, study)| Part::of(study.situation) == part)
            .map(|(index, study)| Self::line(index, study, overview, now, cx))
            .collect();
        if lines.is_empty() {
            return None;
        }
        let list = div()
            .id(("studies", part as usize))
            .role(Role::List)
            .aria_label(name)
            .flex()
            .flex_col()
            .gap(BETWEEN)
            .children(lines);
        let part = div().child(section(name, cx).mb(XS)).child(list);
        Some(part.into_any_element())
    }

    /// What stands in the place of the list when there is no study.
    fn empty(overview: &Overview, cx: &Context<Self>) -> AnyElement {
        let language = language(cx);
        let sentence = |text: SharedString| div().max_w(u(PROSE)).child(said(text));
        match Empty::of(overview) {
            Empty::Propose(group) => {
                let view = View::Propose {
                    group: group.id,
                    template: None,
                };
                let propose = Button::new("propose", propose::title(language))
                    .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(view))));
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(M)
                    .child(sentence(studies::none_proposed(language).in_sight()))
                    .child(propose)
                    .into_any_element()
            }
            Empty::Waiting => sentence(groups::waiting(language).in_sight()).into_any_element(),
            Empty::Nothing => sentence(studies::none(language).in_sight()).into_any_element(),
        }
    }
}

impl Render for StudiesPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let desk = self.desk.read(cx);
        let now = desk.now();
        let content: Vec<AnyElement> = match desk.overview().ready() {
            None => Vec::new(),
            Some(overview) if overview.studies.is_empty() => vec![Self::empty(overview, cx)],
            Some(overview) => {
                let parts = PARTS.into_iter();
                parts
                    .filter_map(|part| Self::part(part, overview, now, cx))
                    .collect()
            }
        };
        div()
            .body()
            .flex()
            .flex_col()
            .gap(XXL)
            .child(title(common::studies(language)))
            .children(offer(&self.copies, cx))
            .children(content)
    }
}
