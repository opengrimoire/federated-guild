//! How the app reads the file: its letters, what separates its columns, its sheet, the line with the names, and its first lines.

use gpui::{App, Div, Entity, IntoElement, ParentElement, SharedString, Styled, div};
use guild_app::{Answer, FileView};
use guild_data::{Choices, Delimiter, Encoding, Format, Header};

use super::FilePage;
use crate::format::count;
use crate::parts::options::Choice;
use crate::parts::select::Select;
use crate::parts::space::{L, XL};
use crate::parts::table::{Cell, Table};
use crate::texts::{file, language};
use crate::theme::u;

/// Every way to write letters that the app can read, in the order of the list.
const ENCODINGS: [Encoding; 5] = [
    Encoding::Utf8,
    Encoding::Utf16Le,
    Encoding::Utf16Be,
    Encoding::Windows1252,
    Encoding::Cp850,
];
/// Everything that can separate the columns of a text file, in the order of the list.
const DELIMITERS: [Delimiter; 4] = [
    Delimiter::Comma,
    Delimiter::Semicolon,
    Delimiter::Tab,
    Delimiter::Pipe,
];
/// Usual width of a choice, and its largest width.
const CHOICE: (f32, f32) = (240.0, 288.0);

/// The choices about the reading, and the first lines of the file below them.
pub fn reading(file: &FileView, page: &Entity<FilePage>, cx: &App) -> Div {
    let language = language(cx);
    let choice = |control: gpui::AnyElement| {
        div()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(u(CHOICE.0))
            .max_w(u(CHOICE.1))
            .min_w_0()
            .child(control)
    };
    let format = match &file.format {
        Format::Text {
            encoding,
            delimiter,
        } => {
            let encodings =
                ENCODINGS.map(|value| Choice::new(value, file::encodings(language, value)));
            let delimiters =
                DELIMITERS.map(|value| Choice::new(value, file::delimiters(language, value)));
            let encoding = Select::new(
                "encoding",
                file::encoding(language),
                encodings.to_vec(),
                Some(*encoding),
            )
            .on_choose(reads(page, |choices, value: &Encoding| {
                choices.encoding = Some(*value);
            }));
            let delimiter = Select::new(
                "delimiter",
                file::delimiter(language),
                delimiters.to_vec(),
                Some(*delimiter),
            )
            .on_choose(reads(page, |choices, value: &Delimiter| {
                choices.delimiter = Some(*value);
            }));
            vec![
                choice(encoding.into_any_element()),
                choice(delimiter.into_any_element()),
            ]
        }
        Format::Workbook { sheet, sheets, .. } => {
            let sheets = sheets.iter();
            let sheets = sheets.map(|sheet| Choice::new(sheet.name.clone(), sheet.name.clone()));
            let sheet = Select::new(
                "sheet",
                file::sheet(language),
                sheets.collect(),
                Some(sheet.clone()),
            )
            .on_choose(reads(page, |choices, value: &String| {
                // Another sheet can have its names in another line.
                choices.sheet = Some(value.clone());
                choices.header = None;
            }));
            vec![choice(sheet.into_any_element())]
        }
    };
    let header = Select::new(
        "header",
        file::header(language),
        headers(file, cx),
        Some(file.header),
    )
    .on_choose(reads(page, |choices, value: &Header| {
        choices.header = Some(*value);
    }));
    div()
        .flex()
        .flex_col()
        .gap(XL)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(L)
                .children(format)
                .child(choice(header.into_any_element())),
        )
        .child(preview(file, cx))
}

/// How the app reads the file now, in a few words: what separates its columns or its sheet, and where the names are.
pub fn summary(file: &FileView, cx: &App) -> SharedString {
    let language = language(cx);
    let first: SharedString = match &file.format {
        Format::Text { delimiter, .. } => file::delimiters(language, *delimiter).into(),
        Format::Workbook { sheet, .. } => sheet.clone().into(),
    };
    let names: SharedString = match file.header {
        Header::Line { line } => file::header_line(language, count(line)).into(),
        Header::None => file::no_names(language).into(),
    };
    file::reading_now(language, first, names).into()
}

/// What a select does with another value: one answer about the reading, with the other choices as they are when its turn comes.
fn reads<T: Clone + 'static>(
    page: &Entity<FilePage>,
    change: fn(&mut Choices, &T),
) -> impl Fn(&T, &mut gpui::Window, &mut App) + 'static {
    let page = page.clone();
    move |value, window, cx| {
        let value = value.clone();
        page.update(cx, |page, cx| {
            let choice = move |file: &FileView| {
                let mut choices = file.mapping.choices.clone();
                change(&mut choices, &value);
                Some(Answer::Read { choices })
            };
            page.answer(choice, window, cx);
        });
    }
}

/// The lines that can have the names of the columns: each line that the person sees, and the one that has them now.
fn headers(file: &FileView, cx: &App) -> Vec<Choice<Header>> {
    let language = language(cx);
    let mut lines: Vec<u32> = file.lines.iter().map(|line| line.line).collect();
    if let Header::Line { line } = file.header
        && !lines.contains(&line)
    {
        lines.push(line);
    }
    let lines = lines.into_iter().map(|line| {
        Choice::new(
            Header::Line { line },
            file::header_line(language, count(line)),
        )
    });
    let none = Choice::new(Header::None, file::no_header(language));
    lines.chain([none]).collect()
}

/// The first lines of the file as they are, with the line of the names in strong letters.
fn preview(file: &FileView, cx: &App) -> Table {
    let language = language(cx);
    let longest = file.lines.iter().map(|line| line.cells.len()).max();
    let columns = file.columns.len().max(longest.unwrap_or_default());
    let numbers = (1..=columns).map(|number| file::unnamed(language, count(number)).into());
    let heads: Vec<SharedString> = [file::line(language).into()]
        .into_iter()
        .chain(numbers)
        .collect();
    let rows = file.lines.iter().map(|line| {
        let cells = line.cells.iter().map(|cell| Cell::new(cell.clone()));
        [Cell::new(count(line.line))]
            .into_iter()
            .chain(cells)
            .collect()
    });
    let strong = match file.header {
        Header::Line { line } => file.lines.iter().position(|shown| shown.line == line),
        Header::None => None,
    };
    Table::new("preview", file::preview(language), heads, rows.collect())
        .texts()
        .strong(strong)
}
