//! Opening a file of the organization and the choices about how the app reads it.

use std::fs::File;
use std::path::PathBuf;

use gpui::{ExternalPaths, FileDropEvent};
use guild_app::{FileView, Language};
use guild_data::{DateSource, Delimiter, Encoding, Format, Header, OtherFormat, ReadError, limits};
use guild_lab::files::workbook::compound;
use guild_lab::files::zip::zip;

use super::findings::focused;
use super::*;
use crate::file::Step;
use crate::scenes::SALES;
use crate::texts::faults;

const CHOOSE: &str = "Choose a file";
const OTHER: &str = "Choose another file";
const DROP: &str = "which you can also drop on this window";
/// What the page promises about the file.
const STAYS: &str = "The app only reads it, and the file stays on this computer.";
const ONE: &str = "drop only one";
/// A file of an old program, with a title above its names.
const OLD: &[u8] = b"Ventas\nA\xf1o;Zona;Ingresos\n2024;Baj\xedo;10\n2025;Norte;12\n";

const BEFORE_APPROVAL: &str = "No number leaves for this study before you approve it.";

/// The page of the file for the study that waits.
pub(super) fn file_page(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, cx) = example(Start::Usual, cx);
    shell.update(cx, |shell, cx| {
        shell.open(View::File(Example::undecided()), cx)
    });
    cx.run_until_parked();
    (shell, cx)
}

/// The file as the page has it.
pub(super) fn file(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<FileView> {
    let page = shell.read_with(cx, |shell, _| shell.forms.file.clone())?.1;
    page.read_with(cx, |page, _| page.file().cloned())
}

/// Goes to a step of the page of the file, as a press on the step does.
pub(super) fn at_step(shell: &Entity<Shell>, step: Step, cx: &mut VisualTestContext) {
    let page = shell.read_with(cx, |shell, _| shell.forms.file.clone());
    page.unwrap().1.update(cx, |page, cx| page.go(step, cx));
    cx.run_until_parked();
}

/// Goes to the step of the file and opens how the app reads it.
fn at_reading(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    at_step(shell, Step::File, cx);
    // A question about the reading has it open already.
    if !spoken(cx).contains("Names of the columns") {
        press("reading-fold", cx);
    }
}

/// The step that the person sees.
pub(super) fn step(shell: &Entity<Shell>, cx: &VisualTestContext) -> Step {
    let page = shell.read_with(cx, |shell, _| shell.forms.file.clone());
    page.unwrap().1.read_with(cx, |page, _| page.step())
}

/// Presses the button and answers the window of the system.
pub(super) fn choose(path: Option<PathBuf>, cx: &mut VisualTestContext) {
    press("choose-file", cx);
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| path.map(|path| vec![path]));
    cx.run_until_parked();
}

/// Drops files in the middle of the page.
pub(super) fn drop_files(paths: &[PathBuf], cx: &mut VisualTestContext) {
    let position = point(px(640.0), px(500.0));
    let paths = ExternalPaths(paths.iter().cloned().collect());
    cx.simulate_event(FileDropEvent::Entered { position, paths });
    cx.simulate_event(FileDropEvent::Submit { position });
    cx.run_until_parked();
}

/// A file on the disk with this content.
pub(super) fn written(folder: &Folder, name: &str, content: &[u8]) -> PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

fn sentence(reason: ReadError) -> String {
    faults::fault(Language::En, &Fault::File { reason })
        .in_sight()
        .to_string()
}

#[gpui::test]
fn a_person_chooses_a_file_and_sees_its_name_without_its_folder(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    let page = spoken(cx);
    assert!(page.contains(CHOOSE) && page.contains(DROP), "{page}");
    assert!(page.contains(STAYS) && !page.contains(OTHER), "{page}");
    // The person closes the window of the system without a file.
    choose(None, cx);
    assert!(file(&shell, cx).is_none());
    choose(Some(written(&folder, "sales.csv", OLD)), cx);
    // The file has no date, so the page opens at its columns.
    assert_eq!(step(&shell, cx), Step::Columns);
    at_step(&shell, Step::File, cx);
    // The app read the file without a question, so how it reads it is one closed row.
    let page = spoken(cx);
    assert!(
        page.contains("Semicolon · Names in line 2") && !page.contains("Letters"),
        "{page}"
    );
    press("reading-fold", cx);
    let page = spoken(cx);
    assert!(page.contains("sales.csv") && page.contains(OTHER), "{page}");
    assert!(!page.contains(DROP));
    let folder = folder.join("");
    let folder = folder.parent().and_then(|folder| folder.file_name());
    let folder = folder.and_then(|name| name.to_str()).unwrap();
    assert!(!page.contains(folder), "the page shows a path: {page}");
    for said in [
        "Letters",
        "Between the columns",
        "Names of the columns",
        "In line 2",
        "Zona",
    ] {
        assert!(page.contains(said), "no {said}: {page}");
    }
    assert!(!page.contains("\"Sheet\""));
}

