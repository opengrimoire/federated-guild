//! A study that an administrator prepares, from a template to the proposal.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use guild_compute::check_size;
use guild_data::plain;
use guild_member::{Stop, system_clock};
use guild_protocol::limits::MAX_EXCHANGE_SECONDS;
use guild_protocol::{GroupId, ProposalId};
use guild_study::{
    Analysis, Combine, FORMAT, Field, Level, Measure, Period, PeriodUnit, Problem, RowUnit, Rules,
    Segment, Statistic, Study, limits,
};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::{App, Fault, Result};

/// With fewer organizations, many parts of a result stay hidden. The tests with synthetic organizations gave this number.
pub const USEFUL_GROUP: u32 = 20;
/// Organizations with data that a visible part needs, so a group with fewer has no study.
pub const MIN_ORGANIZATIONS: u32 = 5;
/// Rows that a visible part needs.
const MIN_ROWS: u32 = 3;
/// Rows of one organization.
const MAX_ROWS: u32 = 200_000;
/// Days that a person can have to decide.
const DECISION_DAYS: RangeInclusive<u32> = 1..=60;
/// Hours that a computer can be off.
const EXCHANGE_HOURS: RangeInclusive<u32> = 1..=MAX_EXCHANGE_SECONDS / HOUR;
const HOUR: u32 = 60 * 60;
const DAY: i64 = 24 * 60 * 60;

/// A question that many groups have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    /// The income of each day.
    Income,
    /// The average spend of a customer.
    Spend,
    /// The part of the places that is used.
    Occupancy,
    /// The days until an answer.
    Days,
    /// Another number.
    Own,
}

impl Template {
    /// Every template, in the order of a list.
    pub const ALL: [Self; 5] = [
        Self::Income,
        Self::Spend,
        Self::Occupancy,
        Self::Days,
        Self::Own,
    ];
}

/// A number to compare.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasureDraft {
    /// Its name.
    pub label: String,
    /// What it means exactly.
    pub meaning: String,
    /// Its unit.
    pub unit: String,
    /// Its decimals.
    pub decimals: u8,
    /// The lowest accepted number, in the unit.
    pub min: i64,
    /// The highest accepted number, in the unit.
    pub max: i64,
    /// How several numbers of one row of the study become one.
    pub combine: Combine,
    /// Whether recent numbers could break competition law.
    pub commercial: bool,
}

/// A way to divide the numbers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentDraft {
    /// Its name.
    pub label: String,
    /// The names of its categories.
    pub levels: Vec<String>,
}

/// A study as a person writes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudyDraft {
    /// The title.
    pub title: String,
    /// Why the group wants it.
    pub purpose: String,
    /// What one row is.
    pub row: RowUnit,
    /// The first period.
    pub first_period: Period,
    /// The last period.
    pub last_period: Period,
    /// The numbers.
    pub measures: Vec<MeasureDraft>,
    /// The categories.
    pub segments: Vec<SegmentDraft>,
    /// Organizations that the study needs to start.
    pub min_group: u32,
    /// Days to decide.
    pub decision_days: u32,
    /// Hours that a computer can be off before the study goes on without it.
    pub exchange_hours: u32,
}

/// Where a problem of a draft is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "place", rename_all = "snake_case")]
pub enum Spot {
    /// The title.
    Title,
    /// The purpose.
    Purpose,
    /// The periods.
    Periods,
    /// A number.
    Measure {
        /// Its place in the draft.
        measure: usize,
    },
    /// All categories of a segment.
    Segment {
        /// Its place in the draft.
        segment: usize,
    },
    /// One category.
    Level {
        /// The place of the segment in the draft.
        segment: usize,
        /// The place of the category in the segment.
        level: usize,
    },
    /// The size of the group.
    Group,
    /// The days to decide.
    Decision,
    /// The hours that a computer can be off.
    Exchange,
    /// The study as a whole.
    Study,
}

