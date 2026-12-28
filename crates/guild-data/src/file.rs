//! A file as a table with named columns. Every guess about it is visible and can be changed.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::dates::DateText;
use crate::decimal::NumberText;
use crate::error::{ReadError, limits};
use crate::excel::{self, Workbook};
use crate::grid::{Cell, Grid};
use crate::text::{self, Delimiter, Encoding};
use crate::words;

/// Rows of each sheet that the choice of a sheet looks at.
const SHEET_SAMPLE: usize = 60;
/// The names of the columns are in the first rows.
const HEADER_ROWS: usize = 30;
/// Rows that show the usual number of columns.
const WIDTH_SAMPLE: usize = 200;
/// Part of the usual number of columns that a row of names fills, in percent.
const HEADER_FILL: usize = 60;
/// A table with this many months next to each other has one column for each month.
const MONTH_COLUMNS: usize = 3;

/// Where the names of the columns are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Header {
    /// The file has no names.
    None,
    /// A line of the file, counted from 1.
    Line {
        /// The number of the line.
        line: u32,
    },
}

/// What a person changed about how to read the file. The rest is a guess.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choices {
    /// The encoding of a text file.
    pub encoding: Option<Encoding>,
    /// The delimiter of a text file.
    pub delimiter: Option<Delimiter>,
    /// The sheet of a workbook.
    pub sheet: Option<String>,
    /// The names of the columns.
    pub header: Option<Header>,
}

/// A column by its name. A column without a name uses its place.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnRef {
    /// The name in the file.
    pub name: Option<String>,
    /// The number of the column among those with the same name, or among all when it has no name. It counts from 1.
    pub number: u32,
}

/// One sheet of a workbook.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SheetInfo {
    /// The name of the sheet.
    pub name: String,
    /// Whether it has the same columns as the sheet that is read, for example one sheet for each month.
    pub same_columns: bool,
    /// Whether the program looked at its first rows. A workbook with many large sheets reaches a limit first.
    pub is_known: bool,
}

/// The kind of the file and how it was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Format {
    /// A text file.
    Text {
        /// Its encoding.
        encoding: Encoding,
        /// Its delimiter.
        delimiter: Delimiter,
    },
    /// An Excel workbook.
    Workbook {
        /// The sheet that is read.
        sheet: String,
        /// The sheets that a person can see.
        sheets: Vec<SheetInfo>,
        /// The sheet of the choices, when the workbook does not have it.
        missing: Option<String>,
    },
}

/// A file that is open. It stays in the memory of this program.
pub struct DataFile {
    /// The kind of the file and how it was read.
    pub format: Format,
    /// Where the names of the columns are.
    pub header: Header,
    /// The columns in the order of the file.
    pub columns: Vec<ColumnRef>,
    pub(crate) grid: Grid,
    first_row: usize,
    /// The number of columns up to the last name.
    names: Option<usize>,
    /// The number of cells in the line of the names, with the empty ones.
    header_width: Option<usize>,
}

impl DataFile {
    /// Reads the bytes of a file.
    pub fn open(file: &[u8], choices: &Choices) -> Result<Self, ReadError> {
        if file.len() > limits::FILE {
            return Err(ReadError::TooLarge);
        }
        let (format, grid) = if file.starts_with(&excel::NEW) || file.starts_with(&excel::OLD) {
            open_workbook(file, choices)?
        } else {
            let text = text::read(file, choices.encoding, choices.delimiter)?;
            let format = Format::Text {
                encoding: text.encoding,
                delimiter: text.delimiter,
            };
            (format, text.grid)
        };
        let filled = |row: &usize| !is_blank(&grid, *row);
        let first = (0..grid.rows()).find(filled).ok_or(ReadError::Empty)?;
        let header_row = match choices.header {
            None => guess_header(&grid),
            Some(Header::None) => None,
            Some(Header::Line { line }) => {
                // A line that the file does not have gives no names, and then no column fits the mapping.
                (0..grid.rows()).find(|&row| grid.line(row) == line)
            }
        };
        Ok(Self {
            format,
            header: header_row.map_or(Header::None, |row| Header::Line {
                line: grid.line(row),
            }),
            names: header_row.map(|row| names_width(&grid, row)),
            header_width: header_row.map(|row| grid.width(row)),
            columns: columns(&grid, header_row),
            first_row: header_row.map_or(first, |row| row + 1),
            grid,
        })
    }

