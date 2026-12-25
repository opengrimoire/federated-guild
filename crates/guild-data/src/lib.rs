//! Import of CSV and Excel files, the mapping of columns to study fields, and checks.
//!
//! Nothing here uses the network or writes a file. A file is hostile input, and a guess never changes a number silently: it is visible, or the import stops and says what to change.

mod concepts;
mod connect;
mod container;
mod dates;
mod decimal;
mod error;
mod excel;
mod file;
mod finding;
mod grid;
mod mapping;
mod prepare;
mod suggest;
mod survey;
mod text;
mod units;
mod words;

pub use connect::{Connection, Prepared, Report, connect};
pub use dates::DateOrder;
pub use decimal::{Factor, FactorError, Mark};
pub use error::{OtherFormat, ReadError, limits};
pub use file::{Choices, ColumnRef, DataFile, Format, Header, SheetInfo};
pub use finding::{Finding, Need, Rows};
pub use grid::Cell;
pub use mapping::{
    Dash, DateSource, FieldLink, FieldShape, Filter, Keep, Mapping, MappingError, NumberSource,
    Saved, SegmentLink, Shape,
};
pub use prepare::{Amount, Record, rows};
pub use suggest::{Suggestion, same_names, suggest};
pub use survey::{Days, Example, cell_text};
pub use text::{Delimiter, Encoding};
pub use words::plain;
