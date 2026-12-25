//! Text files with columns: their encoding, their delimiter and their rows.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::error::{OtherFormat, ReadError, limits};
use crate::grid::{Builder, Cell, Grid};

/// Rows that the search for the delimiter looks at.
const SAMPLE_ROWS: usize = 200;
/// Bytes that the search for a binary file looks at.
const SAMPLE_BYTES: usize = 4096;

/// How a text file writes its letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Encoding {
    /// The usual one of new programs.
    Utf8,
    /// "Unicode text" of Excel.
    Utf16Le,
    /// The same with the other order of bytes.
    Utf16Be,
    /// The usual one of Excel in Windows, in Spanish and English.
    Windows1252,
    /// The one of old programs for MS-DOS in Latin America.
    Cp850,
}

/// What separates the columns of a text file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delimiter {
    /// A tab.
    Tab,
    /// `;`, usual where the comma separates decimals.
    Semicolon,
    /// `|`
    Pipe,
    /// `,`
    Comma,
}

impl Delimiter {
    /// In the order of preference when two fit equally well. A comma is also part of numbers and texts.
    const ALL: [Self; 4] = [Self::Tab, Self::Semicolon, Self::Pipe, Self::Comma];

    fn byte(self) -> u8 {
        match self {
            Self::Tab => b'\t',
            Self::Semicolon => b';',
            Self::Pipe => b'|',
            Self::Comma => b',',
        }
    }
}

/// Windows-1252 from 0x80 to 0x9F. The other bytes are equal to Unicode.
const WINDOWS_1252: &str = "€\u{fffd}‚ƒ„…†‡ˆ‰Š‹Œ\u{fffd}Ž\u{fffd}\u{fffd}‘’“”•–—˜™š›œ\u{fffd}žŸ";

/// CP850 from 0x80 to 0xFF.
const CP850: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}";

/// A text file as a table.
pub(crate) struct Text {
    pub(crate) grid: Grid,
    pub(crate) encoding: Encoding,
    pub(crate) delimiter: Delimiter,
}

/// Reads a text file. What the person did not choose is a guess.
pub(crate) fn read(
    file: &[u8],
    encoding: Option<Encoding>,
    delimiter: Option<Delimiter>,
) -> Result<Text, ReadError> {
    let encoding = match encoding {
        Some(encoding) => encoding,
        None => guess_encoding(file)?,
    };
    let text = decode(file, encoding).ok_or(ReadError::WrongEncoding)?;
    reject_other_formats(&text)?;
    let (declared, start) = declared_delimiter(&text);
    let delimiter = delimiter
        .or(declared)
        .unwrap_or_else(|| guess_delimiter(&text));
    let (width, _) = usual_width(&text[start..], delimiter);
    let mut parser = Parser::new(&text, start, delimiter);
    let mut builder = Builder::new();
    let mut cells = Vec::new();
    while let Some(line) = parser.row(&mut cells, width)? {
        for cell in &cells {
            builder.push(Cell::Text(cell))?;
        }
        builder.end_row_at(line)?;
    }
    Ok(Text {
        grid: builder.finish(),
        encoding,
        delimiter,
    })
}

fn guess_encoding(file: &[u8]) -> Result<Encoding, ReadError> {
    if file.starts_with(b"\xef\xbb\xbf") {
        return Ok(Encoding::Utf8);
    }
    if file.starts_with(b"\xff\xfe") {
        return Ok(Encoding::Utf16Le);
    }
    if file.starts_with(b"\xfe\xff") {
        return Ok(Encoding::Utf16Be);
    }
    let sample = &file[..file.len().min(SAMPLE_BYTES)];
    if sample.contains(&0) {
        let zeros = |odd: usize| {
            let bytes = sample.iter().skip(odd).step_by(2);
            bytes.filter(|&&byte| byte == 0).count()
        };
        let (even, odd) = (zeros(0), zeros(1));
        let most = sample.len() * 2 / 5;
        return match (even, odd) {
            (0, odd) if odd >= most => Ok(Encoding::Utf16Le),
            (even, 0) if even >= most => Ok(Encoding::Utf16Be),
            _ => Err(ReadError::NotATable),
        };
    }
    if str::from_utf8(file).is_ok() {
        return Ok(Encoding::Utf8);
    }
    let windows = spanish_letters(file, Encoding::Windows1252);
    let dos = spanish_letters(file, Encoding::Cp850);
    Ok(if dos > windows {
        Encoding::Cp850
    } else {
        Encoding::Windows1252
    })
}