/// What is wrong in a draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Flaw {
    /// A text is empty, too long or has hidden characters.
    Text,
    /// Two names are the same.
    Duplicate,
    /// There are too few or too many.
    Count {
        /// Fewest accepted.
        min: usize,
        /// Most accepted.
        max: usize,
    },
    /// The first period is after the last one, or both have another length.
    Order,
    /// The limits are reversed, equal or too large.
    Bounds,
    /// A number is not in its range.
    Range {
        /// Lowest accepted.
        min: u32,
        /// Highest accepted.
        max: u32,
    },
    /// The last period has not ended.
    Future,
    /// The last period is too recent for a commercial number.
    TooRecent,
    /// The study has too many numbers for the secure sum.
    TooLarge,
    /// Together with earlier studies, it could show a few organizations.
    Unsafe {
        /// Why.
        reason: Stop,
    },
    /// Something that the draft cannot express.
    Other,
}

/// A problem of a draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct DraftProblem {
    /// Where it is.
    #[serde(flatten)]
    pub spot: Spot,
    /// What it is.
    pub flaw: Flaw,
}

/// What the program says about a draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DraftCheck {
    /// What the person has to change.
    pub problems: Vec<DraftProblem>,
    /// Parts of the result: each period, category and number.
    pub parts: usize,
    /// Organizations of the group.
    pub members: u32,
    /// Whether many parts can stay hidden, because the group is small.
    pub is_small: bool,
    /// Organizations with data that a part needs to be visible.
    pub min_organizations: u32,
    /// The newest period that the study can have.
    pub newest: Period,
}

/// An identifier that is always the same for the same name, so that later studies recognize the same number.
fn identifier(label: &str, other: &str, used: &mut BTreeSet<String>) -> String {
    let mut id = String::new();
    for letter in plain(label).chars() {
        if letter.is_ascii_alphanumeric() {
            id.push(letter);
        } else if !id.is_empty() && !id.ends_with('_') {
            id.push('_');
        }
    }
    id.truncate(limits::ID);
    let id = id.trim_end_matches('_');
    let id = if id.is_empty() { other } else { id };
    let mut found = id.to_owned();
    let mut number = 2;
    while !used.insert(found.clone()) {
        let end = format!("_{number}");
        found = format!("{}{end}", &id[..id.len().min(limits::ID - end.len())]);
        number += 1;
    }
    found
}

fn same_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<usize> {
    let mut seen = BTreeSet::new();
    let known = names.enumerate().filter(|(_, name)| {
        let name = plain(name);
        !name.is_empty() && !seen.insert(name)
    });
    known.map(|(place, _)| place).collect()
}

fn range(accepted: &RangeInclusive<u32>) -> Flaw {
    Flaw::Range {
        min: *accepted.start(),
        max: *accepted.end(),
    }
}

impl StudyDraft {
    fn new(template: Template, members: u32, today: Date) -> Self {
        let (row, decimals, max, combine, commercial) = match template {
            Template::Income => (RowUnit::Day, 2, 10_000_000, Combine::Sum, true),
            Template::Spend => (RowUnit::Day, 2, 20_000, Combine::Mean, true),
            Template::Occupancy => (RowUnit::Day, 1, 100, Combine::Mean, true),
            Template::Days => (RowUnit::Record, 0, 730, Combine::Mean, false),
            Template::Own => (RowUnit::Day, 2, 1_000_000, Combine::Mean, true),
        };
        let now = Period::containing(PeriodUnit::Month, today);
        let mut draft = Self {
            title: String::new(),
            purpose: String::new(),
            row,
            first_period: now,
            last_period: now,
            measures: vec![MeasureDraft {
                label: String::new(),
                meaning: String::new(),
                unit: String::new(),
                decimals,
                min: 0,
                max,
                combine,
                commercial,
            }],
            segments: vec![SegmentDraft {
                label: String::new(),
                levels: vec![String::new(); 2],
            }],
            // One organization that does not answer must not stop the study of the others.
            min_group: members
                .saturating_sub(members / 4)
                .clamp(MIN_ORGANIZATIONS, USEFUL_GROUP),
            decision_days: 7,
            exchange_hours: 24,
        };
        draft.last_period = draft.newest(today);
        draft.first_period = draft.last_period.plus(1 - PeriodUnit::Month.per_year());
        draft
    }

