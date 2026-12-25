//! The cells of one sheet in little memory.

use std::collections::HashMap;

use jiff::civil::Date;

use crate::error::{ReadError, limits};

/// Texts up to this size are stored once when they repeat.
const SHARED_TEXT: usize = 64;
/// Different texts that the search for repeated ones remembers.
const REMEMBERED: usize = 50_000;

/// The content of a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cell<'a> {
    /// Nothing, or only spaces.
    Empty,
    /// A text without spaces at its ends.
    Text(&'a str),
    /// A number of a workbook.
    Number(f64),
    /// A date of a workbook, without its time.
    Date(Date),
    /// Something without a usable value, for example `#DIV/0!` or a formula without its result.
    Error,
}

impl Cell<'_> {
    /// Whether the cell has nothing.
    pub fn is_empty(self) -> bool {
        self == Cell::Empty
    }
}

#[derive(Clone, Copy)]
enum Stored {
    Empty,
    Text { start: u32, length: u32 },
    Number(f64),
    Date(Date),
    Error,
}

/// The rows of one sheet.
pub struct Grid {
    cells: Vec<Stored>,
    texts: String,
    /// Where each row starts in `cells`, and the end of the last one.
    starts: Vec<u32>,
    /// The line of the file of each row, when it is not the number of the row.
    lines: Vec<u32>,
}

impl Grid {
    /// The number of rows.
    pub fn rows(&self) -> usize {
        self.starts.len() - 1
    }

    /// The number of cells of a row, with the empty ones.
    pub fn width(&self, row: usize) -> usize {
        self.row(row).len()
    }

    /// A cell. A position outside the row is empty.
    pub fn get(&self, row: usize, column: usize) -> Cell<'_> {
        self.row(row)
            .get(column)
            .map_or(Cell::Empty, |&stored| self.show(stored))
    }

    /// The cells of a row.
    pub fn cells(&self, row: usize) -> impl Iterator<Item = Cell<'_>> {
        self.row(row).iter().map(|&stored| self.show(stored))
    }

    /// The number of the row in the program that wrote the file, counted from 1.
    pub fn line(&self, row: usize) -> u32 {
        let number = u32::try_from(row).unwrap_or(u32::MAX).saturating_add(1);
        self.lines.get(row).copied().unwrap_or(number)
    }

    fn row(&self, row: usize) -> &[Stored] {
        match (self.starts.get(row), self.starts.get(row + 1)) {
            (Some(&start), Some(&end)) => &self.cells[start as usize..end as usize],
            _ => &[],
        }
    }

    fn show(&self, stored: Stored) -> Cell<'_> {
        match stored {
            Stored::Empty => Cell::Empty,
            Stored::Text { start, length } => {
                let start = start as usize;
                Cell::Text(&self.texts[start..start + length as usize])
            }
            Stored::Number(number) => Cell::Number(number),
            Stored::Date(date) => Cell::Date(date),
            Stored::Error => Cell::Error,
        }
    }
}

/// Collects the cells of a sheet in reading order and stops at the limits.
pub(crate) struct Builder {
    grid: Grid,
    known: HashMap<Box<str>, u32>,
}

impl Builder {
    pub(crate) fn new() -> Self {
        Self {
            grid: Grid {
                cells: Vec::new(),
                texts: String::new(),
                starts: vec![0],
                lines: Vec::new(),
            },
            known: HashMap::new(),
        }
    }

    /// Adds the next cell of the row.
    pub(crate) fn push(&mut self, cell: Cell<'_>) -> Result<(), ReadError> {
        let start = self.grid.starts[self.grid.rows()] as usize;
        let width = self.grid.cells.len() - start;
        if self.grid.cells.len() >= limits::CELLS || width >= limits::COLUMNS {
            return Err(ReadError::TooLarge);
        }
        let stored = match cell {
            Cell::Empty => Stored::Empty,
            Cell::Text(text) => match text.trim() {
                "" => Stored::Empty,
                text => self.text(text)?,
            },
            Cell::Number(number) if number.is_finite() => Stored::Number(number),
            Cell::Number(_) | Cell::Error => Stored::Error,
            Cell::Date(date) => Stored::Date(date),
        };
        self.grid.cells.push(stored);
        Ok(())
    }

