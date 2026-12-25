//! Numbers as people and programs write them, without losing a digit.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::units::DOLLARS;

/// Digits of a number that the program reads.
const DIGITS: usize = 30;
/// Decimals of a number of a workbook. The rest is noise of its binary form.
const FLOAT_DECIMALS: usize = 30;
/// A binary number has all its whole digits only below this size.
const FLOAT_LIMIT: f64 = 1e18;
/// Digits of a factor, before and after its mark.
const FACTOR_DIGITS: usize = 12;

/// What separates the decimals of a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    /// `1,234.56`
    Point,
    /// `1.234,56`
    Comma,
}

/// An exact number.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Decimal {
    units: i128,
    decimals: u32,
}

impl Eq for Decimal {}

impl PartialEq for Decimal {
    fn eq(&self, other: &Self) -> bool {
        // A comparison without a common scale, because the numbers can be large.
        let short = |number: &Self| {
            let (mut units, mut decimals) = (number.units, number.decimals);
            while decimals > 0 && units % 10 == 0 {
                units /= 10;
                decimals -= 1;
            }
            (units, decimals)
        };
        short(self) == short(other)
    }
}

impl Decimal {
    /// The shortest text of a number of a workbook, which is what its program shows.
    pub(crate) fn from_float(number: f64) -> Option<Self> {
        if !number.is_finite() || number.abs() >= FLOAT_LIMIT {
            return None;
        }
        let text = number.abs().to_string();
        let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
        let part = &part[..part.len().min(FLOAT_DECIMALS)];
        Self::from_digits(number < 0.0, whole, part)
    }

    fn from_digits(negative: bool, whole: &str, part: &str) -> Option<Self> {
        let whole = whole.trim_start_matches('0');
        if whole.len() + part.trim_start_matches('0').len() > DIGITS {
            return None;
        }
        let digits = [whole, part].concat();
        let units: i128 = match digits.as_str() {
            "" => 0,
            digits => digits.parse().ok()?,
        };
        Some(Self {
            units: if negative { -units } else { units },
            decimals: u32::try_from(part.len()).ok()?,
        })
    }

    /// The number times a factor, in units of its last digit. It rounds a half away from zero. `None` when it is too large.
    pub(crate) fn scaled(self, factor: &Factor, decimals: u32) -> Option<i128> {
        let product = self.units.checked_mul(factor.0.units)?;
        let has = self.decimals + factor.0.decimals;
        if has <= decimals {
            return product.checked_mul(10_i128.checked_pow(decimals - has)?);
        }
        // More decimals than an integer has digits: the number is almost zero.
        Some(
            10_i128
                .checked_pow(has - decimals)
                .map_or(0, |divisor| divide_round(product, divisor)),
        )
    }

    pub(crate) fn is_negative(self) -> bool {
        self.units < 0
    }

    /// The whole number, when the number has no decimals.
    pub(crate) fn whole(self) -> Option<i64> {
        let divisor = 10_i128.checked_pow(self.decimals)?;
        (self.units % divisor == 0).then(|| i64::try_from(self.units / divisor).ok())?
    }
}

/// Divides by a positive number and rounds a half away from zero.
pub(crate) fn divide_round(number: i128, divisor: i128) -> i128 {
    let (whole, rest) = (number / divisor, number % divisor);
    // The same as twice the rest against the divisor, but it cannot overflow.
    if rest.abs() >= divisor - rest.abs() {
        whole + number.signum()
    } else {
        whole
    }
}

/// The text is not a factor.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("a factor is a positive number with a decimal point and at most 12 digits on each side")]
pub struct FactorError;

/// Changes the unit of a column, for example from thousands of pesos to pesos. It is exact, and its text is always the same for the same number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Factor(Decimal);

impl Default for Factor {
    fn default() -> Self {
        Self(Decimal {
            units: 1,
            decimals: 0,
        })
    }
}

impl TryFrom<String> for Factor {
    type Error = FactorError;

    fn try_from(text: String) -> Result<Self, FactorError> {
        text.parse()
    }
}

impl std::str::FromStr for Factor {
    type Err = FactorError;

    fn from_str(text: &str) -> Result<Self, FactorError> {
        let (whole, part) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
        let part = part.trim_end_matches('0');
        let valid = |digits: &str| {
            digits.len() <= FACTOR_DIGITS && digits.bytes().all(|byte| byte.is_ascii_digit())
        };
        if whole.is_empty() || !valid(whole) || !valid(part) {
            return Err(FactorError);
        }
        match Decimal::from_digits(false, whole, part) {
            Some(factor) if factor.units > 0 => Ok(Self(factor)),
            _ => Err(FactorError),
        }
    }
}

impl std::fmt::Display for Factor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let decimals = self.0.decimals as usize;
        let digits = format!("{:0>width$}", self.0.units, width = decimals + 1);
        let (whole, part) = digits.split_at(digits.len() - decimals);
        match part {
            "" => formatter.write_str(whole),
            part => write!(formatter, "{whole}.{part}"),
        }
    }
}

