//! What the administrator wrote in the form of a study.

use guild_app::{DraftProblem, Flaw, MeasureDraft, SegmentDraft, Spot, StudyDraft};
use guild_study::{Combine, Period, PeriodUnit, RowUnit};

/// The largest number that counts something, such as days. The core refuses it with a reason, and a larger one is no count at all.
const MOST: i64 = 1_000_000;
/// Digits of a whole number at most, and between two commas.
const DIGITS: usize = 15;
const BETWEEN_COMMAS: usize = 3;

/// Reads a whole number. It can have spaces, and commas between its thousands.
pub fn whole_number(text: &str) -> Option<i64> {
    let compact: String = text
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .collect();
    let digits = compact.strip_prefix('-').unwrap_or(&compact);
    let mut groups = digits.split(',');
    let first = groups.next().unwrap_or_default();
    let has_commas = digits.contains(',');
    let fits = !first.is_empty()
        && digits
            .bytes()
            .all(|letter| letter == b',' || letter.is_ascii_digit())
        && groups.all(|group| group.len() == BETWEEN_COMMAS)
        && (!has_commas || first.len() <= BETWEEN_COMMAS);
    let number: String = compact.chars().filter(|&letter| letter != ',').collect();
    let count = number.len() - usize::from(number.starts_with('-'));
    (fits && count <= DIGITS)
        .then(|| number.parse().ok())
        .flatten()
}

/// Reads a number that counts something.
pub fn count_of(text: &str) -> Option<u32> {
    let number = whole_number(text).filter(|number| (0..=MOST).contains(number))?;
    u32::try_from(number).ok()
}

/// The options that a person wrote, one in each line.
pub fn levels(lines: &str) -> Vec<String> {
    let lines = lines.lines().map(str::trim);
    lines
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A number to compare, as the person wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measure {
    pub label: String,
    pub meaning: String,
    pub unit: String,
    pub decimals: u8,
    pub min: String,
    pub max: String,
    pub combine: Combine,
    pub commercial: bool,
}

/// A list of categories, as the person wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub label: String,
    /// One option in each line.
    pub lines: String,
}

/// The whole form, with each field as the person wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub title: String,
    pub purpose: String,
    pub row: RowUnit,
    pub time: Time,
    pub measures: Vec<Measure>,
    pub segments: Vec<Segment>,
    pub min_group: String,
    pub decision_days: String,
    pub exchange_hours: String,
}

impl Written {
    /// The study for the core, or nothing while a field for a number has another text.
    pub fn draft(&self) -> Option<StudyDraft> {
        let measures = self.measures.iter().map(|measure| {
            Some(MeasureDraft {
                label: measure.label.clone(),
                meaning: measure.meaning.clone(),
                unit: measure.unit.clone(),
                decimals: measure.decimals,
                min: whole_number(&measure.min)?,
                max: whole_number(&measure.max)?,
                combine: measure.combine,
                commercial: measure.commercial,
            })
        });
        let segments = self.segments.iter().map(|segment| SegmentDraft {
            label: segment.label.clone(),
            levels: levels(&segment.lines),
        });
        Some(StudyDraft {
            title: self.title.clone(),
            purpose: self.purpose.clone(),
            row: self.row,
            first_period: self.time.first,
            last_period: self.time.last,
            measures: measures.collect::<Option<_>>()?,
            segments: segments.collect(),
            min_group: count_of(&self.min_group)?,
            decision_days: count_of(&self.decision_days)?,
            exchange_hours: count_of(&self.exchange_hours)?,
        })
    }
}

/// The first and the last period of the study. Both have the same unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    pub first: Period,
    pub last: Period,
    /// The periods got another length, so the end of the study can be too new.
    has_new_unit: bool,
}

impl Time {
    pub fn new(first: Period, last: Period) -> Self {
        Self {
            first,
            last,
            has_new_unit: false,
        }
    }

    pub fn unit(&self) -> PeriodUnit {
        self.last.unit()
    }

    /// Changes the length of the periods. The study keeps its months, except the ones at the end that are too new.
    pub fn set_unit(&mut self, unit: PeriodUnit) {
        *self = Self {
            first: self.first.first_as(unit),
            last: self.last.last_as(unit),
            has_new_unit: true,
        };
    }

    /// After another length of the periods, moves the study back until its last period is old enough. It answers whether the study changed.
    pub fn limit(&mut self, newest: Period) -> bool {
        if !self.has_new_unit || newest.unit() != self.unit() {
            return false;
        }
        let last = self.last.min(newest);
        let limited = Self::new(self.first.min(last), last);
        let is_other = (limited.first, limited.last) != (self.first, self.last);
        *self = limited;
        is_other
    }
}

