use jiff::civil::date as day_of;

use super::*;
use Language::{En, Es};

/// 31 December 2026, 17:00 in Mexico City.
const MOMENT: i64 = 1_798_758_000;

fn mexico(seconds: i64) -> DateTime {
    let zone = TimeZone::get("America/Mexico_City").expect("the zone is known");
    local(seconds, zone)
}

fn parsed(text: &str) -> Period {
    text.parse().expect("the period is right")
}

#[test]
fn a_moment_has_the_day_and_the_hour_of_the_computer() {
    let moment = mexico(MOMENT);
    assert_eq!(moment_at(En, moment), "December 31 at 5:00 PM");
    assert_eq!(moment_at(Es, moment), "31 de diciembre a las 5:00 p.m.");
    assert_eq!(record_moment_at(En, moment), "December 31, 2026 at 5:00 PM");
    assert_eq!(
        record_moment_at(Es, moment),
        "31 de diciembre de 2026 a las 5:00 p.m."
    );
    assert_eq!(date(En, moment.date()), "December 31, 2026");
    assert_eq!(moment.date().to_string(), "2026-12-31");
}

#[test]
fn midnight_noon_and_one_have_their_own_words() {
    let at = |hour, minute| day_of(2025, 3, 3).at(hour, minute, 0, 0);
    assert_eq!(moment_at(En, at(0, 5)), "March 3 at 12:05 AM");
    assert_eq!(moment_at(En, at(12, 0)), "March 3 at 12:00 PM");
    assert_eq!(moment_at(Es, at(13, 5)), "3 de marzo a la 1:05 p.m.");
    assert_eq!(moment_at(Es, at(11, 59)), "3 de marzo a las 11:59 a.m.");
}

#[test]
fn a_time_outside_the_calendar_still_has_words() {
    assert!(!moment(En, i64::MAX).is_empty());
    assert!(!moment(Es, i64::MIN).is_empty());
    assert!(distance(En, i64::MAX, i64::MIN).is_some());
}

#[test]
fn a_distance_has_hours_below_two_days_and_never_promises_more_time_than_there_is() {
    let words = |language, seconds| distance(language, MOMENT, MOMENT - seconds);
    let english = |seconds| words(En, seconds).unwrap_or_default();
    assert_eq!(english(3 * DAY + 5000), "in 3 days");
    assert_eq!(english(49 * HOUR), "in 2 days");
    assert_eq!(english(2 * HOUR - 1), "in 1 hour");
    assert_eq!(english(90), "in 1 minute");
    assert_eq!(english(-3 * HOUR), "3 hours ago");
    assert_eq!(words(En, 59), None);
    assert_eq!(words(Es, 26 * HOUR).as_deref(), Some("dentro de 26 horas"));
    assert_eq!(words(Es, -2 * DAY).as_deref(), Some("hace 2 días"));
}

#[test]
fn numbers_keep_their_value() {
    assert_eq!(count(999), "999");
    assert_eq!(count(1_234_567), "1,234,567");
    assert_eq!(number(1234.5, 2), "1,234.50");
    assert_eq!(number(-1234.5, 0), "-1,235");
    assert_eq!(decimal("191.750"), "191.750");
    assert_eq!(decimal("-20000.00"), "-20,000.00");
    assert_eq!(decimal("41"), "41");
}

#[test]
fn a_half_goes_away_from_zero_as_a_person_reads_it() {
    assert_eq!(number(1.005, 2), "1.01");
    assert_eq!(number(1.125, 2), "1.13");
    assert_eq!(number(0.5, 0), "1");
    assert_eq!(number(2.5, 0), "3");
    assert_eq!(number(-2.5, 0), "-3");
    assert_eq!(number(999.995, 2), "1,000.00");
    assert_eq!(number(-0.001, 2), "0.00");
    assert_eq!(number(1e21, 0), "1,000,000,000,000,000,000,000");
    assert_eq!(number(1e-7, 3), "0.000");
}

#[test]
fn a_difference_has_its_sign_except_zero() {
    assert_eq!(difference(12.34, 1), "+12.3");
    assert_eq!(difference(-1200.0, 0), "-1,200");
    assert_eq!(difference(0.0, 1), "0.0");
    assert_eq!(difference(0.04, 1), "0.0");
    assert_eq!(difference(-0.04, 1), "0.0");
}

