//! Numbers, times and lists in the way of each language. English and the Spanish of Mexico both write `1,234.50`.

mod order;

use std::cmp::Ordering;
use std::fmt::Display;

use guild_study::{Field, Period, PeriodUnit};
use jiff::civil::{Date, DateTime};
use jiff::{Timestamp, tz::TimeZone};

use crate::texts::{Language, time};

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// A distance below this has hours, because "1 day" can be almost two.
const HOURS_UNTIL: i64 = 2 * DAY;
/// Characters that a name of a file cannot have on every system.
const REFUSED: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
/// Characters of the name of a file, without its ending.
const LONGEST_NAME: usize = 80;

/// Writes a whole number with a comma between its thousands.
pub fn count(value: impl Display) -> String {
    group(&value.to_string())
}

/// Writes a number with a fixed quantity of decimals, so that the numbers of a column line up.
pub fn number(value: f64, decimals: usize) -> String {
    let text = rounded(value, decimals);
    match text.strip_prefix('-') {
        Some(size) if is_zero(size) => group(size),
        _ => group(&text),
    }
}

/// The decimals of an average. It has at least one, because an average of whole numbers is seldom whole.
pub fn average_decimals(field: &Field) -> usize {
    usize::from(field.decimals).max(1)
}

/// The number that a person reads, so that a subtraction by hand gives the same.
pub fn shown(value: f64, decimals: usize) -> f64 {
    rounded(value, decimals).parse().unwrap_or(value)
}

/// Writes a difference with its sign. The sign is a plain character, so a spreadsheet reads the number.
pub fn difference(value: f64, decimals: usize) -> String {
    let text = number(value, decimals);
    if value < 0.0 || is_zero(&text) {
        text
    } else {
        format!("+{text}")
    }
}

/// Writes a decimal number that the core sends as text, with all its decimals.
pub fn decimal(text: &str) -> String {
    group(text)
}

/// Rounds the shortest text of a number, and a half goes away from zero. The binary value of `1.005` is a little smaller, but a person sees the text.
fn rounded(value: f64, decimals: usize) -> String {
    let text = value.to_string();
    if !value.is_finite() {
        return text;
    }
    let (sign, size) = match text.strip_prefix('-') {
        Some(size) => ("-", size),
        None => ("", text.as_str()),
    };
    let (whole, part) = size.split_once('.').unwrap_or((size, ""));
    let mut digits: Vec<u8> = whole
        .bytes()
        .chain(part.bytes().chain(std::iter::repeat(b'0')).take(decimals))
        .collect();
    if part
        .as_bytes()
        .get(decimals)
        .is_some_and(|next| *next >= b'5')
    {
        add_one(&mut digits);
    }
    let split = digits.len() - decimals;
    let digits = String::from_utf8_lossy(&digits);
    match digits.split_at(split) {
        (whole, "") => format!("{sign}{whole}"),
        (whole, part) => format!("{sign}{whole}.{part}"),
    }
}

/// Adds one to the last digit.
fn add_one(digits: &mut Vec<u8>) {
    for digit in digits.iter_mut().rev() {
        if *digit < b'9' {
            *digit += 1;
            return;
        }
        *digit = b'0';
    }
    digits.insert(0, b'1');
}

fn is_zero(text: &str) -> bool {
    text.bytes()
        .all(|digit| matches!(digit, b'0' | b'.' | b','))
}

/// Puts a comma between the thousands.
fn group(text: &str) -> String {
    let start = text
        .find(|letter: char| letter.is_ascii_digit())
        .unwrap_or(0);
    let end = text.find('.').unwrap_or(text.len());
    let mut grouped = String::with_capacity(text.len() + text.len() / 3);
    for (place, letter) in text.char_indices() {
        if place > start && place < end && (end - place).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(letter);
    }
    grouped
}

/// Writes a day of a file, such as "March 3, 2025".
pub fn date(language: Language, date: Date) -> String {
    time::day_of(language, date.day(), month(language, date), date.year())
}