impl From<Factor> for String {
    fn from(factor: Factor) -> Self {
        factor.to_string()
    }
}

/// A text that is a number with at least one of the marks.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NumberText {
    /// The number when the point separates the decimals.
    pub(crate) point: Option<Decimal>,
    /// The number when the comma separates them.
    pub(crate) comma: Option<Decimal>,
    /// The currency or the percent sign next to it.
    pub(crate) tag: Option<&'static str>,
    /// Whether the digits have a point.
    pub(crate) has_point: bool,
    /// Whether the digits have a comma.
    pub(crate) has_comma: bool,
}

impl NumberText {
    pub(crate) fn read(text: &str) -> Option<Self> {
        let (negative, body, tag) = strip(text)?;
        let number = |mark| {
            let (whole, part) = divide(body, mark)?;
            Decimal::from_digits(negative, &whole, part)
        };
        let (point, comma) = (number(Mark::Point), number(Mark::Comma));
        (point.is_some() || comma.is_some()).then(|| Self {
            point,
            comma,
            tag,
            has_point: body.contains('.'),
            has_comma: body.contains(','),
        })
    }

    /// The mark that this text proves. `None` when both fit.
    pub(crate) fn proves(&self) -> Option<Mark> {
        match (&self.point, &self.comma) {
            (Some(_), None) => Some(Mark::Point),
            (None, Some(_)) => Some(Mark::Comma),
            _ => None,
        }
    }

    /// Whether the two marks give different numbers.
    pub(crate) fn is_ambiguous(&self) -> bool {
        self.proves().is_none() && self.point != self.comma
    }

    pub(crate) fn with(&self, mark: Mark) -> Option<Decimal> {
        match mark {
            Mark::Point => self.point,
            Mark::Comma => self.comma,
        }
    }
}

/// Texts next to a number and their usual form. The longest comes first.
const TAGS: [(&str, &str); 18] = [
    ("mxn$", "MXN"),
    ("mx$", "MXN"),
    ("us$", "USD"),
    ("mxn", "MXN"),
    ("m.n.", "MXN"),
    ("usd", "USD"),
    ("eur", "EUR"),
    ("cop", "COP"),
    ("ars", "ARS"),
    ("clp", "CLP"),
    ("pen", "PEN"),
    ("gbp", "GBP"),
    ("cad", "CAD"),
    ("brl", "BRL"),
    ("€", "EUR"),
    ("£", "GBP"),
    ("$", "$"),
    ("%", "%"),
];

/// Takes the sign and the tags away: `-$1,234.50 MXN` gives a negative `1,234.50` in `MXN`.
fn strip(text: &str) -> Option<(bool, &str, Option<&'static str>)> {
    let mut body = text.trim();
    let mut negative = false;
    let mut signs = 0;
    let mut tag: Option<&'static str> = None;
    let mut add = |found: &'static str| match tag {
        None => {
            tag = Some(found);
            true
        }
        // "$" next to the code of a currency with this sign says nothing more.
        Some("$") if DOLLARS.contains(&found) => {
            tag = Some(found);
            true
        }
        Some(known) => known == found || (found == "$" && DOLLARS.contains(&known)),
    };
    if let Some(inside) = body
        .strip_prefix('(')
        .and_then(|body| body.strip_suffix(')'))
    {
        (negative, signs) = (true, 1);
        body = inside.trim();
    }
    loop {
        if let Some(rest) = body.strip_prefix(['-', '−', '+']) {
            negative |= !body.starts_with('+');
            signs += 1;
            body = rest.trim_start();
        } else if let Some(rest) = body.strip_suffix(['-', '−']) {
            negative = true;
            signs += 1;
            body = rest.trim_end();
        } else if let Some((rest, found)) = strip_tag(body) {
            if !add(found) {
                return None;
            }
            body = rest;
        } else {
            break;
        }
    }
    (signs <= 1).then_some((negative, body, tag))
}

/// A text without the currencies around it.
pub(crate) fn untagged(text: &str) -> &str {
    let mut body = text.trim();
    while let Some((rest, _)) = strip_tag(body) {
        body = rest;
    }
    body
}

fn strip_tag(body: &str) -> Option<(&str, &'static str)> {
    let is =
        |part: Option<&str>, tag: &str| part.is_some_and(|part| part.eq_ignore_ascii_case(tag));
    TAGS.iter().find_map(|&(tag, name)| {
        if is(body.get(..tag.len()), tag) {
            return Some((body[tag.len()..].trim_start(), name));
        }
        let start = body.len().checked_sub(tag.len())?;
        is(body.get(start..), tag).then(|| (body[..start].trim_end(), name))
    })
}