/// How much the special characters look like Spanish. Small letters are the most frequent ones.
fn spanish_letters(file: &[u8], encoding: Encoding) -> usize {
    let special = file.iter().filter(|byte| !byte.is_ascii());
    special
        .map(|&byte| match one_byte(byte, encoding) {
            'á' | 'é' | 'í' | 'ó' | 'ú' | 'ñ' => 3,
            'Á' | 'É' | 'Í' | 'Ó' | 'Ú' | 'Ñ' | 'ü' | '¿' | '¡' | 'º' | 'ª' | '°' | '€' => {
                1
            }
            _ => 0,
        })
        .sum()
}

/// One character of an encoding that uses one byte for each.
fn one_byte(byte: u8, encoding: Encoding) -> char {
    let special = |table: &str, first: u8| table.chars().nth(usize::from(byte - first));
    let letter = match encoding {
        Encoding::Cp850 if byte >= 0x80 => special(CP850, 0x80),
        Encoding::Windows1252 if (0x80..0xa0).contains(&byte) => special(WINDOWS_1252, 0x80),
        _ => Some(char::from(byte)),
    };
    letter.unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// The text without its byte order mark. `None` means that the bytes do not follow the encoding.
fn decode(file: &[u8], encoding: Encoding) -> Option<Cow<'_, str>> {
    let text = match encoding {
        Encoding::Utf8 => Cow::Borrowed(str::from_utf8(file).ok()?),
        Encoding::Utf16Le | Encoding::Utf16Be => {
            let (pairs, rest) = file.as_chunks::<2>();
            if !rest.is_empty() {
                return None;
            }
            let units = pairs.iter().map(|&pair| match encoding {
                Encoding::Utf16Le => u16::from_le_bytes(pair),
                _ => u16::from_be_bytes(pair),
            });
            let text: Result<String, _> = char::decode_utf16(units).collect();
            Cow::Owned(text.ok()?)
        }
        Encoding::Windows1252 | Encoding::Cp850 => {
            let table: Vec<char> = (0..=u8::MAX).map(|byte| one_byte(byte, encoding)).collect();
            Cow::Owned(file.iter().map(|&byte| table[usize::from(byte)]).collect())
        }
    };
    let text = match text {
        Cow::Borrowed(text) => Cow::Borrowed(text.strip_prefix('\u{feff}').unwrap_or(text)),
        Cow::Owned(mut text) => {
            if text.starts_with('\u{feff}') {
                text.remove(0);
            }
            Cow::Owned(text)
        }
    };
    (!text.contains('\0')).then_some(text)
}

fn reject_other_formats(text: &str) -> Result<(), ReadError> {
    let sample = text.trim_start();
    let begins = |start: &str| {
        let begin = sample.get(..start.len());
        begin.is_some_and(|begin| begin.eq_ignore_ascii_case(start))
    };
    let format = if begins("%pdf-") {
        OtherFormat::Pdf
    } else if ["<!doctype", "<html", "<table", "<?xml", "mime-version"]
        .into_iter()
        .any(begins)
    {
        OtherFormat::WebPage
    } else {
        let control = |letter: &char| letter.is_control() && !matches!(letter, '\t' | '\r' | '\n');
        let sample = || sample.chars().take(SAMPLE_BYTES);
        // An old program can write a few of them, for example at the end of a page.
        return match sample().filter(control).count() * 100 > sample().count() {
            true => Err(ReadError::NotATable),
            false => Ok(()),
        };
    };
    Err(ReadError::Unsupported { format })
}

/// The line `sep=;` that Excel understands, and where the table starts.
fn declared_delimiter(text: &str) -> (Option<Delimiter>, usize) {
    let line = text.lines().next().unwrap_or_default();
    let declared = Delimiter::ALL.into_iter().find(|delimiter| {
        let start = line.get(..4).unwrap_or_default();
        start.eq_ignore_ascii_case("sep=") && line.as_bytes()[4..] == [delimiter.byte()]
    });
    // The end of the line stays, so the next rows keep their numbers.
    (declared, declared.map_or(0, |_| line.len()))
}

/// The delimiter that divides most rows into the same number of columns.
fn guess_delimiter(text: &str) -> Delimiter {
    let mut best = (Delimiter::Comma, 0);
    for delimiter in Delimiter::ALL {
        let (width, share) = usual_width(text, delimiter);
        if width >= 2 && share > best.1 {
            best = (delimiter, share);
        }
    }
    best.0
}

