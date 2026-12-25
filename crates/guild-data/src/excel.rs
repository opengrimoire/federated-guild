//! Excel workbooks.

use std::cell::Cell as Counter;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use calamine::{
    Data, DataRef, ExcelDateTime, Reader, Sheet, SheetType, SheetVisible, Xls, XlsError,
    XlsOptions, Xlsx, XlsxError, XlsxFormulaMetadata,
};
use jiff::civil::Date;

use crate::container::{self, Largest};
use crate::error::{ReadError, limits};
use crate::grid::{Builder, Cell, Grid};

/// The first bytes of a zip file, which a new workbook is.
pub(crate) const NEW: [u8; 4] = *b"PK\x03\x04";
/// The first bytes of a compound file, which an old workbook and a workbook with a password are.
pub(crate) const OLD: [u8; 8] = *b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1";
/// The name of the content of a workbook with a password, as the file stores it.
const LOCKED: &str = "EncryptedPackage";
/// The size of an entry in the list of streams of a compound file, and the places of the size and the kind of its name.
const ENTRY: usize = 128;
const ENTRY_NAME: usize = 64;
const ENTRY_KIND: usize = 66;
const STREAM: u8 = 2;
/// Numbers up to this size are exact in a workbook.
const EXACT: i64 = 1 << 53;

/// A file that counts the bytes that were read.
pub(crate) struct Counted<'a> {
    file: Cursor<&'a [u8]>,
    taken: Rc<Counter<u64>>,
}

impl Read for Counted<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.file.read(buffer)?;
        self.taken
            .set(self.taken.get().saturating_add(count as u64));
        Ok(count)
    }
}

impl Seek for Counted<'_> {
    fn seek(&mut self, place: SeekFrom) -> io::Result<u64> {
        self.file.seek(place)
    }
}

/// A workbook that is open.
pub(crate) enum Workbook<'a> {
    New {
        book: Box<Xlsx<Counted<'a>>>,
        taken: Rc<Counter<u64>>,
        largest: Largest,
    },
    Old(Box<Xls<Cursor<&'a [u8]>>>),
}

impl<'a> Workbook<'a> {
    pub(crate) fn open(file: &'a [u8]) -> Result<Self, ReadError> {
        if file.starts_with(&NEW) {
            let largest = container::check(file)?;
            let taken = Rc::new(Counter::new(0));
            let counted = Counted {
                file: Cursor::new(file),
                taken: Rc::clone(&taken),
            };
            let book = Box::new(guarded(|| Xlsx::new(counted).map_err(new_error))?);
            return Ok(Self::New {
                book,
                taken,
                largest,
            });
        }
        if file.as_chunks().0.iter().any(is_locked) {
            return Err(ReadError::Locked);
        }
        let mut options = XlsOptions::default();
        options.max_cells = limits::OLD_EXCEL_CELLS;
        let book =
            guarded(|| Xls::new_with_options(Cursor::new(file), options).map_err(old_error))?;
        Ok(Self::Old(Box::new(book)))
    }

    /// The names of the sheets that a person can see.
    pub(crate) fn sheets(&self) -> Result<Vec<String>, ReadError> {
        let sheets = match self {
            Self::New { book, .. } => book.sheets_metadata(),
            Self::Old(book) => book.sheets_metadata(),
        };
        if sheets.len() > limits::SHEETS {
            return Err(ReadError::TooLarge);
        }
        let visible = |sheet: &&Sheet| {
            sheet.typ == SheetType::WorkSheet && sheet.visible == SheetVisible::Visible
        };
        let names = sheets.iter().filter(visible);
        Ok(names.map(|sheet| sheet.name.clone()).collect())
    }

    /// Reads the first rows of a sheet, and says the most bytes that this expanded. An old workbook is already expanded.
    pub(crate) fn sample(&mut self, sheet: &str, rows: usize) -> Result<(Grid, u64), ReadError> {
        if let Self::New { taken, .. } = self {
            taken.set(0);
        }
        let grid = self.read(sheet, rows)?;
        let expanded = match self {
            Self::New { taken, largest, .. } => largest.expanded(taken.get()),
            Self::Old(_) => 0,
        };
        Ok((grid, expanded))
    }

    /// Reads the first rows of a sheet.
    pub(crate) fn read(&mut self, sheet: &str, rows: usize) -> Result<Grid, ReadError> {
        guarded(|| match self {
            Self::New { book, .. } => read_new(book, sheet, rows),
            Self::Old(book) => read_old(book, sheet, rows),
        })
    }
}

/// Whether a part of a compound file is the entry of a content with a password. A cell can have the same text.
fn is_locked(entry: &[u8; ENTRY]) -> bool {
    let name: Vec<u8> = LOCKED.encode_utf16().flat_map(u16::to_le_bytes).collect();
    // The size includes the zero at the end.
    let size = u16::from_le_bytes([entry[ENTRY_NAME], entry[ENTRY_NAME + 1]]);
    entry.starts_with(&name) && usize::from(size) == name.len() + 2 && entry[ENTRY_KIND] == STREAM
}

