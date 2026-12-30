//! The list of the studies: the ones that need a decision, the ones in progress and the ones that ended.

use std::cmp::Reverse;

use gpui::{
    AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, IntoElement, ParentElement,
    Render, Role, Stateful, Styled, Window, div, prelude::*,
};
use guild_app::{GroupView, MIN_ORGANIZATIONS, Overview, Situation, StudyLine};

use crate::app::route::{Opens, View};
use crate::copies::{Copies, offer};
use crate::format::{count, periods};
use crate::groups::OpensGroup;
use crate::parts::button::{Button, Look, at_edge};
use crate::parts::empty::empty;
use crate::parts::heading::section;
use crate::parts::marker::marker;
use crate::parts::page::Page;
use crate::parts::row::{BETWEEN, Row, in_line};
use crate::parts::space::{L, XS, XXL, line, stack};
use crate::parts::style::{LINE, TextStyles};
use crate::studies::next::{Next, can_propose, next};
use crate::study::in_list;
use crate::texts::faults::trouble;
use crate::texts::{Language, common, groups, language, propose, studies};
use crate::theme::{t, theme, u};
use crate::work::Desk;

/// Smallest width of the name in a row. In a narrower place the marker stands below it.
const NAME: f32 = 240.0;
/// How many of the studies that ended are in sight before the person asks for all.
const LATEST: usize = 5;
/// What stands between the months and the group.
const BESIDE: &str = " · ";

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

/// The page of the studies. It has its own frame, because the button of its head depends on the groups.
pub struct StudiesPage {
    desk: Entity<Desk>,
    copies: Entity<Copies>,
    /// The person asked for every study that ended.
    has_all: bool,
    /// The first study that came with them, which gets the focus of the button that brought it.
    newest: FocusHandle,
}

impl EventEmitter<Opens> for StudiesPage {}

impl EventEmitter<OpensGroup> for StudiesPage {}

/// The studies of a part with their places in the overview. In the part of the ones that ended, the latest time to decide comes first.
fn studies_of(part: Part, overview: &Overview) -> Vec<(usize, &StudyLine)> {
    let studies = overview.studies.iter().enumerate();
    let mut studies: Vec<_> = studies
        .filter(|(_, study)| Part::of(study.situation) == part)
        .collect();
    if part == Part::Ended {
        studies.sort_by_key(|(_, study)| Reverse(study.deadline));
    }
    studies
}

/// Where a person proposes a study. With more than one group for it, the person chooses the group first.
fn proposes(overview: &Overview) -> Option<View> {
    let mut groups = overview.groups.iter().filter(|group| can_propose(group));
    let group = groups.next()?;
    Some(if groups.next().is_some() {
        View::Groups
    } else {
        proposes_to(group)
    })
}

fn proposes_to(group: &GroupView) -> View {
    View::Propose {
        group: group.id,
        template: None,
    }
}

impl StudiesPage {
    pub fn new(desk: Entity<Desk>, copies: Entity<Copies>, cx: &mut Context<Self>) -> Self {
        Self {
            desk,
            copies,
            has_all: false,
            newest: cx.focus_handle(),
        }
    }

