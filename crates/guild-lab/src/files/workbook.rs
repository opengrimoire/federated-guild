//! Small workbooks in the new and the old format of Excel.

use std::fmt::Write;

use jiff::civil::{Date, date};

use super::zip::zip;

/// One cell.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Nothing.
    Empty,
    /// A text.
    Text(String),
    /// A number.
    Number(f64),
    /// A day, stored as a number with a date format.
    Day(Date),
    /// An error, for example of a division by zero.
    Error,
    /// A formula without its result.
    Formula(String),
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

/// A sheet with its name and rows.
pub type Sheet<'a> = (&'a str, Vec<Vec<Value>>);

/// The number of a day in a workbook.
pub fn serial(day: Date) -> i32 {
    let start = date(1899, 12, 30);
    start.until(day).map_or(0, |span| span.get_days())
}

/// A workbook in the new format.
pub fn xlsx(sheets: &[Sheet<'_>]) -> Vec<u8> {
    const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";
    let mut names = String::new();
    let mut links = String::new();
    let mut kinds = String::new();
    let mut parts: Vec<(String, String)> = Vec::new();
    for (place, (name, rows)) in sheets.iter().enumerate() {
        let number = place + 1;
        let name = escaped(name);
        let _ = write!(
            names,
            r#"<sheet name="{name}" sheetId="{number}" r:id="rId{number}"/>"#
        );
        let _ = write!(
            links,
            r#"<Relationship Id="rId{number}" Type="{RELATIONS}/worksheet" Target="worksheets/sheet{number}.xml"/>"#
        );
        let _ = write!(
            kinds,
            r#"<Override PartName="/xl/worksheets/sheet{number}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        );
        let content = format!(
            r#"{HEAD}<worksheet xmlns="{MAIN}"><sheetData>{}</sheetData></worksheet>"#,
            rows_xml(rows)
        );
        parts.push((format!("xl/worksheets/sheet{number}.xml"), content));
    }
    let styles = sheets.len() + 1;
    parts.push(("[Content_Types].xml".into(), format!(
        r#"{HEAD}<Types xmlns="{PACKAGE}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>{kinds}</Types>"#
    )));
    parts.push(("_rels/.rels".into(), format!(
        r#"{HEAD}<Relationships xmlns="{PACKAGE}/relationships"><Relationship Id="rId1" Type="{RELATIONS}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
    )));
    parts.push(("xl/workbook.xml".into(), format!(
        r#"{HEAD}<workbook xmlns="{MAIN}" xmlns:r="{RELATIONS}"><sheets>{names}</sheets></workbook>"#
    )));
    parts.push(("xl/_rels/workbook.xml.rels".into(), format!(
        r#"{HEAD}<Relationships xmlns="{PACKAGE}/relationships">{links}<Relationship Id="rId{styles}" Type="{RELATIONS}/styles" Target="styles.xml"/></Relationships>"#
    )));
    // The second style shows a number as a day.
    parts.push(("xl/styles.xml".into(), format!(
        r#"{HEAD}<styleSheet xmlns="{MAIN}"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/></cellXfs></styleSheet>"#
    )));
    let parts: Vec<(&str, &[u8])> = parts
        .iter()
        .map(|(name, content)| (name.as_str(), content.as_bytes()))
        .collect();
    zip(&parts)
}

fn rows_xml(rows: &[Vec<Value>]) -> String {
    let mut xml = String::new();
    for (row, cells) in rows.iter().enumerate() {
        let row = row + 1;
        let _ = write!(xml, r#"<row r="{row}">"#);
        for (column, cell) in cells.iter().enumerate() {
            let place = format!("{}{row}", letters(column));
            let _ = match cell {
                Value::Empty => Ok(()),
                Value::Text(text) => write!(
                    xml,
                    r#"<c r="{place}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                    escaped(text)
                ),
                Value::Number(number) => write!(xml, r#"<c r="{place}"><v>{number}</v></c>"#),
                Value::Day(day) => {
                    write!(xml, r#"<c r="{place}" s="1"><v>{}</v></c>"#, serial(*day))
                }
                Value::Error => write!(xml, r#"<c r="{place}" t="e"><v>#DIV/0!</v></c>"#),
                Value::Formula(formula) => {
                    write!(xml, r#"<c r="{place}"><f>{}</f></c>"#, escaped(formula))
                }
            };
        }
        xml.push_str("</row>");
    }
    xml
}

/// The name of a column: A to Z, then AA.
fn letters(mut column: usize) -> String {
    let mut name = String::new();
    loop {
        let letter = u8::try_from(column % 26).unwrap_or(0);
        name.insert(0, char::from(b'A' + letter));
        if column < 26 {
            return name;
        }
        column = column / 26 - 1;
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const SECTOR: usize = 512;
/// A smaller stream goes to a special place, so this program adds zeros up to this size.
const LEAST_STREAM: usize = 4096;
const FREE: u32 = 0xFFFF_FFFF;
const LAST: u32 = 0xFFFF_FFFE;
const TABLE: u32 = 0xFFFF_FFFD;

/// A workbook with one sheet in the old format.
pub fn xls(name: &str, rows: &[Vec<Value>]) -> Vec<u8> {
    let start = |kind: u16| {
        let mut content = Vec::new();
        for number in [0x0600_u16, kind, 0x0DBB, 0x07CC, 0, 0, 6, 0] {
            content.extend(number.to_le_bytes());
        }
        record(0x0809, &content)
    };
    let mut globals = start(0x0005);
    // The first format shows a number and the second one a day.
    for format in [0_u16, 14] {
        let mut content = vec![0; 20];
        content[2..4].copy_from_slice(&format.to_le_bytes());
        globals.extend(record(0x00E0, &content));
    }
    let sheet_record = 4 + 6 + 2 + name.len();
    let sheet_start = u32::try_from(globals.len() + sheet_record + 4).unwrap_or(0);
    let mut content = sheet_start.to_le_bytes().to_vec();
    content.extend([0, 0, u8::try_from(name.len()).unwrap_or(0), 0]);
    content.extend(name.as_bytes());
    globals.extend(record(0x0085, &content));
    globals.extend(record(0x000A, &[]));

    let mut stream = globals;
    stream.extend(start(0x0010));
    for (row, cells) in rows.iter().enumerate() {
        for (column, cell) in cells.iter().enumerate() {
            let place = |style: u16| {
                [row, column]
                    .map(|number| u16::try_from(number).unwrap_or(0))
                    .into_iter()
                    .chain([style])
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<u8>>()
            };
            let number = |style, number: f64| {
                let mut content = place(style);
                content.extend(number.to_le_bytes());
                record(0x0203, &content)
            };
            match cell {
                Value::Empty | Value::Formula(_) => {}
                Value::Number(value) => stream.extend(number(0, *value)),
                Value::Day(day) => stream.extend(number(1, f64::from(serial(*day)))),
                Value::Error => {
                    let mut content = place(0);
                    // A division by zero.
                    content.extend([0x07, 1]);
                    stream.extend(record(0x0205, &content));
                }
                Value::Text(text) => {
                    let letters: Vec<u16> = text.encode_utf16().collect();
                    let mut content = place(0);
                    content.extend(u16::try_from(letters.len()).unwrap_or(0).to_le_bytes());
                    // Two bytes for each letter.
                    content.push(1);
                    content.extend(letters.into_iter().flat_map(u16::to_le_bytes));
                    stream.extend(record(0x0204, &content));
                }
            }
        }
    }
    stream.extend(record(0x000A, &[]));
    compound("Workbook", stream)
}

fn record(kind: u16, content: &[u8]) -> Vec<u8> {
    let length = u16::try_from(content.len()).unwrap_or(u16::MAX);
    let mut record = kind.to_le_bytes().to_vec();
    record.extend(length.to_le_bytes());
    record.extend(content);
    record
}

/// A compound file with one stream. The first sector has the table of sectors and the second one the list of streams.
pub fn compound(name: &str, mut stream: Vec<u8>) -> Vec<u8> {
    let length = stream.len().max(LEAST_STREAM);
    stream.resize(length.next_multiple_of(SECTOR), 0);
    let sectors = u32::try_from(stream.len() / SECTOR).unwrap_or(0);

    let mut file = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".to_vec();
    file.extend([0; 16]);
    // Version 3 with sectors of 512 bytes and small sectors of 64 bytes.
    for number in [0x3E_u16, 3, 0xFFFE, 9, 6] {
        file.extend(number.to_le_bytes());
    }
    file.extend([0; 10]);
    let least = u32::try_from(LEAST_STREAM).unwrap_or(0);
    for number in [1, 1, 0, least, LAST, 0, LAST, 0, 0] {
        file.extend(number.to_le_bytes());
    }
    file.resize(SECTOR, 0xFF);

    let mut table = vec![TABLE, LAST];
    table.extend((1..sectors).map(|sector| sector + 2));
    table.push(LAST);
    table.resize(SECTOR / 4, FREE);
    file.extend(table.into_iter().flat_map(u32::to_le_bytes));

    let entry = |name: &str, kind: u8, child: u32, start: u32, length: usize| {
        let mut entry: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let size = if name.is_empty() { 0 } else { entry.len() + 2 };
        entry.resize(64, 0);
        entry.extend(u16::try_from(size).unwrap_or(0).to_le_bytes());
        entry.extend([kind, 1]);
        for number in [FREE, FREE, child] {
            entry.extend(number.to_le_bytes());
        }
        entry.resize(116, 0);
        entry.extend(start.to_le_bytes());
        entry.extend((length as u64).to_le_bytes());
        entry
    };
    file.extend(entry("Root Entry", 5, 1, LAST, 0));
    file.extend(entry(name, 2, FREE, 2, length));
    file.extend(entry("", 0, FREE, 0, 0));
    file.extend(entry("", 0, FREE, 0, 0));
    file.extend(stream);
    file
}
