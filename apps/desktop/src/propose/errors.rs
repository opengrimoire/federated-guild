//! Each problem of a draft, beside the field where the person can solve it.

use guild_app::{DraftCheck, DraftProblem, Flaw, Language, Spot};
use guild_study::{is_visible_text, limits};

use super::form::{Measure, Written, count_of, levels, whole_number};
use super::steps::{Step, Way};
use crate::format::count;
use crate::texts::{faults::Said, propose};

/// Letters of a wrong name that a sentence shows.
const SHOWN: usize = 40;

type Sentence = Option<Said>;

/// What the fields of one number say.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MeasureErrors {
    pub label: Sentence,
    pub meaning: Sentence,
    pub unit: Sentence,
    pub min: Sentence,
    pub max: Sentence,
}

/// What the fields of one list of categories say.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SegmentErrors {
    pub label: Sentence,
    pub levels: Sentence,
}

/// What each field says about its own problem.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Errors {
    pub title: Sentence,
    pub purpose: Sentence,
    pub periods: Sentence,
    pub group: Sentence,
    pub decision: Sentence,
    pub exchange: Sentence,
    pub measures: Vec<MeasureErrors>,
    pub segments: Vec<SegmentErrors>,
    /// Problems of the study as a whole.
    pub study: Vec<Said>,
}

impl Errors {
    /// How many problems the person sees in a step.
    pub fn count(&self, step: Step) -> usize {
        let is_there = |sentence: &&Sentence| sentence.is_some();
        match step {
            Step::Template => 0,
            Step::Question => {
                let measures = self.measures.iter();
                let measures =
                    measures.flat_map(|it| [&it.label, &it.meaning, &it.unit, &it.min, &it.max]);
                let all = [&self.title, &self.purpose].into_iter().chain(measures);
                all.filter(is_there).count()
            }
            Step::Parts => {
                let segments = self.segments.iter().flat_map(|it| [&it.label, &it.levels]);
                let all = segments.chain([&self.periods]);
                all.filter(is_there).count() + self.study.len()
            }
            Step::Rules => {
                let all = [&self.group, &self.decision, &self.exchange];
                all.into_iter().filter(is_there).count()
            }
        }
    }

    /// How many problems the person sees in the whole form.
    pub fn total(&self) -> usize {
        Step::ALL.into_iter().map(|step| self.count(step)).sum()
    }

    /// The first step with a problem.
    pub fn first_step(&self) -> Option<Step> {
        Step::ALL.into_iter().find(|&step| self.count(step) > 0)
    }
}

/// The problems of the core, with the steps that the person tried to leave and the language of the sentences.
struct Problems<'a> {
    known: &'a [DraftProblem],
    way: &'a Way,
    language: Language,
}

impl Problems<'_> {
    fn at(&self, spot: Spot) -> impl Iterator<Item = Flaw> {
        let known = self.known.iter();
        known
            .filter(move |problem| problem.spot == spot)
            .map(|problem| problem.flaw)
    }

    /// A text is wrong because of its letters, or because it is empty after the person tried to go on. The page says it without the core, so that the answer about an older text never stands under a newer one.
    fn text(&self, step: Step, text: &str, most: usize) -> Sentence {
        let text = text.trim();
        if text.is_empty() {
            let is_tried = self.way.has_tried(step);
            is_tried.then(|| propose::empty(self.language).into())
        } else {
            let is_wrong = !is_visible_text(text, most);
            is_wrong.then(|| propose::bad_text(self.language).into())
        }
    }

    fn flaw(&self, spot: Spot) -> Sentence {
        let flaw = self.at(spot).next()?;
        Some(propose::flaw(self.language, flaw))
    }

    /// A field for a count says first that its text is no number.
    fn count(&self, spot: Spot, text: &str) -> Sentence {
        if count_of(text).is_none() {
            return Some(propose::no_number(self.language).into());
        }
        match self.at(spot).next() {
            // The group is too small for any number.
            Some(Flaw::Range { min, max }) if max < min => {
                Some(propose::small_group(self.language, count(max), count(min)).into())
            }
            _ => self.flaw(spot),
        }
    }

    fn measure(&self, measure: usize, written: &Measure) -> MeasureErrors {
        let flaws: Vec<Flaw> = self.at(Spot::Measure { measure }).collect();
        let text = |text: &str, most| self.text(Step::Question, text, most);
        let number = |text: &str| {
            let is_other = whole_number(text).is_none();
            is_other.then(|| propose::no_number(self.language).into())
        };
        let sentence = |flaw: Flaw| {
            let is_there = flaws.contains(&flaw);
            is_there.then(|| propose::flaw(self.language, flaw))
        };
        MeasureErrors {
            label: text(&written.label, limits::LABEL).or_else(|| sentence(Flaw::Duplicate)),
            meaning: text(&written.meaning, limits::TEXT),
            unit: text(&written.unit, limits::LABEL),
            min: number(&written.min),
            max: number(&written.max).or_else(|| sentence(Flaw::Bounds)),
        }
    }

    fn levels(&self, segment: usize, lines: &str) -> Sentence {
        let language = self.language;
        let is_tried = self.way.has_tried(Step::Parts);
        if levels(lines).is_empty() {
            return is_tried.then(|| propose::empty(language).into());
        }
        let wrong = self.known.iter().find_map(|problem| match problem.spot {
            Spot::Level {
                segment: known,
                level,
            } if known == segment => Some((level, problem.flaw)),
            _ => None,
        });
        if let Some((level, flaw)) = wrong {
            let levels = levels(lines);
            let name = levels.get(level).map_or("", String::as_str);
            let name: String = name.chars().take(SHOWN).collect();
            let sentence = if flaw == Flaw::Duplicate {
                propose::same_category(language, name)
            } else {
                propose::bad_category(language, name)
            };
            return Some(sentence.into());
        }
        self.at(Spot::Segment { segment })
            .find_map(|flaw| match flaw {
                // The person writes one option after the other, so a short list is a problem only after a try.
                Flaw::Count { min, max } if is_tried => {
                    Some(propose::category_count(language, count(min), count(max)).into())
                }
                _ => None,
            })
    }

    fn segment_label(&self, segment: usize, label: &str) -> Sentence {
        self.text(Step::Parts, label, limits::LABEL).or_else(|| {
            let mut flaws = self.at(Spot::Segment { segment });
            let flaw = flaws.find(|flaw| matches!(flaw, Flaw::Duplicate))?;
            Some(propose::flaw(self.language, flaw))
        })
    }
}