    /// One study: its name, its months and its group, and where it is. The whole row opens its page.
    fn row(
        index: usize,
        study: &StudyLine,
        overview: &Overview,
        now: i64,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let language = language(cx);
        let colors = theme(cx);
        let group = overview.groups.iter().find(|group| group.id == study.group);
        let group = group.map(|group| group.name.clone());
        let time = periods(language, study.first_period, study.last_period);
        let (kind, state) = in_list(language, study, now);
        let fault = study.fault.as_ref();
        // The page of the study has the cause.
        let fault = fault.map(|fault| trouble(language, fault).lines().to_string());
        let quiet = [Some(time), group].into_iter().flatten();
        let quiet: Vec<String> = quiet.collect();
        let mut spoken = vec![study.title.clone()];
        spoken.extend_from_slice(&quiet);
        spoken.push(state.to_string());
        spoken.extend(fault.clone());
        let note = |text: String| div().note().text_color(colors.text_2).child(text);
        let name = div()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(u(NAME))
            .min_w_0()
            .child(div().child(study.title.clone()))
            .child(note(quiet.join(BESIDE)));
        let view = View::Study(study.id);
        let row = Row::new(("study", index), spoken.join("\n"))
            .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(view))))
            .child(
                line(L)
                    .flex_wrap()
                    .items_start()
                    .gap_y(XS)
                    .child(name)
                    .child(marker(kind, state, cx).min_h(t(LINE))),
            )
            .children(fault.map(note));
        div().id(("line", index)).role(Role::ListItem).child(row)
    }

    /// The studies of one part, under its name.
    fn part(
        &self,
        part: Part,
        overview: &Overview,
        now: i64,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let language = language(cx);
        let name = part.name(language);
        let studies = studies_of(part, overview);
        if studies.is_empty() {
            return None;
        }
        let total = studies.len();
        let is_cut = part == Part::Ended && !self.has_all && total > LATEST;
        let shown = if is_cut { LATEST } else { total };
        let rows = studies.into_iter().take(shown).enumerate();
        let rows = rows.map(|(place, (index, study))| {
            let row = Self::row(index, study, overview, now, cx);
            let is_newest = part == Part::Ended && self.has_all && place == LATEST;
            row.when(is_newest, |row| row.track_focus(&self.newest))
        });
        let list = div()
            .id(("studies", part as usize))
            .role(Role::List)
            .aria_label(name)
            .flex()
            .flex_col()
            .gap(BETWEEN)
            .children(rows);
        let all = is_cut.then(|| {
            Button::new("all-ended", studies::all(language, count(total)))
                .look(Look::Plain)
                .on_press(cx.listener(|page, _, window, cx| {
                    page.has_all = true;
                    window.focus(&page.newest, cx);
                    cx.notify();
                }))
        });
        let part = div()
            .child(section(name, cx).mb(XS))
            .child(in_line(list))
            .children(all.map(|all| div().mt(XS).flex().child(at_edge(all))));
        Some(part.into_any_element())
    }

    /// What stands in the place of the list when there is no study: the one next thing.
    fn empty(overview: &Overview, cx: &Context<Self>) -> Div {
        let language = language(cx);
        let Some(next) = next(&overview.groups) else {
            return div();
        };
        match next {
            Next::Propose(group) => {
                let view = proposes_to(group);
                let propose = Button::new("propose", propose::title(language))
                    .look(Look::Main)
                    .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(view))));
                empty(studies::ready_for_first(language), Some(propose), cx)
            }
            Next::Invite(group) => {
                let id = group.id;
                let open = Button::new("open-group", groups::open(language))
                    .look(Look::Main)
                    .on_press(cx.listener(move |_, _, _, cx| cx.emit(OpensGroup(id))));
                let invite = studies::invite_to(language, &group.name, MIN_ORGANIZATIONS);
                empty(invite, Some(open), cx)
            }
            Next::Wait(group) => empty(groups::waiting(language, &group.name), None, cx),
            Next::Nothing(group) => empty(studies::none(language, &group.name), None, cx),
        }
    }
}

impl Render for StudiesPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let desk = self.desk.read(cx);
        let now = desk.now();
        let overview = desk.overview().ready();
        let has_studies = overview.is_some_and(|overview| !overview.studies.is_empty());
        let content: Vec<AnyElement> = match overview {
            None => Vec::new(),
            Some(overview) if !has_studies => vec![Self::empty(overview, cx).into_any_element()],
            Some(overview) => {
                let parts = PARTS.into_iter();
                parts
                    .filter_map(|part| self.part(part, overview, now, cx))
                    .collect()
            }
        };
        // An empty list has its own button for the next thing.
        let proposes = overview.filter(|_| has_studies).and_then(proposes);
        let propose = proposes.map(|view| {
            Button::new("propose", propose::title(language))
                .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(view))))
        });
        let content = stack(XXL)
            .body()
            .children(offer(&self.copies, cx))
            .children(content);
        let page = Page::new(content).title(common::studies(language));
        match propose {
            Some(propose) => page.action(propose),
            None => page,
        }
    }
}
