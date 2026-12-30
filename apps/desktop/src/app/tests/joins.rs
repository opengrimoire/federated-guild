//! The list that joins the texts of a column of the file with what they are in the study.

use std::collections::BTreeMap;
use std::path::PathBuf;

use guild_app::{Answer, FileView, Language};
use guild_data::{Filter, Finding, Keep, SegmentLink};
use serde_json::Value;

use super::file::{at_step, choose, file, file_page};
use super::findings::{answer, focused, has, inside, table, tree};
use super::sources::{with_sales, with_text};
use super::*;
use crate::file::Step;
use crate::scenes::SHOP;
use crate::texts::file as texts;

const KIND: &str = "Tipo de tienda";
const ROWS: &str = "Rows of your file";
const MORE: &str = "Show more";
const LEAVE: &str = "Leave out the ones without an answer";
/// The names of the columns for everything that the study asks for.
const NAMES: &str = "Fecha;Gasto por cliente;Clientes;Tipo de tienda";
/// More texts than the core names at once, and more than the page shows at once.
const MANY: usize = 130;
/// More different texts than the core takes for one column.
const TOO_MANY: usize = 2_001;

/// What the texts of the column of the categories are in the study.
fn kinds(file: &FileView) -> Vec<(String, Option<String>)> {
    match file.mapping.segments.get("kind") {
        Some(SegmentLink::Column { texts, .. }) => texts.clone().into_iter().collect(),
        other => panic!("no column in {other:?}"),
    }
}

fn is_new_text(finding: &Finding) -> bool {
    matches!(
        finding,
        Finding::UnknownTexts { .. } | Finding::UnknownFilterTexts { .. }
    )
}

/// The texts of the file that have a line on the page.
fn lines(tree: &Value, start: &str) -> usize {
    let nodes = tree["nodes"].as_object().unwrap();
    let is_line = |node: &&Value| {
        let label = node["aria"]["label"].as_str().unwrap_or_default();
        node["aria"]["role"] == "RowHeader" && label.starts_with(start)
    };
    nodes.values().filter(is_line).count()
}

/// A file in which each row has another text in the column of the categories.
fn many() -> String {
    let rows = (1..=MANY).map(|row| format!("2025-01-05;120.50;30;Giro {row:03}"));
    table(
        NAMES,
        &rows
            .collect::<Vec<_>>()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    )
}

#[gpui::test]
fn the_person_says_what_a_text_of_the_file_is_in_the_study(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    let part = inside(&tree(cx), KIND);
    for said in [
        "In your file",
        "Rows",
        "In the study",
        "Alimentos",
        "Bebidas",
        "48",
        "Choose",
    ] {
        assert!(part.contains(said), "{said} in {part}");
    }
    let before = file(&shell, cx).unwrap();
    assert!(has(&before, is_new_text));

    // The second category of the study.
    go_to("Bebidas", cx);
    press_keys("enter down enter", cx);
    let now = file(&shell, cx).unwrap();
    assert!(kinds(&now).contains(&("Bebidas".to_owned(), Some("crafts".to_owned()))));
    assert!(!has(&now, is_new_text));
    // The line stays, so the person can change the answer.
    assert_eq!(focused(cx), "Bebidas");
    assert!(inside(&tree(cx), KIND).contains("48"));

    press_keys("enter end enter", cx);
    let now = file(&shell, cx).unwrap();
    assert!(kinds(&now).contains(&("Bebidas".to_owned(), None)));
    assert_eq!(kinds(&now).len(), 2);
}

#[gpui::test]
fn a_list_without_a_new_text_is_closed_until_the_person_opens_it(cx: &mut TestAppContext) {
    let (shell, cx) = file_page(cx);
    choose(Some(PathBuf::from(SHOP)), cx);
    at_step(&shell, Step::Columns, cx);
    let part = inside(&tree(cx), KIND);
    assert!(part.contains(texts::texts_of(Language::En)), "{part}");
    assert!(!part.contains("In your file"), "{part}");

    press("texts-fold", cx);
    let part = inside(&tree(cx), KIND);
    for said in ["In your file", "In the study"] {
        assert!(part.contains(said), "{said} in {part}");
    }
    press("texts-fold", cx);
    assert!(!inside(&tree(cx), KIND).contains("In your file"));
}

#[gpui::test]
fn the_same_category_for_every_row_needs_no_list(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    go_to(KIND, cx);
    press_keys("enter end enter", cx);
    let now = file(&shell, cx).unwrap();
    assert!(matches!(
        now.mapping.segments.get("kind"),
        Some(SegmentLink::Constant { .. })
    ));
    assert!(!inside(&tree(cx), KIND).contains("In your file"));
}