/// Writes a day in the time zone of the computer. The times of the core are seconds since 1970.
pub fn day(language: Language, seconds: i64) -> String {
    date(language, local(seconds, TimeZone::system()).date())
}

/// Writes a day before now. The year is there only when it is not the year of now.
pub fn near_day(language: Language, seconds: i64, now: i64) -> String {
    let zone = TimeZone::system();
    near_day_at(
        language,
        local(seconds, zone.clone()).date(),
        local(now, zone).date(),
    )
}

fn near_day_at(language: Language, day: Date, today: Date) -> String {
    if day.year() == today.year() {
        time::near_day_of(language, day.day(), month(language, day))
    } else {
        date(language, day)
    }
}

/// Writes a day and an hour near today, in the time zone of the computer.
pub fn moment(language: Language, seconds: i64) -> String {
    moment_at(language, local(seconds, TimeZone::system()))
}

/// Writes a day with its year and an hour, for something that a person reads years later.
pub fn record_moment(language: Language, seconds: i64) -> String {
    record_moment_at(language, local(seconds, TimeZone::system()))
}

/// Writes a day for the name of a file. Names in this order sort by time.
pub fn sortable_day(seconds: i64) -> String {
    local(seconds, TimeZone::system()).date().to_string()
}

fn moment_at(language: Language, moment: DateTime) -> String {
    let day = time::near_day_of(language, moment.day(), month(language, moment.date()));
    with_hour(language, &day, moment)
}

fn record_moment_at(language: Language, moment: DateTime) -> String {
    with_hour(language, &date(language, moment.date()), moment)
}

fn with_hour(language: Language, day: &str, moment: DateTime) -> String {
    let hour = match moment.hour() % 12 {
        0 => 12,
        hour => hour,
    };
    let text = format!("{hour}:{:02}", moment.minute());
    let text = if moment.hour() < 12 {
        time::morning(language, text)
    } else {
        time::afternoon(language, text)
    };
    if hour == 1 {
        time::at_one(language, day, text)
    } else {
        time::at(language, day, text)
    }
}

/// The day and the hour of a clock. A time outside the calendar becomes the nearest one.
fn local(seconds: i64, zone: TimeZone) -> DateTime {
    let nearest = if seconds < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    Timestamp::from_second(seconds)
        .unwrap_or(nearest)
        .to_zoned_datetime(zone)
        .datetime()
}

fn month(language: Language, date: Date) -> &'static str {
    name_of(
        time::months(language),
        usize::from(date.month().unsigned_abs()) - 1,
    )
}