#[gpui::test]
fn one_dropped_file_opens_and_more_than_one_do_not(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    let first = written(&folder, "first.csv", OLD);
    let second = written(&folder, "second.csv", OLD);
    drop_files(&[first.clone(), second.clone()], cx);
    assert!(file(&shell, cx).is_none());
    assert!(spoken(cx).contains(ONE));
    drop_files(&[second], cx);
    assert_eq!(file(&shell, cx).unwrap().name, "second.csv");
    assert!(!spoken(cx).contains(ONE));
    // The file that is open stays when the person drops too many.
    drop_files(&[first.clone(), first], cx);
    assert_eq!(file(&shell, cx).unwrap().name, "second.csv");
    assert!(spoken(cx).contains(ONE));
}

#[gpui::test]
fn a_file_dropped_on_another_page_does_nothing(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = example(Start::Usual, cx);
    drop_files(&[written(&folder, "sales.csv", OLD)], cx);
    assert_eq!(view_of(&shell, cx), View::Studies);
    shell.update(cx, |shell, cx| {
        shell.open(View::File(Example::undecided()), cx)
    });
    cx.run_until_parked();
    assert!(file(&shell, cx).is_none());
}

#[gpui::test]
fn each_file_that_the_app_cannot_read_has_its_sentence(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    let unsupported = |format| ReadError::Unsupported { format };
    let wide = "1,".repeat(limits::COLUMNS + 1);
    let files: [(&str, Vec<u8>, ReadError); 10] = [
        (
            "picture.png",
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x01\0".to_vec(),
            ReadError::NotATable,
        ),
        (
            "page.xls",
            b"\n<HTML><table>".to_vec(),
            unsupported(OtherFormat::WebPage),
        ),
        (
            "paper.pdf",
            b"%PDF-1.7\n".to_vec(),
            unsupported(OtherFormat::Pdf),
        ),
        (
            "binary.xlsb",
            zip(&[("xl/workbook.bin", b"1")]),
            unsupported(OtherFormat::BinaryExcel),
        ),
        (
            "other.ods",
            zip(&[("content.xml", b"1")]),
            unsupported(OtherFormat::OpenDocument),
        ),
        (
            "locked.xlsx",
            compound("EncryptedPackage", vec![1; 5000]),
            ReadError::Locked,
        ),
        (
            "broken.xlsx",
            b"PK\x03\x04 nothing more".to_vec(),
            ReadError::Damaged,
        ),
        (
            "quote.csv",
            b"name;sales\n\"Azul;5\nVerde;6\n".to_vec(),
            ReadError::OpenQuote { line: 2 },
        ),
        ("empty.csv", Vec::new(), ReadError::Empty),
        ("wide.csv", wide.into_bytes(), ReadError::TooLarge),
    ];
    for (name, content, reason) in files {
        choose(Some(written(&folder, name, &content)), cx);
        let expected = sentence(reason);
        let page = spoken(cx);
        assert!(
            page.contains(&expected),
            "{name} does not say {expected}: {page}"
        );
        assert!(file(&shell, cx).is_none(), "{name}");
    }
    // The app reads no file that is larger than its limit, whatever is in it.
    let large = folder.join("large.csv");
    let length = u64::try_from(limits::FILE).unwrap() + 1;
    File::create(&large).unwrap().set_len(length).unwrap();
    choose(Some(large), cx);
    assert!(spoken(cx).contains(&sentence(ReadError::TooLarge)));
    choose(Some(folder.join("gone.csv")), cx);
    let gone = faults::fault(Language::En, &Fault::FileAccess).in_sight();
    assert!(spoken(cx).contains(&*gone));
    // A file that the app reads takes the sentence away, and a wrong file after it leaves it open.
    choose(Some(written(&folder, "sales.csv", OLD)), cx);
    assert!(!spoken(cx).contains(&*gone));
    at_step(&shell, Step::File, cx);
    choose(Some(written(&folder, "paper.pdf", b"%PDF-1.7\n")), cx);
    assert_eq!(file(&shell, cx).unwrap().name, "sales.csv");
    assert!(spoken(cx).contains(&sentence(unsupported(OtherFormat::Pdf))));
}

