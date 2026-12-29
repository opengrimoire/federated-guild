//! The periods that a person can choose.

use guild_app::Language;
use guild_study::Period;

use crate::format;
use crate::parts::options::Choice;

/// Periods from the newest one back, with the name of each one. The kept ones stay in the list, also when they are older or newer.
pub fn periods(
    newest: Period,
    years: i32,
    kept: &[Period],
    language: Language,
) -> Vec<Choice<Period>> {
    let oldest = newest.year() - years;
    let mut periods: Vec<Period> = (0..)
        .map(|back: i32| newest.plus(-back))
        .take_while(|period| period.year() >= oldest)
        .collect();
    periods.extend(kept.iter().filter(|period| period.unit() == newest.unit()));
    periods.sort_unstable_by(|one, other| other.cmp(one));
    periods.dedup();
    periods
        .into_iter()
        .map(|period| Choice::new(period, format::period(language, period)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn period(text: &str) -> Period {
        text.parse().unwrap()
    }

    #[test]
    fn the_newest_period_comes_first() {
        let choices = periods(period("2025-Q2"), 1, &[], Language::En);
        let names: Vec<&str> = choices.iter().map(|choice| choice.label.as_str()).collect();
        assert_eq!(names.len(), 6);
        assert_eq!(choices[0].value, period("2025-Q2"));
        assert_eq!(choices[5].value, period("2024-Q1"));
    }

    #[test]
    fn a_chosen_period_stays_in_the_list_once() {
        let kept = [
            period("2025-03"),
            period("2020-07"),
            period("2025-05"),
            period("2025-Q1"),
        ];
        let choices = periods(period("2025-03"), 0, &kept, Language::Es);
        let values: Vec<String> = choices
            .iter()
            .map(|choice| choice.value.to_string())
            .collect();
        assert_eq!(
            values,
            ["2025-05", "2025-03", "2025-02", "2025-01", "2020-07"]
        );
    }
}