    /// The place of a column.
    pub fn column(&self, column: &ColumnRef) -> Option<usize> {
        self.columns.iter().position(|known| known == column)
    }

    /// The rows after the names.
    pub fn rows(&self) -> Range<usize> {
        self.first_row..self.grid.rows()
    }

    /// A cell of a row and a column.
    pub fn cell(&self, row: usize, column: usize) -> Cell<'_> {
        self.grid.get(row, column)
    }

    pub(crate) fn cells(&self, row: usize) -> impl Iterator<Item = Cell<'_>> {
        self.grid.cells(row)
    }

    /// The cells that the file has in a row, with the empty ones.
    pub(crate) fn width(&self, row: usize) -> usize {
        self.grid.width(row)
    }

    pub(crate) fn is_blank(&self, row: usize) -> bool {
        is_blank(&self.grid, row)
    }

    /// The number of columns up to the last one with a name.
    pub(crate) fn names_width(&self) -> Option<usize> {
        self.names
    }

    /// The number of cells in the line of the names, with the empty ones.
    pub(crate) fn header_width(&self) -> Option<usize> {
        self.header_width
    }

    /// The line of the file of a row, counted from 1.
    pub fn line(&self, row: usize) -> u32 {
        self.grid.line(row)
    }

    /// The lines of the file before the table and the first ones of it, to look at the guesses.
    pub fn preview(
        &self,
        rows: usize,
    ) -> impl Iterator<Item = (u32, impl Iterator<Item = Cell<'_>>)> {
        (0..self.grid.rows().min(rows)).map(|row| (self.grid.line(row), self.grid.cells(row)))
    }

    /// Whether the names of the columns are months. Such a table needs one row for each month.
    pub fn has_month_columns(&self) -> bool {
        let Header::Line { line } = self.header else {
            return false;
        };
        let row = (0..self.first_row)
            .rev()
            .find(|&row| self.grid.line(row) == line);
        let is_month = |cell: Cell<'_>| match cell {
            Cell::Date(_) => true,
            Cell::Text(text) => {
                words::month(&words::plain(text)).is_some()
                    || matches!(DateText::read(text), Some(DateText::Month(_)))
            }
            _ => false,
        };
        row.is_some_and(|row| {
            self.grid.cells(row).filter(|&cell| is_month(cell)).count() >= MONTH_COLUMNS
        })
    }
}

/// What the first rows of a sheet say.
struct Sample {
    /// Its columns, when it has names.
    columns: Option<Vec<ColumnRef>>,
    score: (bool, usize),
}

fn open_workbook(file: &[u8], choices: &Choices) -> Result<(Format, Grid), ReadError> {
    let mut book = Workbook::open(file)?;
    let chosen = choices.sheet.as_ref();
    let names = book.sheets()?;
    // The sheet that the person chose is always known.
    let first = names.iter().position(|name| Some(name) == chosen);
    let others = (0..names.len()).filter(|&place| Some(place) != first);
    let mut samples: Vec<Option<Sample>> = names.iter().map(|_| None).collect();
    let mut expanded = 0_u64;
    for place in first.into_iter().chain(others) {
        if expanded >= limits::SAMPLE_BYTES {
            break;
        }
        let (grid, bytes) = book.sample(&names[place], SHEET_SAMPLE)?;
        expanded = expanded.saturating_add(bytes);
        let header = guess_header(&grid);
        let filled = (0..grid.rows())
            .filter(|&row| !is_blank(&grid, row))
            .count();
        let columns = columns(&grid, header);
        // A sheet with names comes before one without them, and then the one with more rows.
        let score = (header.is_some(), if columns.len() > 1 { filled } else { 0 });
        samples[place] = Some(Sample {
            columns: header.map(|_| columns),
            score,
        });
    }
    let score = |place: usize| samples[place].as_ref().map(|sample| sample.score);
    let best = || (0..names.len()).max_by_key(|&place| (score(place), std::cmp::Reverse(place)));
    let place = first.or_else(best).ok_or(ReadError::Empty)?;
    let sheet = names[place].clone();
    let grid = book.read(&sheet, limits::ROWS)?;
    let columns = |place: usize| samples[place].as_ref()?.columns.as_ref();
    let sheets = names
        .into_iter()
        .enumerate()
        .map(|(other, name)| SheetInfo {
            name,
            same_columns: other != place
                && columns(other).is_some()
                && columns(other) == columns(place),
            is_known: samples[other].is_some(),
        });
    let format = Format::Workbook {
        sheet,
        sheets: sheets.collect(),
        missing: chosen.filter(|_| first.is_none()).cloned(),
    };
    Ok((format, grid))
}