/// The digits before and after the mark. Groups of thousands must have exactly three digits.
fn divide(body: &str, mark: Mark) -> Option<(String, &str)> {
    let (mark, other) = match mark {
        Mark::Point => ('.', ','),
        Mark::Comma => (',', '.'),
    };
    let (whole, part) = body.split_once(mark).unwrap_or((body, ""));
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(part) || (whole.is_empty() && part.is_empty()) {
        return None;
    }
    if digits(whole) {
        return Some((whole.to_owned(), part));
    }
    let separator = whole.chars().find(|letter| !letter.is_ascii_digit())?;
    if separator != other && !matches!(separator, ' ' | '\u{a0}' | '\u{202f}' | '\'' | '’') {
        return None;
    }
    let mut groups = whole.split(separator);
    let first = groups.next()?;
    let valid = digits(first)
        && (1..=3).contains(&first.len())
        && !first.starts_with('0')
        && groups
            .clone()
            .all(|group| group.len() == 3 && digits(group));
    valid.then(|| (whole.split(separator).collect(), part))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn both(text: &str) -> (Option<i128>, Option<i128>) {
        let one = Factor::default();
        let number = NumberText::read(text);
        let read = |mark| number.as_ref()?.with(mark)?.scaled(&one, 2);
        (read(Mark::Point), read(Mark::Comma))
    }

    #[test]
    fn reads_the_ways_to_write_a_number() {
        let cases = [
            ("1234", Some(123_400), Some(123_400)),
            ("1,234.56", Some(123_456), None),
            ("1.234,56", None, Some(123_456)),
            ("1 234,5", None, Some(123_450)),
            ("1'234.5", Some(123_450), None),
            ("1.234", Some(123), Some(123_400)),
            ("0.125", Some(13), None),
            ("1,234,567", Some(123_456_700), None),
            ("-$1,234.50 MXN", Some(-123_450), None),
            ("($ 5)", Some(-500), Some(-500)),
            ("5-", Some(-500), Some(-500)),
            (".5", Some(50), None),
            ("12 %", Some(1200), Some(1200)),
            ("€ 3", Some(300), Some(300)),
        ];
        for (text, point, comma) in cases {
            assert_eq!(both(text), (point, comma), "{text}");
        }
    }

    #[test]
    fn never_guesses_a_text_that_is_not_exact() {
        let texts = [
            "",
            "-",
            "1.23E+05",
            "12,34,567.8",
            "1,23.4",
            "1.2.3",
            "5 noches",
            "$5 €",
            "--5",
            "(-5)",
            "1 2",
            "0,123,456",
            "5k",
            "1.234.56",
            "#REF!",
            "$",
            "5 mil",
        ];
        for text in texts {
            assert_eq!(NumberText::read(text), None, "{text}");
        }
    }

    #[test]
    fn a_workbook_number_becomes_what_its_program_shows() {
        let one = Factor::default();
        let cases = [
            (0.1 + 0.2, 30),
            (1234.565, 123_457),
            (-2.675, -268),
            (1e-300, 0),
        ];
        for (number, expected) in cases {
            let number = Decimal::from_float(number).unwrap();
            assert_eq!(number.scaled(&one, 2), Some(expected));
        }
        assert!(Decimal::from_float(1e18).is_none());
        assert!(Decimal::from_float(f64::NAN).is_none());
    }

    #[test]
    fn a_factor_has_one_text() {
        let text = |text: &str| text.parse::<Factor>().map(|factor| factor.to_string());
        assert_eq!(text("1000"), Ok("1000".to_owned()));
        assert_eq!(text(" 0.0500 "), Ok("0.05".to_owned()));
        assert_eq!(text("1.0"), Ok("1".to_owned()));
        for wrong in ["0", "", "-1", "1,5", "1e3", "1234567890123", ".5"] {
            assert_eq!(text(wrong), Err(FactorError), "{wrong}");
        }
    }

    proptest! {
        #[test]
        fn formats_of_the_same_number_agree(cents in -10_000_000_000_i128..10_000_000_000) {
            let sign = if cents < 0 { "-" } else { "" };
            let (whole, part) = (cents.unsigned_abs() / 100, cents.unsigned_abs() % 100);
            let digits = whole.to_string();
            let mut groups = String::new();
            for (place, digit) in digits.chars().enumerate() {
                if place > 0 && (digits.len() - place) % 3 == 0 {
                    groups.push(',');
                }
                groups.push(digit);
            }
            let english = format!("{sign}{groups}.{part:02}");
            let swap = |letter| match letter { '.' => ',', ',' => '.', other => other };
            let spanish: String = english.chars().map(swap).collect();
            prop_assert_eq!(both(&english).0, Some(cents));
            prop_assert_eq!(both(&spanish).1, Some(cents));
            let float = Decimal::from_float(cents as f64 / 100.0).unwrap();
            prop_assert_eq!(float.scaled(&Factor::default(), 2), Some(cents));
        }

        #[test]
        fn any_text_is_safe(text in ".{0,40}") {
            let _ = NumberText::read(&text);
        }
    }
}
