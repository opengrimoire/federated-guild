//! Why a file cannot be read, and the limits of a file.

use serde::Serialize;
use thiserror::Error;

/// Limits of a file. A file comes from outside, so its size, width and expanded content are hostile.
pub mod limits {
    /// Bytes of a file.
    pub const FILE: usize = 64 * 1024 * 1024;
    /// Rows of a sheet. Excel has the same limit.
    pub const ROWS: usize = 1_048_576;
    /// Columns with content.
    pub const COLUMNS: usize = 512;
    /// Bytes of the name of a column. A longer text in the row of the names is no name.
    pub const NAME: usize = 1024;
    /// Cells of a sheet, with the empty ones between others.
    pub const CELLS: usize = 8_000_000;
    /// Cells of all the sheets of an old Excel file.
    pub const OLD_EXCEL_CELLS: usize = 4_000_000;
    /// Bytes of all different texts of a sheet.
    pub const TEXT: usize = 256 * 1024 * 1024;
    /// Sheets of a workbook.
    pub const SHEETS: usize = 200;
    /// Expanded bytes of the sheets of a workbook.
    pub const SHEET_BYTES: u64 = 1024 * 1024 * 1024;
    /// Expanded bytes that the choice of a sheet reads. Many names can mean one large sheet, so the size of the sheets does not limit this.
    pub const SAMPLE_BYTES: u64 = 512 * 1024 * 1024;
    /// Expanded bytes of the other parts of a workbook, for example its texts and styles. An empty text has 5 bytes in the file and about 24 in the memory.
    pub const PART_BYTES: u64 = 64 * 1024 * 1024;
}

/// A format that the program recognizes but does not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OtherFormat {
    /// The binary format of Excel, `.xlsb`.
    BinaryExcel,
    /// The format of LibreOffice, `.ods`.
    OpenDocument,
    /// A web page. Some systems export one with the name of an Excel file.
    WebPage,
    /// A PDF document.
    Pdf,
}

/// Why a file cannot be read. The interface has a text for each kind that says what to change.
#[derive(Clone, Debug, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReadError {
    /// The file has too many bytes, rows, columns or cells.
    #[error("the file is larger than the limits")]
    TooLarge,
    /// The content is not text and not a workbook.
    #[error("the file is not a table")]
    NotATable,
    /// The program does not read this format.
    #[error("the format is not supported: {format:?}")]
    Unsupported {
        /// The format.
        format: OtherFormat,
    },
    /// The workbook has a password.
    #[error("the workbook has a password")]
    Locked,
    /// The content breaks the rules of its format.
    #[error("the file is damaged")]
    Damaged,
    /// The text does not follow the encoding that the person chose.
    #[error("the text has another encoding")]
    WrongEncoding,
    /// A text in quotes contains complete lines, or its last quote is missing.
    #[error("the quotes that start on line {line} do not close correctly")]
    OpenQuote {
        /// The line where the text starts, counted from 1.
        line: u32,
    },
    /// No row has content.
    #[error("the file has no rows")]
    Empty,
}
