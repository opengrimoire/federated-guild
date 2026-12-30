//! Each problem of a draft, beside the field where the person can solve it.

use gpui::SharedString;
use guild_app::{DraftCheck, DraftProblem, Flaw, Language, Spot};

use super::form::{Measure, Written, count_of, levels, shows, whole_number};
use crate::format::count;
use crate::texts::propose;

/// Letters of a wrong name that a sentence shows.
const SHOWN: usize = 40;

type Sentence = Option<SharedString>;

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
    pub study: Vec<SharedString>,
}

/// The problems that the person sees now, with the language of their sentences.
struct Problems {
    shown: Vec<DraftProblem>,
    language: Language,
}

impl Problems {
    fn at(&self, spot: Spot) -> impl Iterator<Item = Flaw> {
        let shown = self.shown.iter();
        shown
            .filter(move |problem| problem.spot == spot)
            .map(|problem| problem.flaw)
    }

    /// A text is wrong because it is empty, or because of its letters.
    fn wrong_text(&self, text: &str) -> SharedString {
        if text.trim().is_empty() {
            propose::empty(self.language).into()
        } else {
            propose::bad_text(self.language).into()
        }
    }

    fn text(&self, spot: Spot, text: &str) -> Sentence {
        self.at(spot).next().map(|_| self.wrong_text(text))
    }

    fn flaw(&self, spot: Spot) -> Sentence {
        let flaw = self.at(spot).next()?;
        Some(propose::flaw(self.language, flaw).in_sight())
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
        // The core says that one of the texts is wrong. It is the empty one, or the longest one.
        let texts = [&written.label, &written.meaning, &written.unit];
        let has_empty = texts.iter().any(|text| text.trim().is_empty());
        let longest = texts.map(|text| text.chars().count()).into_iter().max();
        let text = |text: &str| {
            let is_wrong = if has_empty {
                text.trim().is_empty()
            } else {
                Some(text.chars().count()) == longest
            };
            (flaws.contains(&Flaw::Text) && is_wrong).then(|| self.wrong_text(text))
        };
        let number = |text: &str| {
            let is_other = whole_number(text).is_none();
            is_other.then(|| propose::no_number(self.language).into())
        };
        let sentence = |flaw: Flaw| {
            let is_there = flaws.contains(&flaw);
            is_there.then(|| propose::flaw(self.language, flaw).in_sight())
        };
        MeasureErrors {
            label: sentence(Flaw::Duplicate).or_else(|| text(&written.label)),
            meaning: text(&written.meaning),
            unit: text(&written.unit),
            min: number(&written.min),
            max: number(&written.max).or_else(|| sentence(Flaw::Bounds)),
        }
    }

    fn levels(&self, segment: usize, lines: &str) -> Sentence {
        let language = self.language;
        let wrong = self.shown.iter().find_map(|problem| match problem.spot {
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
                Flaw::Count { min, max } => {
                    Some(propose::category_count(language, count(min), count(max)).into())
                }
                _ => None,
            })
    }

    fn segment_label(&self, segment: usize, label: &str) -> Sentence {
        let flaws = self.at(Spot::Segment { segment });
        let mut flaws = flaws.filter(|flaw| matches!(flaw, Flaw::Text | Flaw::Duplicate));
        Some(match flaws.next()? {
            Flaw::Text => self.wrong_text(label),
            flaw => propose::flaw(self.language, flaw).in_sight(),
        })
    }
}

/// Places each problem beside the field where the person can solve it.
pub fn errors(
    language: Language,
    written: &Written,
    check: Option<&DraftCheck>,
    is_tried: bool,
) -> Errors {
    let all = check.map_or(&[][..], |check| &check.problems);
    // Without options there are no parts, so the number of parts is wrong only because of them.
    let has_bad_options = all.iter().any(|problem| {
        matches!(problem.spot, Spot::Segment { .. }) && matches!(problem.flaw, Flaw::Count { .. })
    });
    let problems = Problems {
        shown: (all.iter().copied())
            .filter(|problem| shows(problem, is_tried))
            .collect(),
        language,
    };
    let measures = written.measures.iter().enumerate();
    let segments = written.segments.iter().enumerate();
    Errors {
        title: problems.text(Spot::Title, &written.title),
        purpose: problems.text(Spot::Purpose, &written.purpose),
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
            .map(|flaw| propose::flaw(language, flaw).in_sight())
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

    /// The errors of a form for a group with this many organizations, after a try.
    fn tried(written: &Written, members: u32) -> Errors {
        let draft = written.draft();
        let check = draft.map(|draft| check_draft(&draft, members, date(2025, 12, 1)));
        errors(ENGLISH, written, check.as_ref(), true)
    }

    fn text(sentence: &Sentence) -> &str {
        sentence.as_deref().unwrap_or_default()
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
        let errors = errors(ENGLISH, &form, None, false);
        assert_eq!(text(&errors.measures[0].min), propose::no_number(ENGLISH));
        assert_eq!(text(&errors.group), propose::no_number(ENGLISH));
        assert_eq!(errors.decision, None);
    }

    #[test]
    fn a_count_that_the_core_cannot_read_is_no_number() {
        let mut form = written();
        form.exchange_hours = "2000000".to_owned();
        let errors = errors(ENGLISH, &form, None, false);
        assert_eq!(text(&errors.exchange), propose::no_number(ENGLISH));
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
        assert_eq!(errors.study, Vec::<SharedString>::new());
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
        assert_eq!(text(&errors.periods), expected.words());
    }
}