    /// The study that the group would see.
    fn study(&self) -> Study {
        // The problems of a study name its parts with these words.
        let words = [
            "title", "purpose", "fields", "segments", "cells", "measures",
        ];
        let mut used = BTreeSet::from(words.map(str::to_owned));
        let fields: Vec<Field> = self
            .measures
            .iter()
            .map(|measure| {
                let unit = 10_i64.saturating_pow(u32::from(measure.decimals));
                Field {
                    id: identifier(&measure.label, "number", &mut used),
                    label: measure.label.trim().to_owned(),
                    meaning: measure.meaning.trim().to_owned(),
                    unit: measure.unit.trim().to_owned(),
                    decimals: measure.decimals,
                    min: measure.min.saturating_mul(unit),
                    max: measure.max.saturating_mul(unit),
                    combine: measure.combine,
                    commercial: measure.commercial,
                }
            })
            .collect();
        let segments = self.segments.iter().map(|segment| {
            // A segment never has the identifier of a number, so that a problem has one place.
            let id = identifier(&segment.label, "category", &mut used);
            let mut used = BTreeSet::new();
            let levels = segment.levels.iter().map(|level| Level {
                id: identifier(level, "option", &mut used),
                label: level.trim().to_owned(),
            });
            Segment {
                id,
                label: segment.label.trim().to_owned(),
                levels: levels.collect(),
            }
        });
        Study {
            format: FORMAT,
            title: self.title.trim().to_owned(),
            purpose: self.purpose.trim().to_owned(),
            row: self.row,
            first_period: self.first_period,
            last_period: self.last_period,
            segments: segments.collect(),
            analysis: Analysis::Benchmark {
                measures: fields
                    .iter()
                    .map(|field| Measure {
                        field: field.id.clone(),
                        statistics: vec![Statistic::Organizations],
                    })
                    .collect(),
            },
            fields,
            rules: Rules {
                min_organizations: MIN_ORGANIZATIONS,
                min_rows: MIN_ROWS,
                min_group: self.min_group,
                max_rows: MAX_ROWS,
            },
        }
    }

    /// The newest period that has ended and is old enough for these numbers.
    fn newest(&self, today: Date) -> Period {
        let mut study = self.study();
        let mut period = Period::containing(self.last_period.unit(), today);
        // The delay for commercial numbers is shorter than this.
        for _ in 0..=limits::COMMERCIAL_DELAY_MONTHS + 1 {
            (study.first_period, study.last_period) = (period, period);
            if study.timing_problems(today).is_empty() {
                break;
            }
            period = period.plus(-1);
        }
        period
    }