/// The library reads hostile files and can still have a fault. A panic of it means a damaged file.
fn guarded<T>(read: impl FnOnce() -> Result<T, ReadError>) -> Result<T, ReadError> {
    catch_unwind(AssertUnwindSafe(read)).unwrap_or(Err(ReadError::Damaged))
}

fn new_error(error: XlsxError) -> ReadError {
    match error {
        XlsxError::Password => ReadError::Locked,
        _ => ReadError::Damaged,
    }
}

fn old_error(error: XlsError) -> ReadError {
    match error {
        XlsError::Password => ReadError::Locked,
        XlsError::CellLimitExceeded { .. } => ReadError::TooLarge,
        _ => ReadError::Damaged,
    }
}

fn read_new(book: &mut Xlsx<Counted<'_>>, sheet: &str, rows: usize) -> Result<Grid, ReadError> {
    let mut reader = book.worksheet_cells_reader(sheet).map_err(new_error)?;
    let mut builder = Builder::new();
    while let Some(record) = reader
        .next_cell_with_formula_metadata()
        .map_err(new_error)?
    {
        let (row, column) = record.pos;
        let (row, column) = (row as usize, column as usize);
        let whole;
        let cell = match &record.value {
            DataRef::Empty => match record.formula {
                // The program that wrote the file did not calculate it.
                Some(formula) if has_text(&formula) => Cell::Error,
                _ => continue,
            },
            DataRef::Int(number) => {
                whole = number.to_string();
                exact(*number, &whole)
            }
            DataRef::Float(number) => Cell::Number(*number),
            DataRef::String(text) => Cell::Text(text),
            DataRef::SharedString(text) => Cell::Text(text),
            DataRef::Bool(value) => logical(*value),
            DataRef::DateTime(date) => day(date),
            DataRef::DateTimeIso(text) => iso_day(text),
            DataRef::DurationIso(_) | DataRef::Error(_) => Cell::Error,
        };
        if row >= limits::ROWS {
            return Err(ReadError::TooLarge);
        }
        if row >= rows {
            break;
        }
        if row < builder.rows() {
            return Err(ReadError::Damaged);
        }
        while builder.rows() < row {
            builder.end_row()?;
        }
        builder.push_at(column, cell)?;
    }
    builder.end_row()?;
    Ok(builder.finish())
}

fn read_old(book: &mut Xls<Cursor<&[u8]>>, sheet: &str, rows: usize) -> Result<Grid, ReadError> {
    let range = book.worksheet_range(sheet).map_err(old_error)?;
    let mut builder = Builder::new();
    let (first_row, first_column) = range.start().unwrap_or_default();
    for _ in 0..first_row {
        builder.end_row()?;
    }
    for row in range.rows().take(rows.saturating_sub(first_row as usize)) {
        for (column, value) in row.iter().enumerate() {
            let whole;
            let cell = match value {
                Data::Empty => continue,
                Data::Int(number) => {
                    whole = number.to_string();
                    exact(*number, &whole)
                }
                Data::Float(number) => Cell::Number(*number),
                Data::String(text) => Cell::Text(text),
                Data::Bool(value) => logical(*value),
                Data::DateTime(date) => day(date),
                Data::DateTimeIso(text) => iso_day(text),
                Data::DurationIso(_) | Data::Error(_) => Cell::Error,
            };
            builder.push_at(first_column as usize + column, cell)?;
        }
        builder.end_row()?;
    }
    Ok(builder.finish())
}

fn has_text(formula: &XlsxFormulaMetadata) -> bool {
    match formula {
        XlsxFormulaMetadata::Normal { formula } => !formula.is_empty(),
        _ => true,
    }
}

/// A whole number. One that a workbook cannot hold exactly stays as its digits.
fn exact(number: i64, digits: &str) -> Cell<'_> {
    if number.abs() <= EXACT {
        Cell::Number(number as f64)
    } else {
        Cell::Text(digits)
    }
}

fn logical(value: bool) -> Cell<'static> {
    Cell::Text(if value { "TRUE" } else { "FALSE" })
}

/// The day of a date. A time or a duration alone has no day.
fn day(date: &ExcelDateTime) -> Cell<'static> {
    if date.is_duration() || date.as_f64() < 1.0 {
        return Cell::Error;
    }
    let (year, month, day, ..) = date.to_ymd_hms_milli();
    let parts = (i16::try_from(year), i8::try_from(month), i8::try_from(day));
    let (Ok(year), Ok(month), Ok(day)) = parts else {
        return Cell::Error;
    };
    Date::new(year, month, day).map_or(Cell::Error, Cell::Date)
}

fn iso_day(text: &str) -> Cell<'static> {
    let day = text.get(..10).and_then(|day| day.parse().ok());
    day.map_or(Cell::Error, Cell::Date)
}
