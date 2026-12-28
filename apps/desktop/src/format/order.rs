//! The order of a dictionary: accents and capital letters matter only between equal words, and a number counts as a number.

use std::cmp::Ordering;

use crate::texts::Language;

/// One part of a word. The variants are in their order.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Mark(char),
    /// The digits without zeros at the start. More digits are a larger number.
    Number(usize, String),
    /// A letter without its accent. Spanish has one letter between "n" and "o".
    Letter(char, bool),
}

/// Compares two names.
pub(super) fn compare(language: Language, one: &str, other: &str) -> Ordering {
    parts(language, one)
        .cmp(&parts(language, other))
        .then_with(|| one.to_lowercase().cmp(&other.to_lowercase()))
        // A small letter comes first.
        .then_with(|| other.cmp(one))
}

fn parts(language: Language, text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut letters = text.chars().flat_map(char::to_lowercase).peekable();
    while let Some(letter) = letters.next() {
        if letter.is_ascii_digit() {
            let mut digits = String::from(letter);
            while let Some(digit) = letters.next_if(char::is_ascii_digit) {
                digits.push(digit);
            }
            let digits = digits.trim_start_matches('0');
            parts.push(Part::Number(digits.len(), digits.to_owned()));
        } else if letter == 'ñ' {
            parts.push(Part::Letter('n', language == Language::Es));
        } else if letter.is_alphabetic() {
            parts.extend(
                base(letter)
                    .chars()
                    .map(|letter| Part::Letter(letter, false)),
            );
        } else if !is_accent(letter) {
            parts.push(Part::Mark(letter));
        }
    }
    parts
}

/// The letters of a text without accents and capital letters, to look for it.
pub(super) fn fold(text: &str) -> String {
    let letters = text.chars().flat_map(char::to_lowercase);
    letters
        .filter(|letter| !is_accent(*letter))
        .map(|letter| {
            if letter == 'ñ' {
                "n".to_owned()
            } else {
                base(letter)
            }
        })
        .collect()
}

/// Accents that are their own characters.
fn is_accent(letter: char) -> bool {
    matches!(letter, '\u{300}'..='\u{36f}')
}

/// The letters below an accent.
fn base(letter: char) -> String {
    let base = match letter {
        'à'..='å' => "a",
        'æ' => "ae",
        'ç' => "c",
        'è'..='ë' => "e",
        'ì'..='ï' => "i",
        'ò'..='ö' | 'ø' => "o",
        'œ' => "oe",
        'ù'..='ü' => "u",
        'ý' | 'ÿ' => "y",
        'ß' => "ss",
        _ => return letter.to_string(),
    };
    base.to_owned()
}