    /// Finds everything that the person has to change. The texts are checked here, because a study only knows its identifiers.
    fn problems(&self, study: &Study, today: Date) -> Vec<DraftProblem> {
        let mut problems = Vec::new();
        let mut add = |spot, flaw| {
            let problem = DraftProblem { spot, flaw };
            if !problems.contains(&problem) {
                problems.push(problem);
            }
        };
        let names = |segment: &SegmentDraft| same_names(segment.levels.iter().map(String::as_str));
        for measure in same_names(self.measures.iter().map(|it| it.label.as_str())) {
            add(Spot::Measure { measure }, Flaw::Duplicate);
        }
        for segment in same_names(self.segments.iter().map(|it| it.label.as_str())) {
            add(Spot::Segment { segment }, Flaw::Duplicate);
        }
        for (segment, draft) in self.segments.iter().enumerate() {
            for level in names(draft) {
                add(Spot::Level { segment, level }, Flaw::Duplicate);
            }
            for (level, label) in draft.levels.iter().enumerate() {
                if !guild_study::is_visible_text(label.trim(), limits::LABEL) {
                    add(Spot::Level { segment, level }, Flaw::Text);
                }
            }
        }
        if !DECISION_DAYS.contains(&self.decision_days) {
            add(Spot::Decision, range(&DECISION_DAYS));
        }
        if !EXCHANGE_HOURS.contains(&self.exchange_hours) {
            add(Spot::Exchange, range(&EXCHANGE_HOURS));
        }
        let measure = |id: &str| study.fields.iter().position(|field| field.id == id);
        let segment = |id: &str| study.segments.iter().position(|segment| segment.id == id);
        let spot = |id: &str| match (id, measure(id), segment(id)) {
            ("title", ..) => Some(Spot::Title),
            ("purpose", ..) => Some(Spot::Purpose),
            (_, Some(measure), _) => Some(Spot::Measure { measure }),
            (_, _, Some(segment)) => Some(Spot::Segment { segment }),
            _ => None,
        };
        let all = [study.problems(), study.timing_problems(today)];
        let has_order = self.first_period.unit() == self.last_period.unit()
            && self.first_period <= self.last_period;
        for problem in all.into_iter().flatten() {
            match problem {
                Problem::Text(id) => {
                    // The texts of the categories are above.
                    if let Some(spot) = spot(&id) {
                        add(spot, Flaw::Text);
                    }
                }
                // The periods already have their own problem.
                Problem::Count { list, .. } if list == "cells" && !has_order => {}
                Problem::Count { list, min, max, .. } => {
                    add(spot(&list).unwrap_or(Spot::Study), Flaw::Count { min, max });
                }
                Problem::Periods { .. } => add(Spot::Periods, Flaw::Order),
                Problem::Bounds(id) => add(spot(&id).unwrap_or(Spot::Study), Flaw::Bounds),
                Problem::Rule { min, max, .. } => add(Spot::Group, Flaw::Range { min, max }),
                Problem::Future(_) => add(Spot::Periods, Flaw::Future),
                Problem::TooRecent(_) => add(Spot::Periods, Flaw::TooRecent),
                Problem::Format(_)
                | Problem::Identifier(_)
                | Problem::Duplicate(_)
                | Problem::Unknown(_)
                | Problem::Unused(_)
                | Problem::Logarithm(_)
                | Problem::TargetAsFeature(_)
                | Problem::Model(_) => add(Spot::Study, Flaw::Other),
            }
        }
        problems
    }

    /// What the program says about a draft without the earlier studies of the group. `study` is what the group would see.
    fn check(&self, study: &Study, members: u32, today: Date) -> DraftCheck {
        let mut problems = self.problems(study, today);
        if self.min_group > members {
            let (min, max) = (MIN_ORGANIZATIONS, members);
            problems.retain(|problem| problem.spot != Spot::Group);
            problems.push(DraftProblem {
                spot: Spot::Group,
                flaw: Flaw::Range { min, max },
            });
        }
        // The size needs a valid study.
        if study.problems().is_empty() && check_size(study, members).is_err() {
            problems.push(DraftProblem {
                spot: Spot::Study,
                flaw: Flaw::TooLarge,
            });
        }
        DraftCheck {
            problems,
            parts: study.cell_count().saturating_mul(study.fields.len()),
            members,
            is_small: members.min(self.min_group) < USEFUL_GROUP,
            min_organizations: MIN_ORGANIZATIONS,
            newest: self.newest(today),
        }
    }

    /// Begins a study as the app does, for an example.
    #[cfg(any(test, feature = "examples"))]
    pub(crate) fn example(template: Template, members: u32, today: Date) -> Self {
        Self::new(template, members, today)
    }

    /// Checks a draft as the app does, for an example. It knows no earlier study.
    #[cfg(any(test, feature = "examples"))]
    pub(crate) fn example_check(&self, members: u32, today: Date) -> DraftCheck {
        self.check(&self.study(), members, today)
    }
}

