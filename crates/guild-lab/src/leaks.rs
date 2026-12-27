//! A search for private values in files that a member does not control.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use guild_protocol::hex;

/// A smaller number also appears by chance, for example as a number of bytes.
const SMALLEST: i128 = 100_000;
/// The width of a number in a binary message.
const WIDTH: usize = 8;
/// One binary number appears by chance in the page headers of a database. Two different ones this close do not.
const NEAR: usize = 64;

/// What nobody else should have.
#[derive(Debug, Default)]
pub struct Secrets {
    words: Vec<String>,
    texts: HashSet<Vec<u8>>,
    numbers: HashSet<[u8; WIDTH]>,
}

impl Secrets {
    /// Adds a text, for example the name of a file. The search ignores its position in a longer text.
    pub fn add_word(&mut self, word: &str) {
        self.words.push(word.to_owned());
    }

    /// Adds a number when it is large enough to be recognized.
    pub fn add_number(&mut self, number: i128) {
        if number.abs() < SMALLEST {
            return;
        }
        self.texts
            .insert(number.unsigned_abs().to_string().into_bytes());
        if let Ok(number) = i64::try_from(number) {
            self.numbers.insert(number.to_le_bytes());
            self.numbers.insert(number.to_be_bytes());
        }
    }

    /// How many numbers the search knows.
    pub fn numbers(&self) -> usize {
        self.texts.len()
    }

    /// Tells what part of a secret is in these bytes, also inside a part in hexadecimal digits.
    pub fn find(&self, bytes: &[u8]) -> Option<String> {
        for word in &self.words {
            if contains(bytes, word.as_bytes()) {
                return Some(format!("the text {word}"));
            }
        }
        if let Some(position) = self.find_numbers(bytes) {
            return Some(format!("private binary numbers at byte {position}"));
        }
        for text in bytes.split(|byte| !byte.is_ascii_alphanumeric()) {
            if self.texts.contains(text) {
                return Some(format!("the number {}", String::from_utf8_lossy(text)));
            }
            let inside = std::str::from_utf8(text).ok().and_then(hex::decode);
            if let Some(found) = inside
                .filter(|inside| inside.len() >= WIDTH)
                .and_then(|inside| self.find(&inside))
            {
                return Some(found);
            }
        }
        None
    }

    fn find_numbers(&self, bytes: &[u8]) -> Option<usize> {
        let mut last: Option<(usize, &[u8])> = None;
        for (position, window) in bytes.windows(WIDTH).enumerate() {
            if !self.is_number(window) {
                continue;
            }
            match last {
                // The same bytes one position later are not another number.
                Some((earlier, _)) if position < earlier + WIDTH => {}
                Some((earlier, other)) if position <= earlier + NEAR && other != window => {
                    return Some(earlier);
                }
                _ => last = Some((position, window)),
            }
        }
        None
    }

    fn is_number(&self, window: &[u8]) -> bool {
        // Half of a real number is zeros or ones, which skips almost every window of encrypted bytes.
        let is_edge = |byte: u8| byte == 0 || byte == 0xff;
        (is_edge(window[0]) || is_edge(window[WIDTH - 1]))
            && <[u8; WIDTH]>::try_from(window).is_ok_and(|window| self.numbers.contains(&window))
    }

    /// Searches every file of a folder. Returns what it finds, and how many bytes it read.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be read.
    pub fn search(&self, folder: &Path) -> std::io::Result<(Vec<(PathBuf, String)>, usize)> {
        let mut found = Vec::new();
        let mut size = 0;
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            let bytes = fs::read(&path)?;
            size += bytes.len();
            if let Some(secret) = self.find(&bytes) {
                found.push((path, secret));
            }
        }
        Ok((found, size))
    }
}

/// Whether a text is somewhere in these bytes.
pub fn contains(bytes: &[u8], part: &[u8]) -> bool {
    let Some(first) = part.first() else {
        return true;
    };
    bytes
        .iter()
        .enumerate()
        .filter(|(_, byte)| *byte == first)
        .any(|(position, _)| bytes[position..].starts_with(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_form_of_a_secret() {
        let mut secrets = Secrets::default();
        secrets.add_word("ventas.xlsx");
        secrets.add_number(-1_234_567);
        secrets.add_number(7_654_321);
        secrets.add_number(12);
        assert_eq!(secrets.numbers(), 2);

        let numbers = [-1_234_567_i64, 7_654_321];
        let little = numbers.map(i64::to_le_bytes).concat();
        let big = numbers.map(i64::to_be_bytes).concat();
        let fields = numbers.map(|number| {
            let sign = if number < 0 { 0xff } else { 0 };
            [&number.to_le_bytes()[..], &[sign; 24]].concat()
        });
        let field = [vec![7; 5], fields.concat()].concat();
        for bytes in [
            b"open C:\\data\\ventas.xlsx".to_vec(),
            b"{\"values\":[12,-1234567]}".to_vec(),
            field.clone(),
            little,
            big,
            format!("{{\"id\":\"{}\"}}", hex::encode(field)).into_bytes(),
        ] {
            assert!(secrets.find(&bytes).is_some(), "{bytes:?}");
        }
        for bytes in [
            &b"{\"values\":[12,91234567]}"[..],
            b"ventas",
            &7_654_321_i64.to_be_bytes(),
            b"",
        ] {
            assert_eq!(secrets.find(bytes), None);
        }
    }
}