#[test]
fn dates_and_periods_have_the_words_of_each_language() {
    assert_eq!(date(En, day_of(2025, 1, 1)), "January 1, 2025");
    assert_eq!(date(Es, day_of(2025, 12, 31)), "31 de diciembre de 2025");
    assert_eq!(period(En, parsed("2025-03")), "March 2025");
    assert_eq!(period(Es, parsed("2025-03")), "marzo de 2025");
    assert_eq!(period(En, parsed("2025-Q1")), "Q1 2025");
    assert_eq!(period(Es, parsed("2025-Q1")), "Trimestre 1 de 2025");
    assert_eq!(period(Es, parsed("2025")), "2025");
    assert_eq!(short_period(En, parsed("2025-09")), "Sep 2025");
    assert_eq!(short_period(Es, parsed("2025-01")), "ene 2025");
    assert_eq!(short_period(Es, parsed("2025-Q4")), "Trimestre 4 de 2025");
}

#[test]
fn a_list_reads_as_a_sentence() {
    assert_eq!(list(En, &["a", "b"]), "a and b");
    assert_eq!(list(En, &["a", "b", "c"]), "a, b, and c");
    assert_eq!(list(Es, &["enero", "marzo", "mayo"]), "enero, marzo y mayo");
    assert_eq!(list(Es, &["Francia", "Italia"]), "Francia e Italia");
    assert_eq!(list(Es, &["agua", "hielo"]), "agua y hielo");
    assert_eq!(list(Es, &["padres", "hijos"]), "padres e hijos");
    assert_eq!(list(Es, &["uno"]), "uno");
    assert_eq!(list::<&str>(Es, &[]), "");
}

#[test]
fn names_have_the_order_of_a_dictionary() {
    let sorted = |language, names: &[&'static str]| {
        let mut names = names.to_vec();
        names.sort_by(|one, other| compare(language, one, other));
        names
    };
    assert_eq!(
        sorted(
            Es,
            &[
                "Tienda 10",
                "ñandú",
                "tienda 2",
                "Ópera",
                "nube",
                "olmo",
                "(otra)"
            ]
        ),
        [
            "(otra)",
            "nube",
            "ñandú",
            "olmo",
            "Ópera",
            "tienda 2",
            "Tienda 10"
        ]
    );
    assert_eq!(sorted(En, &["nube", "ñandú"]), ["ñandú", "nube"]);
    assert_eq!(sorted(Es, &["Año", "año", "ano"]), ["ano", "año", "Año"]);
}

#[test]
fn a_name_of_a_file_has_no_character_that_a_system_refuses() {
    assert_eq!(
        table_name("¿Ventas: 2025/2026? \"prueba\"", "Result"),
        "¿Ventas 2025 2026 prueba.csv"
    );
    assert_eq!(table_name("../..", "Result"), "Result.csv");
    assert_eq!(table_name(&"x".repeat(300), "Result").len(), 84);
}

/// The mistake: "December 9" for a day of another year.
#[test]
fn a_day_has_its_year_only_in_another_year() {
    let today = day_of(2026, 12, 30);
    let words = |language, day| near_day_at(language, day, today);
    assert_eq!(words(En, day_of(2026, 12, 9)), "December 9");
    assert_eq!(words(Es, day_of(2026, 12, 9)), "9 de diciembre");
    assert_eq!(words(En, day_of(2025, 12, 31)), "December 31, 2025");
}

#[test]
fn a_whole_year_has_the_name_of_the_year() {
    let words = |first, last| periods(En, parsed(first), parsed(last));
    assert_eq!(words("2025-01", "2025-12"), "2025");
    assert_eq!(words("2025-Q1", "2025-Q4"), "2025");
    assert_eq!(words("2025", "2025"), "2025");
    assert_eq!(words("2024", "2025"), "2024 to 2025");
    assert_eq!(words("2025-01", "2025-11"), "January 2025 to November 2025");
    assert_eq!(words("2024-01", "2025-12"), "January 2024 to December 2025");
    assert_eq!(words("2025-03", "2025-03"), "March 2025");
}
