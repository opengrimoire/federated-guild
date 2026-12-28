//! The text of a field, its selection and its history. It knows nothing about the window.
//!
//! Positions are bytes, and always between two letters as a person sees them. The system counts in UTF-16.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;
use zeroize::Zeroizing;

/// How many changes a person can undo.
const STEPS: usize = 200;

/// Whether a text can have line breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    One,
    Several,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Typed,
    Removed,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Content {
    /// The memory is erased at the end, because it can be a secret.
    text: Zeroizing<String>,
    /// Where the selection started.
    anchor: usize,
    /// Where the cursor is.
    head: usize,
}

/// A text that a person changes. It has no `Debug`, so that nothing prints it.
pub struct Writing {
    lines: Lines,
    /// The largest number of characters.
    longest: Option<usize>,
    /// The text keeps no history.
    is_secret: bool,
    now: Content,
    /// The part that an input method can still change, for example an accent that waits for its letter.
    unfinished: Option<Range<usize>>,
    /// The text before the unfinished part came.
    before: Option<Zeroizing<String>>,
    past: Vec<Content>,
    future: Vec<Content>,
    /// The last change, when the next one can belong to the same step.
    last: Option<Kind>,
}

impl Writing {
    pub fn new(lines: Lines, longest: Option<usize>) -> Self {
        Self {
            lines,
            longest,
            is_secret: false,
            now: Content::default(),
            unfinished: None,
            before: None,
            past: Vec::new(),
            future: Vec::new(),
            last: None,
        }
    }

    /// A secret of at most `longest` characters. It keeps no history, and its memory never moves, so no old part of it stays behind.
    pub fn secret(lines: Lines, longest: usize) -> Self {
        let mut writing = Self::new(lines, Some(longest));
        writing.is_secret = true;
        let bytes = longest * char::MAX_LEN_UTF8;
        writing.now.text = Zeroizing::new(String::with_capacity(bytes));
        writing
    }

    pub fn is_secret(&self) -> bool {
        self.is_secret
    }

    pub fn lines(&self) -> Lines {
        self.lines
    }

    pub fn text(&self) -> &str {
        &self.now.text
    }

    /// The cursor.
    pub fn head(&self) -> usize {
        self.now.head
    }

    pub fn selection(&self) -> Range<usize> {
        let Content { anchor, head, .. } = self.now;
        anchor.min(head)..anchor.max(head)
    }

    /// Whether the cursor is at the start of the selection.
    pub fn is_reversed(&self) -> bool {
        self.now.head < self.now.anchor
    }

    pub fn selected(&self) -> &str {
        &self.now.text[self.selection()]
    }

    pub fn unfinished(&self) -> Option<Range<usize>> {
        self.unfinished.clone()
    }

    /// Takes another text from outside and forgets the history.
    pub fn replace_all(&mut self, text: &str) {
        let mut new = if self.is_secret {
            Self::secret(self.lines, self.longest.unwrap_or_default())
        } else {
            Self::new(self.lines, self.longest)
        };
        new.write(None, text);
        new.past.clear();
        new.last = None;
        *self = new;
    }

    /// Selects from one position to the other. The cursor goes to the second one.
    pub fn select(&mut self, anchor: usize, head: usize) {
        self.now.anchor = self.letter_at(anchor);
        self.now.head = self.letter_at(head);
        self.last = None;
    }

    /// Moves the cursor, and keeps the other end of the selection when `extend` is true.
    pub fn move_to(&mut self, head: usize, extend: bool) {
        let anchor = if extend { self.now.anchor } else { head };
        self.select(anchor, head);
    }

    pub fn select_all(&mut self) {
        self.select(0, self.now.text.len());
    }