impl App {
    /// Begins a study from a template. The interface fills its texts.
    ///
    /// # Errors
    ///
    /// Fails when this installation does not administer the group.
    pub async fn start_draft(&self, group: &GroupId, template: Template) -> Result<StudyDraft> {
        let members = self.administered(group).await?;
        let today = self.desk().await?.runtime.today()?;
        Ok(StudyDraft::new(template, members, today))
    }

    /// Organizations of a group that this installation administers.
    async fn administered(&self, id: &GroupId) -> Result<u32> {
        let groups = self.desk().await?.runtime.groups().await?;
        let group = groups.into_iter().find(|group| group.id == *id);
        let group = group.ok_or(Fault::Unknown)?;
        if !group.is_administrator {
            return Err(Fault::NotAdministrator);
        }
        Ok(u32::try_from(group.members.len()).unwrap_or(u32::MAX))
    }

    /// Looks for problems in a draft. Nothing leaves this computer.
    ///
    /// # Errors
    ///
    /// Fails when this installation does not administer the group.
    pub async fn check_draft(&self, group: &GroupId, draft: &StudyDraft) -> Result<DraftCheck> {
        let members = self.administered(group).await?;
        let runtime = &self.desk().await?.runtime;
        let study = draft.study();
        let mut check = draft.check(&study, members, runtime.today()?);
        // The earlier studies only matter for a valid one.
        if study.problems().is_empty()
            && let Some(reason) = runtime.refusal(group, &study).await?
        {
            check.problems.push(DraftProblem {
                spot: Spot::Study,
                flaw: Flaw::Unsafe { reason },
            });
        }
        Ok(check)
    }