#[gpui::test]
fn the_person_says_which_texts_of_a_column_leave_out_their_rows(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let names = format!("{NAMES};Estado");
    let rows = [
        "2025-01-05;120.50;30;Alimentos;Pagada",
        "2025-01-06;99.00;21;Ropa;Cancelada",
        "2025-01-07;80.00;11;Ropa;Pagada",
    ];
    let (shell, cx) = with_text(&folder, &table(&names, &rows), cx);
    answer(texts::choose_rows(Language::En), cx);
    let part = inside(&tree(cx), ROWS);
    for said in ["Pagada", "Cancelada", LEAVE] {
        assert!(part.contains(said), "{said} in {part}");
    }
    let kept = |shell: &Entity<Shell>, cx: &VisualTestContext| {
        let filters = file(shell, cx).unwrap().mapping.filters;
        filters[0].texts.clone().into_iter().collect::<Vec<_>>()
    };

    go_to("Pagada", cx);
    press_keys("enter enter", cx);
    assert_eq!(kept(&shell, cx), [("Pagada".to_owned(), Keep::Keep)]);
    // One text is left, so the button for all of them has no use.
    assert!(!spoken(cx).contains(LEAVE));

    go_to("Cancelada", cx);
    press_keys("enter end enter", cx);
    let now = file(&shell, cx).unwrap();
    assert_eq!(kept(&shell, cx).len(), 2);
    assert!(kept(&shell, cx).contains(&("Cancelada".to_owned(), Keep::LeaveOut)));
    assert_eq!((now.report.filtered, now.report.used), (1, 2));
    assert!(!has(&now, is_new_text));

    // After the person comes back, no text needs an answer, so the list is behind its row.
    press_keys("escape", cx);
    shell.update(cx, |shell, cx| {
        shell.open(View::File(Example::undecided()), cx)
    });
    cx.run_until_parked();
    at_step(&shell, Step::Rows, cx);
    let part = inside(&tree(cx), ROWS);
    assert!(part.contains("Estado"), "{part}");
    assert!(!part.contains("Cancelada"), "{part}");
    press("filter-fold", cx);
    let part = inside(&tree(cx), ROWS);
    for said in ["Cancelada", "Use all rows of “Estado”"] {
        assert!(part.contains(said), "{said} in {part}");
    }
    answer("Use all rows of “Estado”", cx);
    assert!(file(&shell, cx).unwrap().mapping.filters.is_empty());
}

#[gpui::test]
fn one_button_leaves_out_every_text_without_an_answer(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let names = format!("{NAMES};Estado");
    let rows = [
        "2025-01-05;120.50;30;Alimentos;Pagada",
        "2025-01-06;99.00;21;Ropa;Cancelada",
    ];
    let (shell, cx) = with_text(&folder, &table(&names, &rows), cx);
    answer(texts::choose_rows(Language::En), cx);
    answer(LEAVE, cx);
    let now = file(&shell, cx).unwrap();
    let texts: Vec<_> = now.mapping.filters[0].texts.values().collect();
    assert_eq!(texts, [&Keep::LeaveOut, &Keep::LeaveOut]);
    // The button is gone, and the focus stays in its part.
    assert_eq!(focused(cx), ROWS);
    assert!(!spoken(cx).contains(LEAVE));
}

#[gpui::test]
fn a_column_with_many_texts_shows_some_of_them_and_more_when_the_person_asks(
    cx: &mut TestAppContext,
) {
    let folder = Folder::new();
    let (shell, cx) = with_text(&folder, &many(), cx);
    let before = file(&shell, cx).unwrap();
    assert!(kinds(&before).is_empty(), "{:?}", before.mapping.segments);
    assert_eq!(lines(&tree(cx), "Giro "), 15);

    go_to("Giro 015", cx);
    answer(MORE, cx);
    assert_eq!(lines(&tree(cx), "Giro "), 30);
    // The focus is on the first new line, so the next control is its choice.
    press_keys("tab", cx);
    assert_eq!(focused(cx), "Giro 016");

    for last in ["Giro 030", "Giro 045"] {
        go_to(last, cx);
        answer(MORE, cx);
    }
    // The core names only the first texts of many.
    assert_eq!(lines(&tree(cx), "Giro "), 50);
    assert!(!inside(&tree(cx), KIND).contains(MORE));
}

#[gpui::test]
fn one_button_leaves_out_also_the_texts_that_the_core_did_not_name_yet(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = with_text(&folder, &many(), cx);
    go_to("Giro 015", cx);
    go_to(LEAVE, cx);
    press_keys("enter", cx);
    let now = file(&shell, cx).unwrap();
    assert_eq!(kinds(&now).len(), MANY);
    assert!(kinds(&now).iter().all(|(_, level)| level.is_none()));
    assert!(!has(&now, is_new_text));
    assert_eq!(focused(cx), KIND);
    // The page still shows as many lines as before.
    assert_eq!(lines(&tree(cx), "Giro "), 15);
    assert!(inside(&tree(cx), KIND).contains(MORE));
}

#[gpui::test]
fn a_column_with_too_many_texts_shows_the_way_to_take_it_back(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let names = format!("{NAMES};Folio");
    let rows = (0..TOO_MANY).map(|row| format!("2025-01-05;120.50;{row};Alimentos;F{row}"));
    let rows: Vec<String> = rows.collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let (shell, cx) = with_text(&folder, &table(&names, &rows), cx);
    let columns = file(&shell, cx).unwrap().columns;
    let mut columns = columns.into_iter().map(|view| view.column);
    let column = columns.find(|column| column.name.as_deref() == Some("Folio"));
    let filter = Filter {
        column: column.unwrap(),
        texts: BTreeMap::new(),
    };
    let page = shell.read_with(cx, |shell, _| shell.forms.file.clone());
    page.unwrap().1.update_in(cx, |page, window, cx| {
        let filters = vec![filter];
        page.answer(move |_| Some(Answer::Filters { filters }), window, cx);
    });
    cx.run_until_parked();
    at_step(&shell, Step::Rows, cx);
    assert!(has(&file(&shell, cx).unwrap(), |finding| matches!(
        finding,
        Finding::TooManyTexts { .. }
    )));
    // Nobody has to open a row to find it.
    answer("Use all rows of “Folio”", cx);
    assert!(file(&shell, cx).unwrap().mapping.filters.is_empty());
}