/// Whether the person sees a problem now. An empty field is a problem only after the person tried to propose the study.
pub fn shows(problem: &DraftProblem, is_tried: bool) -> bool {
    is_tried
        || !matches!(
            problem,
            DraftProblem {
                flaw: Flaw::Text,
                ..
            } | DraftProblem {
                spot: Spot::Segment { .. },
                flaw: Flaw::Count { .. },
            }
        )
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn period(text: &str) -> Period {
        text.parse().unwrap()
    }

    /// A form that is ready to propose.
    pub fn written() -> Written {
        Written {
            title: "How much do we sell?".to_owned(),
            purpose: "To compare the months.".to_owned(),
            row: RowUnit::Day,
            time: Time::new(period("2025-01"), period("2025-06")),
            measures: vec![Measure {
                label: "Income".to_owned(),
                meaning: "Everything sold in one day.".to_owned(),
                unit: "MXN".to_owned(),
                decimals: 2,
                min: "0".to_owned(),
                max: "1,000,000".to_owned(),
                combine: Combine::Sum,
                commercial: true,
            }],
            segments: vec![Segment {
                label: "Sector".to_owned(),
                lines: "Food\n\n  Clothes  \n".to_owned(),
            }],
            min_group: "15".to_owned(),
            decision_days: "7".to_owned(),
            exchange_hours: "24".to_owned(),
        }
    }

    #[test]
    fn a_whole_number_can_have_commas_and_spaces() {
        assert_eq!(whole_number("1,000,000"), Some(1_000_000));
        assert_eq!(whole_number(" -12 000 "), Some(-12_000));
        assert_eq!(whole_number("999999999999999"), Some(999_999_999_999_999));
        assert_eq!(whole_number("1000"), Some(1000));
    }

    #[test]
    fn another_text_is_no_whole_number() {
        for text in [
            "",
            "-",
            "1.5",
            "1,00",
            "1000,000",
            ",100",
            "1,",
            "1e3",
            "--1",
            "1-",
            "٣",
            "9999999999999999",
            "1,000,000,000,000,000",
        ] {
            assert_eq!(whole_number(text), None, "{text}");
        }
    }

    #[test]
    fn a_count_is_never_negative_or_enormous() {
        assert_eq!(count_of("1,000,000"), Some(1_000_000));
        assert_eq!(count_of("-1"), None);
        assert_eq!(count_of("1000001"), None);
    }

    #[test]
    fn a_draft_has_what_the_person_wrote() {
        let draft = written().draft().unwrap();
        assert_eq!(draft.segments[0].levels, ["Food", "Clothes"]);
        assert_eq!(draft.measures[0].max, 1_000_000);
        assert_eq!(draft.min_group, 15);
    }

    #[test]
    fn a_wrong_number_gives_no_draft() {
        let mut form = written();
        form.measures[0].max = "many".to_owned();
        assert_eq!(form.draft(), None);
        let mut form = written();
        form.decision_days = "a week".to_owned();
        assert_eq!(form.draft(), None);
    }

    #[test]
    fn another_length_of_the_periods_keeps_the_months_and_then_the_newest_period() {
        let mut time = Time::new(period("2025-02"), period("2025-08"));
        time.set_unit(PeriodUnit::Quarter);
        assert_eq!(
            (time.first, time.last),
            (period("2025-Q1"), period("2025-Q3"))
        );
        assert!(!time.limit(period("2025-08")), "an answer about months");
        assert!(time.limit(period("2025-Q2")));
        assert_eq!(
            (time.first, time.last),
            (period("2025-Q1"), period("2025-Q2"))
        );
    }

    #[test]
    fn a_study_shorter_than_its_new_period_moves_back_as_a_whole() {
        let mut time = Time::new(period("2025-02"), period("2025-08"));
        time.set_unit(PeriodUnit::Year);
        assert!(time.limit(period("2024")));
        assert_eq!((time.first, time.last), (period("2024"), period("2024")));
    }

    #[test]
    fn the_app_moves_no_period_that_the_person_chose() {
        let mut time = Time::new(period("2025-02"), period("2025-08"));
        assert!(!time.limit(period("2025-05")));
        assert_eq!(time.last, period("2025-08"));
    }

    #[test]
    fn an_empty_field_is_a_problem_after_a_try() {
        let empty = DraftProblem {
            spot: Spot::Title,
            flaw: Flaw::Text,
        };
        let no_options = DraftProblem {
            spot: Spot::Segment { segment: 0 },
            flaw: Flaw::Count { min: 2, max: 60 },
        };
        let order = DraftProblem {
            spot: Spot::Periods,
            flaw: Flaw::Order,
        };
        assert!(!shows(&empty, false) && shows(&empty, true));
        assert!(!shows(&no_options, false) && shows(&no_options, true));
        assert!(shows(&order, false));
    }
}