    /// Puts a text in the place of a part, of the unfinished text or of the selection. Tells whether something changed.
    pub fn write(&mut self, range: Option<Range<usize>>, text: &str) -> bool {
        let was_unfinished = self.unfinished.take();
        let range = self.part(range.or_else(|| was_unfinished.clone()));
        let clean = self.clean(text);
        let new = self.shortened(&clean, &range);
        if was_unfinished.is_none() {
            // A text that has nothing to write does not remove the selection.
            if new.is_empty() && (range.is_empty() || !text.is_empty()) {
                return false;
            }
            self.future.clear();
            if new.is_empty() {
                self.step(Kind::Removed, true);
            } else {
                let joins = range.is_empty() && self.continues_word(range.start, new);
                self.step(Kind::Typed, joins);
            }
        }
        self.put(&range, new);
        self.end_unfinished();
        true
    }

    /// Shows a text that an input method did not finish. `selected` counts from its start. Tells whether something changed.
    pub fn write_unfinished(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) -> bool {
        let clean = self.clean(text);
        let text = clean.as_str();
        // Some systems also say that nothing is unfinished when nothing was.
        if text.is_empty() && self.unfinished.is_none() {
            return false;
        }
        let was_unfinished = self.unfinished.take();
        let range = self.part(range.or_else(|| was_unfinished.clone()));
        // Another text can be too long until it is finished. The memory of a secret has no room for that.
        let text = if self.is_secret {
            self.shortened(text, &range)
        } else {
            text
        };
        if was_unfinished.is_none() {
            self.before = (!self.is_secret).then(|| self.now.text.clone());
            let joins = range.is_empty() && self.continues_word(range.start, text);
            self.step(Kind::Typed, joins);
        }
        self.put(&range, text);
        if text.is_empty() {
            self.end_unfinished();
        } else {
            self.unfinished = Some(range.start..range.start + text.len());
        }
        if let Some(selected) = selected {
            self.now.anchor = self.letter_at(range.start + selected.start);
            self.now.head = self.letter_at(range.start + selected.end);
        }
        true
    }

    /// Keeps the unfinished text, as much as fits. Tells whether a part did not fit.
    pub fn finish(&mut self) -> bool {
        let Some(range) = self.unfinished.take() else {
            return false;
        };
        let text = &self.now.text[range.clone()];
        let end = range.start + self.shortened(text, &range).len();
        let is_shorter = end < range.end;
        if is_shorter {
            self.put(&(end..range.end), "");
        }
        self.end_unfinished();
        is_shorter
    }

    /// A cancelled accent leaves the text as it was, so the steps that a person took back can still come again.
    fn end_unfinished(&mut self) {
        if self.before.take().is_some_and(|text| text != self.now.text) {
            self.future.clear();
        }
    }

    /// Removes the selection. Without one, it removes from the cursor to this position.
    pub fn remove_to(&mut self, position: usize) -> bool {
        let selection = self.selection();
        let range = if selection.is_empty() {
            let head = self.now.head;
            position.min(head)..position.max(head)
        } else {
            selection
        };
        self.write(Some(range), "")
    }

    /// Goes one step back. Tells whether the text changed.
    pub fn undo(&mut self) -> bool {
        self.travel(|writing| (&mut writing.past, &mut writing.future))
    }

    /// Goes one step forward again.
    pub fn redo(&mut self) -> bool {
        self.travel(|writing| (&mut writing.future, &mut writing.past))
    }

    pub fn previous_letter(&self, position: usize) -> usize {
        let before = self.now.text[..position].grapheme_indices(true).next_back();
        before.map_or(0, |(start, _)| start)
    }

    pub fn next_letter(&self, position: usize) -> usize {
        let after = self.now.text[position..].graphemes(true).next();
        position + after.map_or(0, str::len)
    }

    /// The start of the word before a position.
    pub fn previous_word(&self, position: usize) -> usize {
        let words = self.now.text.unicode_word_indices();
        let starts = words.map(|(start, _)| start);
        starts
            .take_while(|&start| start < position)
            .last()
            .unwrap_or(0)
    }

    /// The end of the word after a position.
    pub fn next_word(&self, position: usize) -> usize {
        let words = self.now.text.unicode_word_indices();
        let mut ends = words.map(|(start, word)| start + word.len());
        ends.find(|&end| end > position)
            .unwrap_or(self.now.text.len())
    }