    /// Adds a cell at a column. Cells must come in order.
    pub(crate) fn push_at(&mut self, column: usize, cell: Cell<'_>) -> Result<(), ReadError> {
        let start = self.grid.starts[self.grid.rows()] as usize;
        let width = self.grid.cells.len() - start;
        if column < width {
            return Err(ReadError::Damaged);
        }
        if column >= limits::COLUMNS {
            return Err(ReadError::TooLarge);
        }
        for _ in width..column {
            self.push(Cell::Empty)?;
        }
        self.push(cell)
    }

    pub(crate) fn end_row(&mut self) -> Result<(), ReadError> {
        if self.grid.rows() >= limits::ROWS {
            return Err(ReadError::TooLarge);
        }
        let end = u32::try_from(self.grid.cells.len()).map_err(|_| ReadError::TooLarge)?;
        self.grid.starts.push(end);
        Ok(())
    }

    /// Ends a row that started at a line that is not its number.
    pub(crate) fn end_row_at(&mut self, line: u32) -> Result<(), ReadError> {
        self.end_row()?;
        self.grid.lines.push(line);
        Ok(())
    }

    /// The rows that are complete.
    pub(crate) fn rows(&self) -> usize {
        self.grid.rows()
    }

    pub(crate) fn finish(self) -> Grid {
        self.grid
    }

    fn text(&mut self, text: &str) -> Result<Stored, ReadError> {
        let length = u32::try_from(text.len()).map_err(|_| ReadError::TooLarge)?;
        if let Some(&start) = self.known.get(text) {
            return Ok(Stored::Text { start, length });
        }
        if self.grid.texts.len() + text.len() > limits::TEXT {
            return Err(ReadError::TooLarge);
        }
        let start = u32::try_from(self.grid.texts.len()).map_err(|_| ReadError::TooLarge)?;
        self.grid.texts.push_str(text);
        if text.len() <= SHARED_TEXT && self.known.len() < REMEMBERED {
            self.known.insert(text.into(), start);
        }
        Ok(Stored::Text { start, length })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_keep_their_place_and_repeated_texts_use_no_space() {
        let mut builder = Builder::new();
        builder.push_at(1, Cell::Text(" Hotel\u{a0}")).unwrap();
        builder.push_at(3, Cell::Number(1.5)).unwrap();
        builder.end_row().unwrap();
        builder.push(Cell::Text("Hotel")).unwrap();
        builder.push(Cell::Text("  ")).unwrap();
        assert_eq!(builder.push_at(1, Cell::Error), Err(ReadError::Damaged));
        builder.end_row().unwrap();
        let grid = builder.finish();
        assert_eq!(grid.rows(), 2);
        assert_eq!(grid.get(0, 0), Cell::Empty);
        assert_eq!(grid.get(0, 1), Cell::Text("Hotel"));
        assert_eq!(grid.get(0, 3), Cell::Number(1.5));
        assert_eq!(grid.get(0, 9), Cell::Empty);
        assert_eq!(grid.get(7, 0), Cell::Empty);
        assert_eq!((grid.width(1), grid.get(1, 1)), (2, Cell::Empty));
        assert_eq!(grid.texts.len(), 5);
        assert_eq!(size_of::<Stored>(), 16);
    }

    #[test]
    fn attack_a_sheet_that_is_too_wide() {
        let mut builder = Builder::new();
        let far = builder.push_at(limits::COLUMNS, Cell::Number(1.0));
        assert_eq!(far, Err(ReadError::TooLarge));
    }
}
