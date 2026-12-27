//! The list of parts of a zip file, checked before anything is expanded.
//!
//! The library that expands a part stops when it gives more bytes than the list says. So a limit on the sizes in the list limits the memory and the time.

use crate::error::{OtherFormat, ReadError, limits};

const END: [u8; 4] = *b"PK\x05\x06";
const END_LENGTH: usize = 22;
const ENTRY: [u8; 4] = *b"PK\x01\x02";
const ENTRY_LENGTH: usize = 46;
/// Comes directly before the end when a file uses the large format.
const LARGE_LOCATOR: [u8; 4] = *b"PK\x06\x07";
const LARGE_LOCATOR_LENGTH: usize = 20;
/// The extra data with 64-bit sizes.
const LARGE_SIZES: u16 = 1;
const SHEETS: &str = "xl/worksheets/";
const MAX_PARTS: usize = 10_000;
/// The compression of a zip file never makes a content smaller than this fraction.
const LARGEST_RATIO: u64 = 1032;

/// The expanded bytes of the largest part.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Largest(u64);

impl Largest {
    /// The most bytes that reading one part expands, from the bytes that it takes from the file.
    pub(crate) fn expanded(self, taken: u64) -> u64 {
        taken.saturating_mul(LARGEST_RATIO).min(self.0)
    }
}

/// Checks that a zip file is a workbook that is safe to expand.
pub(crate) fn check(file: &[u8]) -> Result<Largest, ReadError> {
    let mut largest = 0;
    let mut sheets = 0_u64;
    let mut parts = 0_u64;
    let mut workbook = false;
    let mut binary = false;
    let mut open_document = false;
    for (name, size) in entries(file).ok_or(ReadError::Damaged)? {
        let name = name.to_ascii_lowercase();
        largest = largest.max(size);
        match name.starts_with(SHEETS) {
            true => sheets = sheets.saturating_add(size),
            false => parts = parts.saturating_add(size),
        }
        workbook |= name.starts_with("xl/");
        binary |= name == "xl/workbook.bin";
        open_document |= name == "content.xml";
    }
    let format = match (binary, workbook, open_document) {
        (true, ..) => Some(OtherFormat::BinaryExcel),
        (false, false, true) => Some(OtherFormat::OpenDocument),
        (false, true, _) => None,
        (false, false, false) => return Err(ReadError::NotATable),
    };
    if let Some(format) = format {
        return Err(ReadError::Unsupported { format });
    }
    if sheets > limits::SHEET_BYTES || parts > limits::PART_BYTES {
        return Err(ReadError::TooLarge);
    }
    Ok(Largest(largest))
}

/// The name and the expanded size of each part. `None` means that the list is not exact.
fn entries(file: &[u8]) -> Option<Vec<(String, u64)>> {
    let end = file.windows(END.len()).rposition(|bytes| bytes == END)?;
    let comment = usize::from(u16_at(file, end + 20)?);
    if end + END_LENGTH + comment != file.len() {
        return None;
    }
    let large = end.checked_sub(LARGE_LOCATOR_LENGTH);
    if large.is_some_and(|start| file[start..].starts_with(&LARGE_LOCATOR)) {
        return None;
    }
    let count = usize::from(u16_at(file, end + 10)?);
    let length = u32_at(file, end + 12)? as usize;
    let start = u32_at(file, end + 16)? as usize;
    if start.checked_add(length)? != end || count > MAX_PARTS {
        return None;
    }
    let mut entries = Vec::with_capacity(count);
    let mut place = start;
    for _ in 0..count {
        let entry = file.get(place..end)?;
        if !entry.starts_with(&ENTRY) {
            return None;
        }
        let name = usize::from(u16_at(entry, 28)?);
        let extra = usize::from(u16_at(entry, 30)?);
        let comment = usize::from(u16_at(entry, 32)?);
        let name_end = ENTRY_LENGTH + name;
        let size = match u32_at(entry, 24)? {
            u32::MAX => large_size(entry.get(name_end..name_end + extra)?)?,
            size => u64::from(size),
        };
        let name = String::from_utf8_lossy(entry.get(ENTRY_LENGTH..name_end)?);
        entries.push((name.into_owned(), size));
        place += name_end + extra + comment;
    }
    (place == end).then_some(entries)
}

/// The expanded size in the extra data. It is the first number, because only sizes that do not fit are there.
fn large_size(mut extra: &[u8]) -> Option<u64> {
    loop {
        let kind = u16_at(extra, 0)?;
        let length = usize::from(u16_at(extra, 2)?);
        let content = extra.get(4..4 + length)?;
        if kind == LARGE_SIZES {
            return Some(u64::from_le_bytes(content.get(..8)?.try_into().ok()?));
        }
        extra = &extra[4 + length..];
    }
}

fn u16_at(bytes: &[u8], place: usize) -> Option<u16> {
    let bytes = bytes.get(place..place.checked_add(2)?)?;
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

fn u32_at(bytes: &[u8], place: usize) -> Option<u32> {
    let bytes = bytes.get(place..place.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}