    /// The word, the sign or the space at a position.
    pub fn word_around(&self, position: usize) -> Range<usize> {
        let parts = self.now.text.split_word_bound_indices();
        parts
            .map(|(start, part)| start..start + part.len())
            .take_while(|part| part.start <= position)
            .last()
            .unwrap_or(0..0)
    }

    /// The text between two line breaks at a position.
    pub fn line_around(&self, position: usize) -> Range<usize> {
        let (before, after) = self.now.text.split_at(position);
        let start = before.rfind('\n').map_or(0, |place| place + 1);
        let end = after
            .find('\n')
            .map_or(self.now.text.len(), |place| position + place);
        start..end
    }

    /// The start of the letter that contains a position.
    pub fn letter_at(&self, position: usize) -> usize {
        let text = &self.now.text;
        if position >= text.len() {
            return text.len();
        }
        let starts = text.grapheme_indices(true).map(|(start, _)| start);
        starts
            .take_while(|&start| start <= position)
            .last()
            .unwrap_or(0)
    }

    /// The part to replace. The system can ask for one that does not exist.
    fn part(&self, range: Option<Range<usize>>) -> Range<usize> {
        let Some(range) = range else {
            return self.selection();
        };
        let start = self.now.text.floor_char_boundary(range.start);
        let end = self.now.text.floor_char_boundary(range.end);
        start..end.max(start)
    }

    fn put(&mut self, range: &Range<usize>, text: &str) {
        self.now.text.replace_range(range.clone(), text);
        let end = range.start + text.len();
        self.now.anchor = end;
        self.now.head = end;
    }

    /// Keeps the text before a change, except when the change belongs to the last step.
    fn step(&mut self, kind: Kind, joins: bool) {
        if self.is_secret {
            return;
        }
        if !(joins && self.last == Some(kind)) {
            if self.past.len() == STEPS {
                self.past.remove(0);
            }
            self.past.push(self.now.clone());
        }
        self.last = Some(kind);
    }

    /// One step has one word, with the space after it.
    fn continues_word(&self, position: usize, text: &str) -> bool {
        let before = self.now.text[..position].chars().next_back();
        let is_after_space = before.is_some_and(char::is_whitespace);
        let is_one = text.graphemes(true).nth(1).is_none();
        is_one && (!is_after_space || text.starts_with(char::is_whitespace))
    }

    fn travel(
        &mut self,
        ways: impl Fn(&mut Self) -> (&mut Vec<Content>, &mut Vec<Content>),
    ) -> bool {
        self.unfinished = None;
        self.end_unfinished();
        self.last = None;
        // A cancelled input method leaves a step without a difference.
        while let Some(next) = ways(self).0.pop() {
            if next.text != self.now.text {
                let now = std::mem::replace(&mut self.now, next);
                ways(self).1.push(now);
                return true;
            }
        }
        false
    }

    /// A pasted text can have signs that nobody sees. A field with one line has no line breaks, and the one at the end of a copied cell is not a space.
    fn clean(&self, text: &str) -> Zeroizing<String> {
        let is_break =
            |letter: char| matches!(letter, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
        let (text, line_break) = match self.lines {
            Lines::One => (text.trim_matches(is_break), ' '),
            Lines::Several => (text, '\n'),
        };
        // No sign becomes longer, so the memory never moves.
        let mut clean = Zeroizing::new(String::with_capacity(text.len()));
        let mut letters = text.chars().peekable();
        while let Some(letter) = letters.next() {
            if is_break(letter) {
                if letter == '\r' {
                    letters.next_if_eq(&'\n');
                }
                clean.push(line_break);
            } else if letter == '\t' {
                clean.push(' ');
            } else if !letter.is_control() {
                clean.push(letter);
            }
        }
        clean
    }

    /// The part of a new text that fits.
    fn shortened<'a>(&self, text: &'a str, range: &Range<usize>) -> &'a str {
        let Some(longest) = self.longest else {
            return text;
        };
        let count = |text: &str| text.chars().count();
        let kept = count(&self.now.text[..range.start]) + count(&self.now.text[range.end..]);
        let mut room = longest.saturating_sub(kept);
        let mut end = 0;
        for letter in text.graphemes(true) {
            let Some(left) = room.checked_sub(count(letter)) else {
                break;
            };
            room = left;
            end += letter.len();
        }
        &text[..end]
    }
}