#[gpui::test]
fn the_person_says_how_to_read_the_file_with_the_keyboard(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    choose(Some(written(&folder, "sales.csv", OLD)), cx);
    at_reading(&shell, cx);
    let format = |shell: &Entity<Shell>, cx: &VisualTestContext| {
        let file = file(shell, cx).unwrap();
        match file.format {
            Format::Text {
                encoding,
                delimiter,
            } => (encoding, delimiter, file.header),
            Format::Workbook { .. } => panic!("a text file became a workbook"),
        }
    };
    let names = Header::Line { line: 2 };
    assert_eq!(
        format(&shell, cx),
        (Encoding::Windows1252, Delimiter::Semicolon, names)
    );
    // The other western letters read every byte, so the file stays readable.
    go_to("Letters", cx);
    press_keys("enter down enter", cx);
    assert_eq!(
        format(&shell, cx),
        (Encoding::Cp850, Delimiter::Semicolon, names)
    );
    // These bytes are no Unicode text. The file stays as it was, with the reason.
    go_to("Letters", cx);
    press_keys("enter home enter", cx);
    assert_eq!(format(&shell, cx).0, Encoding::Cp850);
    assert!(spoken(cx).contains(&sentence(ReadError::WrongEncoding)));
    go_to("Between the columns", cx);
    press_keys("enter end enter", cx);
    assert_eq!(format(&shell, cx).1, Delimiter::Pipe);
    assert!(!spoken(cx).contains(&sentence(ReadError::WrongEncoding)));
    go_to("Names of the columns", cx);
    press_keys("enter end enter", cx);
    assert_eq!(format(&shell, cx).2, Header::None);
    go_to("Names of the columns", cx);
    press_keys("enter home enter", cx);
    assert_eq!(format(&shell, cx).2, Header::Line { line: 1 });
}

#[gpui::test]
fn a_question_about_the_reading_opens_how_the_app_reads_the_file(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    let short = "Fecha;Zona;Ingresos\n2025-01-02;Norte;10\n2025-01-03;Sur\n2025-01-04;Sur;7\n";
    choose(Some(written(&folder, "short.csv", short.as_bytes())), cx);
    let file = file(&shell, cx).unwrap();
    assert!(
        file.findings
            .iter()
            .any(|view| matches!(view.finding, guild_data::Finding::ShortRows { .. })),
        "{:?}",
        file.findings
    );
    assert_eq!(step(&shell, cx), Step::File);
    let page = spoken(cx);
    assert!(page.contains("Letters") && page.contains("Sur"), "{page}");
    // The person can close it.
    press("reading-fold", cx);
    assert!(!spoken(cx).contains("Letters"));
}

#[gpui::test]
fn a_workbook_asks_for_its_sheet(cx: &mut TestAppContext) {
    use guild_lab::files::workbook::{Value, xlsx};
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    let text = |text: &str| Value::Text(text.into());
    let rows = |place: &str| {
        vec![
            vec![text("Fecha"), text("Zona"), text("Ingresos")],
            vec![text("2025-01-02"), text(place), Value::Number(10.0)],
        ]
    };
    let book = xlsx(&[("Enero", rows("Norte")), ("Febrero", rows("Sur"))]);
    choose(Some(written(&folder, "book.xlsx", &book)), cx);
    let sheet =
        |shell: &Entity<Shell>, cx: &VisualTestContext| match file(shell, cx).unwrap().format {
            Format::Workbook { sheet, .. } => sheet,
            Format::Text { .. } => panic!("a workbook became a text file"),
        };
    assert_eq!(sheet(&shell, cx), "Enero");
    at_reading(&shell, cx);
    let page = spoken(cx);
    assert!(
        page.contains("\"Sheet\"") && page.contains("Norte"),
        "{page}"
    );
    assert!(!page.contains("Letters") && !page.contains("Between the columns"));
    go_to("Sheet", cx);
    press_keys("enter end enter", cx);
    assert_eq!(sheet(&shell, cx), "Febrero");
    assert!(spoken(cx).contains("Sur"));
}

#[gpui::test]
fn the_widest_table_shows_only_the_columns_in_the_window(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    let names: Vec<String> = (1..=limits::COLUMNS)
        .map(|number| format!("name{number}"))
        .collect();
    let values: Vec<String> = (1..=limits::COLUMNS)
        .map(|number| format!("{number}"))
        .collect();
    let content = format!("{}\n{}\n", names.join(","), values.join(","));
    choose(Some(written(&folder, "wide.csv", content.as_bytes())), cx);
    at_reading(&shell, cx);
    let last = format!("name{}", limits::COLUMNS);
    let page = spoken(cx);
    assert!(page.contains("name1\"") && !page.contains(&last), "{page}");
    let first_size = page.len();
    go_to("First lines of the file", cx);
    for _ in 0..limits::COLUMNS {
        cx.simulate_keystrokes("right");
    }
    frames(cx);
    let page = spoken(cx);
    assert!(page.contains(&last) && !page.contains("name1\""), "{page}");
    assert!(page.len() < first_size * 2, "the page draws every column");
}

