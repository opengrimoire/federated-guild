//! What a person can choose, and how the keyboard finds it. The select, the menu and the segmented choice use it.

use std::time::{Duration, Instant};

use gpui::SharedString;

use crate::app::keys::Step;
use crate::format::fold;

/// Pause after which the next letter starts another word.
const PAUSE: Duration = Duration::from_millis(600);

/// Something that a person can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice<T> {
    /// What it is for the app.
    pub value: T,
    /// Its name.
    pub label: SharedString,
    /// A short text that helps to know it, such as an example.
    pub note: Option<SharedString>,
    /// Why nobody can choose it now. It stays visible.
    pub unavailable: Option<SharedString>,
}

impl<T> Choice<T> {
    /// Something with only a name.
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            note: None,
            unavailable: None,
        }
    }

    /// Adds a short text that helps to know it.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Says why nobody can choose it now, if there is a reason.
    pub fn unavailable(mut self, reason: Option<SharedString>) -> Self {
        self.unavailable = reason;
        self
    }
}

/// The position after a key, in a list that starts again after its end. Without a position, the first key goes to an end.
pub fn after(step: Step, from: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (step, from) {
        (Step::Top | Step::PageUp, _) | (Step::Down | Step::Right, None) => 0,
        (Step::Bottom | Step::PageDown, _) | (Step::Up | Step::Left, None) => last,
        (Step::Down | Step::Right, Some(from)) => {
            if from >= last {
                0
            } else {
                from + 1
            }
        }
        (Step::Up | Step::Left, Some(from)) => from.checked_sub(1).unwrap_or(last).min(last),
    })
}

/// Whether a name contains what the person wrote. Accents and capital letters do not matter.
pub fn contains(label: &str, written: &str) -> bool {
    fold(label).contains(fold(written.trim()).as_str())
}

/// Finds a name by its first letters, as the person writes them.
#[derive(Default)]
pub struct FirstLetters {
    written: String,
    last: Option<Instant>,
}

impl FirstLetters {
    /// Whether a letter belongs to a name. A space does only inside of one, because alone it chooses.
    pub fn accepts(&self, letter: &str, now: Instant) -> bool {
        let is_inside = !self.written.is_empty() && self.is_recent(now);
        !letter.is_empty()
            && !letter.chars().any(char::is_control)
            && (is_inside || !letter.trim().is_empty())
    }

    /// The name that starts with the letters until now. The same letter again goes to the next one.
    pub fn find<'a>(
        &mut self,
        letter: &str,
        labels: impl Iterator<Item = &'a str>,
        from: Option<usize>,
        now: Instant,
    ) -> Option<usize> {
        if !self.is_recent(now) {
            self.written.clear();
        }
        self.last = Some(now);
        self.written.push_str(&fold(letter));
        let labels: Vec<String> = labels.map(fold).collect();
        let first = self.written.chars().next()?;
        let is_same_again =
            self.written.chars().count() > 1 && self.written.chars().all(|other| other == first);
        let count = labels.len();
        let search = |start: usize, written: &str| {
            (0..count)
                .map(|step| (start + step) % count)
                .find(|&at| labels[at].starts_with(written))
        };
        // The first letter leaves the name where the person is. More letters can stay on it.
        let next = from.map_or(0, |from| from + 1);
        let start = match from {
            Some(from) if self.written.chars().count() > 1 => from,
            _ => next,
        };
        search(start, &self.written).or_else(|| {
            is_same_again
                .then(|| search(next, &first.to_string()))
                .flatten()
        })
    }

    fn is_recent(&self, now: Instant) -> bool {
        self.last
            .is_some_and(|last| now.saturating_duration_since(last) < PAUSE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONTHS: [&str; 5] = ["Enero", "Marzo", "Mayo", "Ébano", "Abril de 2025"];

    #[test]
    fn a_list_starts_again_after_its_end() {
        assert_eq!(after(Step::Down, Some(2), 3), Some(0));
        assert_eq!(after(Step::Up, Some(0), 3), Some(2));
        assert_eq!(after(Step::Right, Some(0), 3), Some(1));
        assert_eq!(after(Step::Left, None, 3), Some(2));
        assert_eq!(after(Step::Bottom, Some(0), 3), Some(2));
        assert_eq!(after(Step::Top, Some(2), 3), Some(0));
        assert_eq!(after(Step::Down, None, 3), Some(0));
        assert_eq!(after(Step::Up, Some(9), 3), Some(2));
        assert_eq!(after(Step::Down, None, 0), None);
    }

    #[test]
    fn a_search_ignores_accents_and_capital_letters() {
        assert!(contains("Año de la visita", "ano"));
        assert!(contains("Habitación", " HABITACIÓN "));
        assert!(contains("Todo", ""));
        assert!(!contains("Mes", "año"));
    }

    #[test]
    fn letters_find_a_name() {
        let start = Instant::now();
        let mut letters = FirstLetters::default();
        let mut write = |letter: &str, from, later| {
            letters.find(
                letter,
                MONTHS.into_iter(),
                Some(from),
                start + Duration::from_millis(later),
            )
        };
        assert_eq!(write("m", 0, 0), Some(1));
        assert_eq!(write("a", 1, 100), Some(1));
        assert_eq!(write("y", 1, 200), Some(2));
        // After a pause it is another word.
        assert_eq!(write("m", 2, 2000), Some(1));
        assert_eq!(write("m", 1, 2100), Some(2));
        assert_eq!(write("m", 2, 2200), Some(1));
        assert_eq!(write("E", 0, 9000), Some(3), "the accent does not matter");
        assert_eq!(write("x", 0, 12_000), None);
    }

    #[test]
    fn a_space_belongs_only_to_a_name_that_started() {
        let start = Instant::now();
        let mut letters = FirstLetters::default();
        assert!(!letters.accepts(" ", start));
        assert!(letters.accepts("a", start));
        assert!(!letters.accepts("\t", start));
        for letter in ["a", "b", "r", "i", "l"] {
            letters.find(letter, MONTHS.into_iter(), None, start);
        }
        assert!(letters.accepts(" ", start));
        assert_eq!(
            letters.find(" ", MONTHS.into_iter(), Some(4), start),
            Some(4)
        );
        assert!(!letters.accepts(" ", start + PAUSE));
    }
}