/// The position in a text of a count of the system.
pub fn from_utf16(text: &str, count: usize) -> usize {
    let mut seen = 0;
    let mut letters = text.char_indices();
    let place = letters.find(|(_, letter)| {
        let is_here = seen >= count;
        seen += letter.len_utf16();
        is_here
    });
    place.map_or(text.len(), |(place, _)| place)
}

/// The length of a text, as the system counts.
pub fn to_utf16(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUESTION: &str = "¿Cuántos niños vinieron el último año?";

    fn one(text: &str) -> Writing {
        let mut writing = Writing::new(Lines::One, None);
        writing.replace_all(text);
        writing
    }

    fn type_letters(writing: &mut Writing, text: &str) {
        for letter in text.graphemes(true) {
            writing.write(None, letter);
        }
    }

    #[test]
    fn a_letter_with_an_accent_is_one_letter() {
        // The second `é` has its accent apart, as some systems write it.
        let writing = one("né e\u{301} 👩‍🌾");
        let mut places = vec![0];
        while places.last() != Some(&writing.text().len()) {
            places.push(writing.next_letter(places[places.len() - 1]));
        }
        assert_eq!(places.len(), 7);
        let mut back = vec![writing.text().len()];
        while back.last() != Some(&0) {
            back.push(writing.previous_letter(back[back.len() - 1]));
        }
        back.reverse();
        assert_eq!(places, back);
    }

    #[test]
    fn the_memory_of_a_secret_never_moves() {
        const LONGEST: usize = 8;
        let mut writing = Writing::secret(Lines::One, LONGEST);
        let place = writing.text().as_ptr();
        writing.write(None, "clave\u{1F511}\u{1F511}\u{1F511}\u{1F511}");
        assert_eq!(writing.text().chars().count(), LONGEST);
        writing.select_all();
        writing.write_unfinished(None, &"\u{1F511}".repeat(LONGEST * 2), None);
        assert_eq!(writing.text().chars().count(), LONGEST);
        assert_eq!(writing.text().as_ptr(), place);
        assert!(writing.past.is_empty() && writing.before.is_none());
        writing.finish();
        assert!(!writing.undo());
    }

    #[test]
    fn a_position_inside_of_a_letter_goes_to_its_start() {
        let mut writing = one("añ e\u{301}");
        writing.select(2, 5);
        assert_eq!(writing.selection(), 1..4);
        writing.select(400, 900);
        assert_eq!(writing.selection(), 7..7);
    }

    #[test]
    fn words_of_a_question_in_spanish() {
        let writing = one(QUESTION);
        let words = |next: &dyn Fn(usize) -> usize, start: usize| {
            let places = std::iter::successors(Some(start), |&place| {
                Some(next(place)).filter(|&next| next != place)
            });
            places.collect::<Vec<_>>()
        };
        let ends = words(&|place| writing.next_word(place), 0);
        let pieces: Vec<_> = ends
            .windows(2)
            .map(|ends| &QUESTION[ends[0]..ends[1]])
            .collect();
        assert_eq!(
            pieces,
            [
                "¿Cuántos",
                " niños",
                " vinieron",
                " el",
                " último",
                " año",
                "?"
            ]
        );
        let starts = words(&|place| writing.previous_word(place), QUESTION.len());
        let first: Vec<_> = starts[1..]
            .iter()
            .map(|&start| {
                &QUESTION[start..start + 1 + usize::from(!QUESTION.is_char_boundary(start + 1))]
            })
            .collect();
        assert_eq!(first, ["a", "ú", "e", "v", "n", "C", "¿"]);
    }

    #[test]
    fn a_double_click_takes_one_word_without_its_signs() {
        let writing = one(QUESTION);
        let word = |part: &str| &QUESTION[writing.word_around(QUESTION.find(part).unwrap())];
        assert_eq!(word("tos"), "Cuántos");
        assert_eq!(word("ños"), "niños");
        assert_eq!(word("¿"), "¿");
        assert_eq!(&QUESTION[writing.word_around(QUESTION.len())], "?");
        assert_eq!(one("").word_around(0), 0..0);
    }

    #[test]
    fn a_line_ends_at_its_break() {
        let mut writing = Writing::new(Lines::Several, None);
        writing.replace_all("uno\n\ndos tres");
        assert_eq!(writing.line_around(2), 0..3);
        assert_eq!(writing.line_around(4), 4..4);
        assert_eq!(writing.line_around(7), 5..13);
    }

    #[test]
    fn a_new_text_takes_the_place_of_the_selection() {
        let mut writing = one("el mes pasado");
        writing.select(6, 3);
        assert!(writing.is_reversed());
        assert_eq!(writing.selected(), "mes");
        assert!(writing.write(None, "año"));
        assert_eq!(writing.text(), "el año pasado");
        assert_eq!(writing.selection(), 7..7);
    }

    #[test]
    fn undo_goes_back_by_word_and_redo_comes_again() {
        let mut writing = one("");
        type_letters(&mut writing, "Año nuevo aquí");
        for text in ["Año nuevo ", "Año ", ""] {
            assert!(writing.undo());
            assert_eq!(writing.text(), text);
        }
        assert!(!writing.undo());
        assert!(writing.redo() && writing.redo());
        assert_eq!(writing.text(), "Año nuevo ");
        type_letters(&mut writing, "x");
        assert!(!writing.redo(), "a new change ends the other way");
        assert_eq!(writing.text(), "Año nuevo x");
    }

    #[test]
    fn undo_separates_what_was_removed_and_what_was_pasted() {
        let mut writing = one("");
        type_letters(&mut writing, "precio");
        for _ in 0..3 {
            writing.remove_to(writing.previous_letter(writing.head()));
        }
        writing.write(None, "sente y futuro");
        assert_eq!(writing.text(), "presente y futuro");
        for text in ["pre", "precio", ""] {
            assert!(writing.undo());
            assert_eq!(writing.text(), text);
        }
    }

    #[test]
    fn undo_brings_the_selection_back() {
        let mut writing = one("ventas del día");
        writing.select_all();
        writing.remove_to(0);
        assert_eq!(writing.text(), "");
        writing.undo();
        assert_eq!(writing.selected(), "ventas del día");
    }

    #[test]
    fn a_text_from_outside_has_no_history() {
        let mut writing = one("");
        type_letters(&mut writing, "secreto");
        writing.replace_all("");
        assert!(!writing.undo());
    }

    #[test]
    fn the_history_has_a_limit() {
        let mut writing = one("");
        for _ in 0..STEPS * 2 {
            type_letters(&mut writing, "a ");
        }
        let mut steps = 0;
        while writing.undo() {
            steps += 1;
        }
        assert_eq!(steps, STEPS);
    }

    #[test]
    fn an_accent_waits_for_its_letter() {
        let mut writing = one("");
        type_letters(&mut writing, "caf");
        writing.write_unfinished(None, "´", None);
        assert_eq!(writing.text(), "caf´");
        assert_eq!(writing.unfinished(), Some(3..5));
        writing.write(None, "é");
        assert_eq!(writing.text(), "café");
        assert_eq!(writing.unfinished(), None);
        assert_eq!(writing.head(), 5);
        writing.undo();
        assert_eq!(writing.text(), "", "the word is one step");
    }

    #[test]
    fn an_input_method_can_change_its_text_and_stop() {
        let mut writing = one("ab");
        writing.select(1, 1);
        writing.write_unfinished(None, "に", None);
        writing.write_unfinished(None, "にほん", Some(3..6));
        assert_eq!(writing.text(), "aにほんb");
        assert_eq!(writing.selection(), 4..7);
        writing.write_unfinished(None, "", None);
        assert_eq!((writing.text(), writing.unfinished()), ("ab", None));
        assert!(!writing.undo(), "nothing changed");
        writing.write_unfinished(None, "日本", None);
        writing.finish();
        writing.write(None, "!");
        assert_eq!(writing.text(), "a日本!b");
    }

    #[test]
    fn a_cancelled_accent_changes_nothing() {
        let mut writing = one("");
        type_letters(&mut writing, "uno dos");
        writing.undo();
        assert_eq!(writing.text(), "uno ");
        writing.select_all();
        assert!(!writing.write_unfinished(None, "", None));
        assert_eq!(writing.selected(), "uno ");
        writing.select(4, 4);
        assert!(writing.write_unfinished(None, "´", None));
        assert!(writing.write_unfinished(None, "", None));
        assert!(writing.redo(), "the step that was taken back still comes");
        assert_eq!(writing.text(), "uno dos");
    }

    #[test]
    fn a_finished_accent_ends_the_steps_that_were_taken_back() {
        for ends_with_write in [true, false] {
            let mut writing = one("");
            type_letters(&mut writing, "uno dos");
            writing.undo();
            writing.write_unfinished(None, "é", None);
            if ends_with_write {
                writing.write(None, "é");
            } else {
                writing.finish();
            }
            assert!(!writing.redo());
            assert_eq!(writing.text(), "uno é");
        }
        let mut writing = one("");
        type_letters(&mut writing, "uno dos");
        writing.undo();
        writing.write_unfinished(None, "´", None);
        writing.undo();
        assert!(!writing.text().contains("dos"));
        assert!(writing.redo());
        assert_eq!(writing.text(), "uno ´");
    }

    #[test]
    fn a_pasted_text_loses_what_nobody_sees() {
        let mut writing = one("");
        writing.write(None, "\u{0}uno\r\ndos\ttres\u{1b}[31m\u{2028}cuatro\r\n");
        assert_eq!(writing.text(), "uno dos tres[31m cuatro");
        let mut writing = Writing::new(Lines::Several, None);
        writing.write(None, "uno\r\ndos\rtres\u{7}\n");
        assert_eq!(writing.text(), "uno\ndos\ntres\n");
    }

    #[test]
    fn a_text_has_no_more_characters_than_its_limit() {
        let mut writing = Writing::new(Lines::One, Some(5));
        writing.write(None, "año 2026");
        assert_eq!(writing.text(), "año 2");
        assert!(!writing.write(None, "0"));
        writing.select(0, 4);
        writing.write(None, "mañana");
        assert_eq!(writing.text(), "mañ 2");
        // A letter with its accent apart has two characters and does not fit.
        writing.select(5, 6);
        assert!(!writing.write(None, "e\u{301}"));
        assert_eq!(writing.selected(), "2");
    }

    #[test]
    fn an_input_method_cannot_go_over_the_limit() {
        let mut writing = Writing::new(Lines::One, Some(3));
        writing.replace_all("ab");
        writing.write_unfinished(None, "にほん", None);
        assert!(writing.finish());
        assert!(!writing.finish());
        assert_eq!(writing.text(), "abに");
    }

    #[test]
    fn a_text_without_visible_signs_changes_nothing() {
        let mut writing = one("uno");
        writing.select_all();
        assert!(!writing.write(None, "\n"));
        assert_eq!(writing.selected(), "uno");
    }

    #[test]
    fn the_system_counts_in_utf_16() {
        let text = "aé👩b";
        let places = [(0, 0), (1, 1), (3, 2), (7, 4), (8, 5)];
        for (position, count) in places {
            assert_eq!(to_utf16(&text[..position]), count);
            assert_eq!(from_utf16(text, count), position);
        }
        assert_eq!(from_utf16(text, 99), 8);
    }

    #[test]
    fn a_part_that_does_not_exist_is_the_end() {
        let mut writing = one("abc");
        let reversed = Range { start: 90, end: 3 };
        writing.write(Some(reversed), "d");
        assert_eq!(writing.text(), "abcd");
    }
}