/// The most frequent number of columns of the first rows, and the part of the rows that has it, in thousandths.
fn usual_width(text: &str, delimiter: Delimiter) -> (usize, usize) {
    let mut parser = Parser::new(text, 0, delimiter);
    let mut cells = Vec::new();
    let mut widths = vec![0_usize; limits::COLUMNS + 1];
    let mut rows = 0;
    while rows < SAMPLE_ROWS
        && let Ok(Some(_)) = parser.row(&mut cells, usize::MAX)
    {
        if cells.iter().any(|cell| !cell.trim().is_empty()) {
            widths[cells.len().min(limits::COLUMNS)] += 1;
            rows += 1;
        }
    }
    let usual = (1..widths.len()).max_by_key(|&width| (widths[width], width));
    let width = usual.unwrap_or(1);
    (width, widths[width] * 1000 / rows.max(1))
}

/// Reads rows with the rules of RFC 4180. It also accepts the three kinds of line ends.
struct Parser<'a> {
    text: &'a str,
    place: usize,
    line: u32,
    delimiter: u8,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str, place: usize, delimiter: Delimiter) -> Self {
        Self {
            text,
            place,
            line: 1,
            delimiter: delimiter.byte(),
        }
    }

    /// Reads the next row and gives its line. `width` is the usual number of columns.
    fn row(
        &mut self,
        cells: &mut Vec<Cow<'a, str>>,
        width: usize,
    ) -> Result<Option<u32>, ReadError> {
        cells.clear();
        if self.place >= self.text.len() {
            return Ok(None);
        }
        let line = self.line;
        loop {
            let cell = match self.byte() {
                Some(b'"') => self.quoted(width)?,
                _ => Cow::Borrowed(self.plain()),
            };
            if cells.len() >= limits::COLUMNS && !cell.trim().is_empty() {
                return Err(ReadError::TooLarge);
            }
            if cells.len() < limits::COLUMNS {
                cells.push(cell);
            }
            match self.byte() {
                Some(byte) if byte == self.delimiter => self.place += 1,
                Some(_) => {
                    self.line_end();
                    return Ok(Some(line));
                }
                None => return Ok(Some(line)),
            }
        }
    }

    fn byte(&self) -> Option<u8> {
        self.text.as_bytes().get(self.place).copied()
    }

    /// Passes `\r\n`, `\n` or `\r`.
    fn line_end(&mut self) {
        let rest = &self.text.as_bytes()[self.place..];
        self.place += if rest.starts_with(b"\r\n") { 2 } else { 1 };
        self.line += 1;
    }

    /// The text until the next delimiter or line end.
    fn plain(&mut self) -> &'a str {
        let rest = &self.text[self.place..];
        let ends = |byte: u8| byte == self.delimiter || byte == b'\n' || byte == b'\r';
        let length = rest.bytes().position(ends).unwrap_or(rest.len());
        self.place += length;
        &rest[..length]
    }

    /// A text in quotes. A quote inside is written twice.
    ///
    /// A quote that is not closed takes the next lines with it. That must never pass as one long text, because the rows would disappear.
    fn quoted(&mut self, width: usize) -> Result<Cow<'a, str>, ReadError> {
        let line = self.line;
        let open = ReadError::OpenQuote { line };
        self.place += 1;
        let mut text = String::new();
        let mut delimiters = 0;
        let mut most = 0;
        loop {
            let Some(byte) = self.byte() else {
                return Err(open);
            };
            match byte {
                b'"' => {
                    self.place += 1;
                    if self.byte() != Some(b'"') {
                        break;
                    }
                    self.place += 1;
                    text.push('"');
                }
                b'\n' | b'\r' => {
                    self.line_end();
                    text.push('\n');
                    most = most.max(delimiters);
                    delimiters = 0;
                }
                _ => {
                    let rest = &self.text[self.place..];
                    let ends = |byte: u8| matches!(byte, b'"' | b'\n' | b'\r');
                    let length = rest.bytes().position(ends).unwrap_or(rest.len());
                    let part = &rest[..length];
                    delimiters += part.bytes().filter(|&byte| byte == self.delimiter).count();
                    text.push_str(part);
                    self.place += length;
                }
            }
        }
        let after = self.plain();
        let several_lines = self.line > line;
        let complete_lines = most.max(delimiters) >= width.max(2) - 1;
        if several_lines && (complete_lines || !after.trim().is_empty()) {
            return Err(open);
        }
        text.push_str(after);
        Ok(Cow::Owned(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(file: &[u8]) -> Vec<Vec<String>> {
        let grid = read(file, None, None).unwrap().grid;
        let show = |cell: Cell<'_>| match cell {
            Cell::Text(text) => text.to_owned(),
            Cell::Empty => String::new(),
            other => format!("{other:?}"),
        };
        (0..grid.rows())
            .map(|row| grid.cells(row).map(show).collect())
            .collect()
    }

    fn guess(file: &[u8]) -> (Encoding, Delimiter) {
        let text = read(file, None, None).unwrap();
        (text.encoding, text.delimiter)
    }

    #[test]
    fn finds_the_delimiter() {
        let cases = [
            ("a,b\n1,2\n", Delimiter::Comma),
            ("fecha;ventas\n1;2,5\n2;3,5\n", Delimiter::Semicolon),
            ("a\tb\n1,5\t2,5\n", Delimiter::Tab),
            ("a|b|c\n1|2|3\n", Delimiter::Pipe),
            (
                "Report, 2024\n\na;b;c\n1;2;3\n1;2;3\n",
                Delimiter::Semicolon,
            ),
            ("sep=|\na;b|c\n1;2|3\n", Delimiter::Pipe),
            ("one column\n1\n", Delimiter::Comma),
        ];
        for (text, expected) in cases {
            assert_eq!(guess(text.as_bytes()).1, expected, "{text}");
        }
    }

    #[test]
    fn finds_the_encoding() {
        let text = "año;región\n2024;Bajío\n";
        let units: Vec<u16> = text.encode_utf16().collect();
        let little = units.iter().flat_map(|unit| unit.to_le_bytes());
        let big = units.iter().flat_map(|unit| unit.to_be_bytes());
        let cases = [
            (text.as_bytes().to_vec(), Encoding::Utf8),
            (["\u{feff}", text].concat().into_bytes(), Encoding::Utf8),
            (little.collect(), Encoding::Utf16Le),
            (big.collect(), Encoding::Utf16Be),
            (
                b"a\xf1o;regi\xf3n\n2024;Baj\xedo\n".to_vec(),
                Encoding::Windows1252,
            ),
            (
                b"a\xa4o;regi\xa2n\n2024;Baj\xa1o\n".to_vec(),
                Encoding::Cp850,
            ),
        ];
        for (file, expected) in cases {
            assert_eq!(guess(&file).0, expected);
            assert_eq!(cells(&file)[1][1], "Bajío", "{expected:?}");
            assert_eq!(cells(&file)[0][0], "año", "{expected:?}");
        }
        let wrong = read(b"a\xf1o;b\n", Some(Encoding::Utf8), None).err();
        assert_eq!(wrong, Some(ReadError::WrongEncoding));
    }

    #[test]
    fn reads_quotes_and_line_ends() {
        let text = b"a,b\r\n\"x, \"\"y\"\"\",2\r\r\n\"two\nlines\",3\n4";
        let grid = read(text, None, None).unwrap().grid;
        assert_eq!(grid.get(1, 0), Cell::Text("x, \"y\""));
        assert_eq!(grid.width(2), 1);
        assert_eq!(grid.get(3, 0), Cell::Text("two\nlines"));
        assert_eq!((grid.get(4, 0), grid.line(4)), (Cell::Text("4"), 6));
    }

    #[test]
    fn a_quote_that_does_not_close_never_hides_rows() {
        let files = [
            "name;sales\n\"Azul;5\nVerde;6\n",
            "name;sales\n\"Azul;5\n\"Verde;6\nRojo;7\n",
            "name;sales\n\"Azul;5\nTV 50\";6\nRojo;7\n",
        ];
        for file in files {
            let error = read(file.as_bytes(), None, Some(Delimiter::Semicolon)).err();
            assert_eq!(error, Some(ReadError::OpenQuote { line: 2 }), "{file}");
        }
    }

    #[test]
    fn rejects_what_is_not_a_table() {
        let web = Some(ReadError::Unsupported {
            format: OtherFormat::WebPage,
        });
        assert_eq!(read(b"\n<HTML><table>", None, None).err(), web);
        let image = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x01\0";
        assert_eq!(read(image, None, None).err(), Some(ReadError::NotATable));
        let control = b"\x01\x02\x03\x04 a,b";
        assert_eq!(read(control, None, None).err(), Some(ReadError::NotATable));
    }

    #[test]
    fn attack_a_row_with_too_many_columns() {
        let wide = "1,".repeat(limits::COLUMNS + 1);
        assert_eq!(
            read(wide.as_bytes(), None, None).err(),
            Some(ReadError::TooLarge)
        );
    }
}