fn is_blank(grid: &Grid, row: usize) -> bool {
    grid.cells(row).all(Cell::is_empty)
}

/// The place after the last cell with content.
fn names_width(grid: &Grid, row: usize) -> usize {
    let cells = grid.cells(row).enumerate();
    let last = cells.filter(|(_, cell)| !cell.is_empty()).last();
    last.map_or(0, |(place, _)| place + 1)
}

fn filled(grid: &Grid, row: usize) -> usize {
    grid.cells(row).filter(|cell| !cell.is_empty()).count()
}

/// The first row that looks like names: it is almost as wide as the table and has only texts that are not values.
fn guess_header(grid: &Grid) -> Option<usize> {
    let mut widths = vec![0_usize; limits::COLUMNS + 1];
    let rows = (0..grid.rows()).map(|row| filled(grid, row));
    for width in rows.filter(|&width| width > 0).take(WIDTH_SAMPLE) {
        widths[width] += 1;
    }
    let usual = (1..widths.len()).max_by_key(|&width| (widths[width], width))?;
    let least = (usual * HEADER_FILL).div_ceil(100).max(usual.min(2));
    let is_name = |cell: Cell<'_>, months: bool| match cell {
        Cell::Empty => true,
        Cell::Text(text) => {
            NumberText::read(text).is_none() && !words::is_missing(text) && !is_day(text)
        }
        Cell::Date(_) => months,
        Cell::Number(_) | Cell::Error => false,
    };
    (0..grid.rows().min(HEADER_ROWS)).find(|&row| {
        // A workbook can write a month as its first day.
        let days = grid.cells(row).filter(|cell| matches!(cell, Cell::Date(_)));
        let months = days.count() >= MONTH_COLUMNS;
        filled(grid, row) >= least && grid.cells(row).all(|cell| is_name(cell, months))
    })
}

fn is_day(text: &str) -> bool {
    !matches!(DateText::read(text), None | Some(DateText::Month(_)))
}

/// The columns that have content, with their names.
fn columns(grid: &Grid, header: Option<usize>) -> Vec<ColumnRef> {
    let count = (0..grid.rows())
        .filter_map(|row| {
            let filled = grid.cells(row).enumerate();
            let last = filled.filter(|(_, cell)| !cell.is_empty()).last();
            last.map(|(place, _)| place + 1)
        })
        .max()
        .unwrap_or(0);
    let mut columns: Vec<ColumnRef> = Vec::with_capacity(count);
    for place in 0..count {
        let name = header.and_then(|row| match grid.get(row, place) {
            Cell::Text(text) => Some(text.split_whitespace().collect::<Vec<_>>().join(" ")),
            Cell::Number(number) => Some(number.to_string()),
            Cell::Date(date) => Some(date.to_string()),
            Cell::Empty | Cell::Error => None,
        });
        // A longer text is no name, so the app shows the column by its number.
        let name = name.filter(|name| name.len() <= limits::NAME);
        let number = match &name {
            Some(_) => 1 + columns.iter().filter(|column| column.name == name).count(),
            None => place + 1,
        };
        columns.push(ColumnRef {
            name,
            number: u32::try_from(number).unwrap_or(u32::MAX),
        });
    }
    columns
}