/// Places each problem beside the field where the person can solve it. An empty field is a problem only in a step that the person tried to leave.
pub fn errors(
    language: Language,
    written: &Written,
    check: Option<&DraftCheck>,
    way: &Way,
) -> Errors {
    // While a field for a number has another text, the core cannot look at the study, so its last answer is about an older one.
    let check = check.filter(|_| written.draft().is_some());
    let all = check.map_or(&[][..], |check| &check.problems);
    // Without options there are no parts, so the number of parts is wrong only because of them.
    let has_bad_options = all.iter().any(|problem| {
        matches!(problem.spot, Spot::Segment { .. }) && matches!(problem.flaw, Flaw::Count { .. })
    });
    let problems = Problems {
        known: all,
        way,
        language,
    };
    let measures = written.measures.iter().enumerate();
    let segments = written.segments.iter().enumerate();
    Errors {
        title: problems.text(Step::Question, &written.title, limits::LABEL),
        purpose: problems.text(Step::Question, &written.purpose, limits::TEXT),
        periods: problems.flaw(Spot::Periods),
        group: problems.count(Spot::Group, &written.min_group),
        decision: problems.count(Spot::Decision, &written.decision_days),
        exchange: problems.count(Spot::Exchange, &written.exchange_hours),
        measures: measures
            .map(|(index, measure)| problems.measure(index, measure))
            .collect(),
        segments: segments
            .map(|(index, segment)| SegmentErrors {
                label: problems.segment_label(index, &segment.label),
                levels: problems.levels(index, &segment.lines),
            })
            .collect(),
        study: (problems.at(Spot::Study))
            .filter(|flaw| !(has_bad_options && matches!(flaw, Flaw::Count { .. })))
            .map(|flaw| propose::flaw(language, flaw))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use guild_app::examples::check_draft;
    use jiff::civil::date;

    use super::super::form::tests::written;
    use super::*;

    const ENGLISH: Language = Language::En;

    /// The errors of a form for a group with this many organizations.
    fn on(way: &Way, written: &Written, members: u32) -> Errors {
        let draft = written.draft();
        let check = draft.map(|draft| check_draft(&draft, members, date(2025, 12, 1)));
        errors(ENGLISH, written, check.as_ref(), way)
    }

    /// The errors after the person tried to propose the study.
    fn tried(written: &Written, members: u32) -> Errors {
        let mut way = Way::new();
        way.try_all();
        on(&way, written, members)
    }

    fn text(sentence: &Sentence) -> String {
        let lines = sentence.as_ref().map(Said::lines);
        lines.unwrap_or_default().to_string()
    }

    #[test]
    fn a_form_without_problems_says_nothing() {
        let errors = tried(&written(), 20);
        let nothing = Errors {
            measures: vec![MeasureErrors::default()],
            segments: vec![SegmentErrors::default()],
            ..Errors::default()
        };
        assert_eq!(errors, nothing);
    }

    #[test]
    fn an_empty_text_says_it_at_its_field() {
        let mut form = written();
        form.title = " ".to_owned();
        form.measures[0].unit.clear();
        let errors = tried(&form, 20);
        assert_eq!(text(&errors.title), propose::empty(ENGLISH));
        assert_eq!(text(&errors.measures[0].unit), propose::empty(ENGLISH));
        assert_eq!(errors.measures[0].label, None);
        assert_eq!(errors.purpose, None);
    }

    #[test]
    fn a_text_that_is_too_long_says_it_at_its_field() {
        let mut form = written();
        form.measures[0].label = "a".repeat(500);
        let errors = tried(&form, 20);
        assert_eq!(text(&errors.measures[0].label), propose::bad_text(ENGLISH));
        assert_eq!(errors.measures[0].meaning, None);
    }

    #[test]
    fn a_text_in_the_place_of_a_number_needs_no_answer_of_the_core() {
        let mut form = written();
        form.measures[0].min = "nothing".to_owned();
        form.min_group = "all".to_owned();
        let errors = errors(ENGLISH, &form, None, &Way::new());
        assert_eq!(text(&errors.measures[0].min), propose::no_number(ENGLISH));
        assert_eq!(text(&errors.group), propose::no_number(ENGLISH));
        assert_eq!(errors.decision, None);
    }

    #[test]
    fn a_count_that_the_core_cannot_read_is_no_number() {
        let mut form = written();
        form.exchange_hours = "2000000".to_owned();
        let errors = errors(ENGLISH, &form, None, &Way::new());
        assert_eq!(text(&errors.exchange), propose::no_number(ENGLISH));
    }

    #[test]
    fn an_empty_field_is_a_problem_only_in_a_step_that_the_person_tried_to_leave() {
        let mut form = written();
        form.title.clear();
        form.segments[0].label.clear();
        form.segments[0].lines.clear();
        let mut way = Way::new();
        assert_eq!(on(&way, &form, 20).first_step(), None);
        way.try_before(Step::Parts);
        let errors = on(&way, &form, 20);
        assert_eq!(text(&errors.title), propose::empty(ENGLISH));
        assert_eq!(
            (errors.count(Step::Question), errors.count(Step::Parts)),
            (1, 0)
        );
        way.try_before(Step::Rules);
        let errors = on(&way, &form, 20);
        assert_eq!(errors.count(Step::Parts), 2);
        assert_eq!(errors.first_step(), Some(Step::Question));
    }

    #[test]
    fn a_short_list_of_options_is_a_problem_only_after_a_try() {
        let mut form = written();
        form.segments[0].lines = "Food".to_owned();
        assert_eq!(on(&Way::new(), &form, 20).first_step(), None);
        let errors = tried(&form, 20);
        let expected = propose::category_count(ENGLISH, 2, limits::LEVELS);
        assert_eq!(text(&errors.segments[0].levels), expected);
    }

    #[test]
    fn an_old_answer_of_the_core_says_nothing_about_a_form_that_it_cannot_read() {
        let mut form = written();
        form.measures[0].min = "2,000,000".to_owned();
        let draft = form.draft().unwrap();
        let check = check_draft(&draft, 20, date(2025, 12, 1));
        assert!(!check.problems.is_empty());
        // The person solves the problem, and another field has no number now.
        form.measures[0].min = "0".to_owned();
        form.min_group = "all".to_owned();
        let errors = errors(ENGLISH, &form, Some(&check), &Way::new());
        assert_eq!(errors.first_step(), Some(Step::Rules));
    }

    #[test]
    fn limits_in_the_wrong_order_say_it_at_the_highest_one() {
        let mut form = written();
        form.measures[0].min = "2,000,000".to_owned();
        let errors = tried(&form, 20);
        assert_eq!(
            text(&errors.measures[0].max),
            propose::wrong_bounds(ENGLISH)
        );
        assert_eq!(errors.measures[0].min, None);
    }

    #[test]
    fn two_equal_options_say_which_one() {
        let mut form = written();
        form.segments[0].lines = "Food\nClothes\nFood".to_owned();
        let errors = tried(&form, 20);
        let expected = propose::same_category(ENGLISH, "Food");
        assert_eq!(text(&errors.segments[0].levels), expected);
        assert_eq!(errors.segments[0].label, None);
    }

    #[test]
    fn missing_options_are_no_problem_of_the_whole_study() {
        let mut form = written();
        form.segments[0].lines.clear();
        let errors = tried(&form, 20);
        assert!(errors.segments[0].levels.is_some());
        assert_eq!(errors.study, Vec::new());
    }

    #[test]
    fn a_group_that_is_too_small_says_its_size() {
        let errors = tried(&written(), 3);
        assert_eq!(text(&errors.group), propose::small_group(ENGLISH, "3", "5"));
    }

    #[test]
    fn a_recent_price_says_it_at_the_months() {
        let mut form = written();
        form.time.last = "2025-11".parse().unwrap();
        let errors = tried(&form, 20);
        let expected = propose::flaw(ENGLISH, Flaw::TooRecent);
        assert!(expected.cause.is_some());
        assert_eq!(errors.periods, Some(expected));
    }
}