fn name_of(months: &[&'static str; 12], place: usize) -> &'static str {
    months.get(place).copied().unwrap_or_default()
}

/// A time in its largest unit, never more than there is: the seconds of the unit and how many there are. Less than a minute has no words.
fn largest_unit(size: u64) -> Option<(i64, usize)> {
    let unit = if size < MINUTE.unsigned_abs() {
        return None;
    } else if size < HOUR.unsigned_abs() {
        MINUTE
    } else if size < HOURS_UNTIL.unsigned_abs() {
        HOUR
    } else {
        DAY
    };
    let amount = usize::try_from(size / unit.unsigned_abs()).unwrap_or(usize::MAX);
    Some((unit, amount))
}

/// Says the time from now until a moment, in days, hours or minutes. It never says more time than there is, and less than a minute has no words.
pub fn distance(language: Language, seconds: i64, now: i64) -> Option<String> {
    let left = seconds.saturating_sub(now);
    let (unit, amount) = largest_unit(left.unsigned_abs())?;
    let (ahead, ago): (fn(_, _) -> _, fn(_, _) -> _) = match unit {
        MINUTE => (time::in_minutes, time::minutes_ago),
        HOUR => (time::in_hours, time::hours_ago),
        _ => (time::in_days, time::days_ago),
    };
    Some(if left > 0 {
        ahead(language, amount)
    } else {
        ago(language, amount)
    })
}

/// Says how much time is left until a moment, by the rules of [`distance`]. A moment that passed has no words.
pub fn left(language: Language, seconds: i64, now: i64) -> Option<String> {
    let left = u64::try_from(seconds.saturating_sub(now)).ok()?;
    let (unit, amount) = largest_unit(left)?;
    Some(match unit {
        MINUTE => time::minutes_to_decide(language, amount),
        HOUR => time::hours_to_decide(language, amount),
        _ => time::days_to_decide(language, amount),
    })
}

/// The name of a period, such as "March 2025".
pub fn period(language: Language, period: Period) -> String {
    match period.unit() {
        PeriodUnit::Month => {
            let month = name_of(time::months(language), period.position());
            time::month_of(language, month, period.year())
        }
        PeriodUnit::Quarter => time::quarter_of(language, period.position() + 1, period.year()),
        PeriodUnit::Year => period.year().to_string(),
    }
}

/// The time from the first period to the last one. A whole year has the name of the year.
pub fn periods(language: Language, first: Period, last: Period) -> String {
    let in_year = match first.unit() {
        PeriodUnit::Month => 12,
        PeriodUnit::Quarter => 4,
        PeriodUnit::Year => 1,
    };
    let is_year = first.unit() == last.unit()
        && first.year() == last.year()
        && first.position() == 0
        && last.position() + 1 == in_year;
    if is_year {
        first.year().to_string()
    } else if first == last {
        period(language, first)
    } else {
        time::range_of(language, period(language, first), period(language, last))
    }
}

/// The short name of a period, for the axis of a chart.
pub fn short_period(language: Language, period: Period) -> String {
    match period.unit() {
        PeriodUnit::Month => {
            let month = name_of(time::short_months(language), period.position());
            time::short_month_of(language, month, period.year())
        }
        PeriodUnit::Quarter | PeriodUnit::Year => self::period(language, period),
    }
}

/// Writes several names in one sentence.
pub fn list<T: AsRef<str>>(language: Language, names: &[T]) -> String {
    let Some((last, rest)) = names.split_last() else {
        return String::new();
    };
    let last = last.as_ref();
    let before_i = sounds_as_i(last);
    match rest {
        [] => last.to_owned(),
        [one] if before_i => time::two_before_i(language, one.as_ref(), last),
        [one] => time::two(language, one.as_ref(), last),
        some => {
            let some: Vec<&str> = some.iter().map(AsRef::as_ref).collect();
            let some = some.join(", ");
            if before_i {
                time::many_before_i(language, some, last)
            } else {
                time::many(language, some, last)
            }
        }
    }
}

/// Tells whether Spanish changes the "y" before a word into "e".
fn sounds_as_i(word: &str) -> bool {
    let word = word.to_lowercase();
    let sound = word.strip_prefix('h').unwrap_or(&word);
    let is_i = sound.starts_with(['i', 'í']);
    // "Hielo" and "hiato" start with the sound of a "y".
    let is_y = word.starts_with("hie") || word.starts_with("hia");
    is_i && !is_y
}

/// The order of a dictionary, where "Tienda 2" comes before "Tienda 10".
pub fn compare(language: Language, one: &str, other: &str) -> Ordering {
    order::compare(language, one, other)
}

/// The letters of a text without accents and capital letters, to look for it.
pub fn fold(text: &str) -> String {
    order::fold(text)
}

/// Makes a name for a CSV file from the title of a study.
pub fn table_name(title: &str, other: &str) -> String {
    let clean: String = title
        .chars()
        .map(|letter| {
            if letter.is_control() || REFUSED.contains(&letter) {
                ' '
            } else {
                letter
            }
        })
        .collect();
    let words: Vec<&str> = clean.split_whitespace().collect();
    let name: String = words
        .join(" ")
        .trim_start_matches(['.', ' '])
        .chars()
        .take(LONGEST_NAME)
        .collect();
    let name = match name.trim() {
        "" => other,
        name => name,
    };
    format!("{name}.csv")
}

#[cfg(test)]
mod tests;