    /// Proposes a study to the organizations of the group.
    ///
    /// # Errors
    ///
    /// Fails when the draft has a problem, or when the server does not accept it.
    pub async fn propose(&self, group: &GroupId, draft: &StudyDraft) -> Result<ProposalId> {
        let check = self.check_draft(group, draft).await?;
        if let Some(problem) = check.problems.first() {
            return Err(match problem.flaw {
                Flaw::Future => Fault::Future,
                Flaw::TooRecent => Fault::TooRecent,
                Flaw::Unsafe { reason } => Fault::UnsafeGroup { reason },
                _ => Fault::UnfitStudy,
            });
        }
        let end = system_clock()() + i64::from(draft.decision_days) * DAY;
        let exchange = draft.exchange_hours.saturating_mul(HOUR);
        let desk = self.desk().await?;
        let proposed = desk
            .runtime
            .propose(group, draft.study(), end, exchange)
            .await;
        desk.changed().await;
        Ok(proposed?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Date = jiff::civil::date(2026, 12, 25);

    fn draft() -> StudyDraft {
        let mut draft = StudyDraft::new(Template::Spend, 24, TODAY);
        draft.title = "Average spend per visit".to_owned();
        draft.purpose = "See which departments sell well".to_owned();
        draft.measures[0].label = "Gasto por visita".to_owned();
        draft.measures[0].meaning = "The average ticket of the day".to_owned();
        draft.measures[0].unit = "MXN".to_owned();
        draft.segments[0].label = "Department".to_owned();
        draft.segments[0].levels = vec!["Food".to_owned(), "Artesanía".to_owned()];
        draft
    }

    fn problems(change: impl FnOnce(&mut StudyDraft)) -> Vec<(Spot, Flaw)> {
        let mut draft = draft();
        change(&mut draft);
        let found = draft.problems(&draft.study(), TODAY);
        found.iter().map(|it| (it.spot, it.flaw)).collect()
    }

    #[test]
    fn a_template_begins_with_a_year_that_is_old_enough() {
        let draft = draft();
        assert_eq!(problems(|_| ()), []);
        assert_eq!(draft.last_period.to_string(), "2026-08");
        assert_eq!(draft.first_period.to_string(), "2025-09");
        // Other numbers only need a period that ended.
        let days = StudyDraft::new(Template::Days, 24, TODAY);
        assert_eq!(days.last_period.to_string(), "2026-11");
    }

    #[test]
    fn a_new_study_only_needs_its_texts() {
        for template in [
            Template::Income,
            Template::Spend,
            Template::Occupancy,
            Template::Days,
            Template::Own,
        ] {
            let draft = StudyDraft::new(template, 3, TODAY);
            let found = draft.problems(&draft.study(), TODAY);
            assert!(!found.is_empty());
            assert!(found.iter().all(|it| it.flaw == Flaw::Text), "{found:?}");
        }
    }

    #[test]
    fn each_problem_has_the_place_where_the_person_can_solve_it() {
        let measure = Spot::Measure { measure: 0 };
        let segment = Spot::Segment { segment: 0 };
        let level = Spot::Level {
            segment: 0,
            level: 1,
        };
        assert_eq!(problems(|it| it.title.clear()), [(Spot::Title, Flaw::Text)]);
        assert_eq!(
            problems(|it| it.purpose = " ".to_owned()),
            [(Spot::Purpose, Flaw::Text)]
        );
        assert_eq!(
            problems(|it| it.measures[0].unit.clear()),
            [(measure, Flaw::Text)]
        );
        assert_eq!(
            problems(|it| it.measures[0].max = 0),
            [(measure, Flaw::Bounds)]
        );
        assert_eq!(
            problems(|it| it.segments[0].label.clear()),
            [(segment, Flaw::Text)]
        );
        assert_eq!(
            problems(|it| it.segments[0].levels[1].clear()),
            [(level, Flaw::Text)]
        );
        assert_eq!(
            problems(|it| it.segments[0].levels[1] = "FOOD ".to_owned()),
            [(level, Flaw::Duplicate)]
        );
        let one = |it: &mut StudyDraft| it.segments[0].levels.truncate(1);
        assert!(matches!(
            problems(one)[..],
            [(place, Flaw::Count { min: 2, .. })] if place == segment
        ));
        assert_eq!(
            problems(|it| it.first_period = it.last_period.plus(1)),
            [(Spot::Periods, Flaw::Order)]
        );
        assert_eq!(
            problems(|it| it.last_period = it.last_period.plus(1)),
            [(Spot::Periods, Flaw::TooRecent)]
        );
        assert!(
            problems(|it| it.last_period = it.last_period.plus(5))
                .contains(&(Spot::Periods, Flaw::Future))
        );
        assert!(matches!(
            problems(|it| it.min_group = 2)[..],
            [(Spot::Group, Flaw::Range { .. })]
        ));
        assert_eq!(
            problems(|it| it.decision_days = 0),
            [(Spot::Decision, range(&DECISION_DAYS))]
        );
        assert_eq!(
            problems(|it| it.exchange_hours = 400),
            [(Spot::Exchange, range(&EXCHANGE_HOURS))]
        );
    }

    #[test]
    fn the_same_name_always_gets_the_same_identifier() {
        let mut used = BTreeSet::new();
        assert_eq!(
            identifier("Gasto por visita", "number", &mut used),
            "gasto_por_visita"
        );
        assert_eq!(
            identifier(" GASTO  por visita!", "number", &mut used),
            "gasto_por_visita_2"
        );
        assert_eq!(identifier("Artesanía", "number", &mut used), "artesania");
        assert_eq!(identifier("%", "number", &mut used), "number");
        let long = "a".repeat(100);
        assert_eq!(identifier(&long, "number", &mut used).len(), limits::ID);
        assert_eq!(identifier(&long, "number", &mut used).len(), limits::ID);
    }

    #[test]
    fn a_name_that_is_also_a_word_of_a_problem_keeps_its_place() {
        let found = problems(|it| {
            it.measures[0].label = "Title".to_owned();
            it.measures[0].unit.clear();
        });
        assert_eq!(found, [(Spot::Measure { measure: 0 }, Flaw::Text)]);
    }
}