#[gpui::test]
fn the_page_finds_the_file_again_after_the_person_comes_back(cx: &mut TestAppContext) {
    let (shell, cx) = file_page(cx);
    choose(Some(PathBuf::from(SALES)), cx);
    assert_eq!(file(&shell, cx).unwrap().name, SALES);
    press_keys("escape", cx);
    assert!(file(&shell, cx).is_none());
    shell.update(cx, |shell, cx| {
        shell.open(View::File(Example::undecided()), cx)
    });
    cx.run_until_parked();
    assert_eq!(file(&shell, cx).unwrap().name, SALES);
    assert!(spoken(cx).contains("Departamento"));
}

/// Whether the page shows the table of the first lines.
fn has_lines(cx: &mut VisualTestContext) -> bool {
    let tree: serde_json::Value = serde_json::from_str(&spoken(cx)).unwrap();
    let nodes = tree["nodes"].as_object().unwrap();
    let is_table = |node: &serde_json::Value| {
        node["aria"]["role"] == "Table" && node["aria"]["label"] == "First lines of the file"
    };
    nodes.values().any(is_table)
}

/// The columns of the table of the first lines that stand out, counted as the table counts them.
fn marked(file: &FileView, cx: &mut VisualTestContext) -> Vec<usize> {
    let columns = 1..=file.columns.len();
    columns
        .filter(|column| cx.debug_bounds(format!("marked-{column}").leak()).is_some())
        .collect()
}

#[gpui::test]
fn the_first_lines_stand_beside_the_steps_and_show_the_column_of_the_row_with_the_focus(
    cx: &mut TestAppContext,
) {
    let (shell, cx) = file_page(cx);
    cx.simulate_resize(size(px(1280.0), px(800.0)));
    choose(Some(PathBuf::from(SALES)), cx);
    at_step(&shell, Step::Columns, cx);
    let file = file(&shell, cx).unwrap();
    assert!(cx.debug_bounds("page-side").is_some());
    assert!(cx.debug_bounds("lines-fold").is_none());
    assert!(spoken(cx).contains("First lines of the file"));
    // No row has the focus, so no column stands out.
    assert_eq!(marked(&file, cx), [] as [usize; 0]);

    go_to("Date", cx);
    let Some(DateSource::Column { column, .. }) = &file.mapping.date else {
        panic!("the date of the invented file is one column");
    };
    let place = file.columns.iter().position(|view| view.column == *column);
    // The first column of the table counts the lines.
    assert_eq!(marked(&file, cx), [place.unwrap() + 1]);
}

#[gpui::test]
fn a_small_window_has_the_first_lines_behind_a_row_in_each_step(cx: &mut TestAppContext) {
    let (shell, cx) = file_page(cx);
    cx.simulate_resize(size(px(800.0), px(700.0)));
    choose(Some(PathBuf::from(SALES)), cx);
    for step in Step::ALL {
        at_step(&shell, step, cx);
        assert!(cx.debug_bounds("page-side").is_none());
        assert!(cx.debug_bounds("lines-fold").is_some(), "{step:?}");
        assert!(!has_lines(cx), "{step:?}");
    }
    press("lines-fold", cx);
    assert!(has_lines(cx));
    press("lines-fold", cx);
    assert!(!has_lines(cx));
}

#[gpui::test]
fn a_small_window_shows_the_first_lines_with_the_choices_about_the_reading(
    cx: &mut TestAppContext,
) {
    let (shell, cx) = file_page(cx);
    cx.simulate_resize(size(px(800.0), px(700.0)));
    choose(Some(PathBuf::from(SALES)), cx);
    at_reading(&shell, cx);
    assert!(has_lines(cx));
}

#[gpui::test]
fn a_step_opens_at_its_top_and_takes_the_focus_of_the_button(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    choose(Some(written(&folder, "sales.csv", OLD)), cx);
    at_step(&shell, Step::Columns, cx);
    let scroll = shell.read_with(cx, |shell, _| shell.route.scroll().clone());
    scroll.set_offset(point(px(0.0), px(-60.0)));
    press("next", cx);
    assert_eq!(step(&shell, cx), Step::Rows);
    assert_eq!(scroll.offset().y, px(0.0));
    assert_eq!(focused(cx), "Rows");
    press("step-before", cx);
    assert_eq!(focused(cx), "Columns");
}

#[gpui::test]
fn every_step_of_a_file_says_that_no_number_leaves_before_the_approval(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = file_page(cx);
    choose(Some(written(&folder, "sales.csv", OLD)), cx);
    for step in Step::ALL {
        at_step(&shell, step, cx);
        let page = spoken(cx);
        assert!(page.contains(BEFORE_APPROVAL), "{step:?}: {page}");
    }
}
