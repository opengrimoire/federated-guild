//! What the app found in a file, where the page says it, and what the person answers.

use guild_app::{Answer, FileView, Language};
use guild_data::{DateOrder, DateSource, Finding, Keep, Mark, NumberSource};
use serde_json::Value;

use super::file::{at_step, file, step};
use super::sources::{with_sales, with_text};
use super::*;
use crate::file::Step;
use crate::scenes::SALES;
use crate::texts::file as texts;
use crate::texts::findings::finding as sentence;
use crate::work::Chosen;

const SPEND: &str = "Gasto por cliente";
const KIND: &str = "Tipo de tienda";
const ROWS: &str = "Rows of your file";
const CONFIRM: &str = "That is right";
const NEXT: &str = "Check what leaves and decide";
const CONFIRMED: &str = "You said that it is right";
/// The names of the columns for everything that the study asks for.
const NAMES: &str = "Fecha;Gasto por cliente;Clientes;Giro";
/// Two days of sales. The file has nothing for the rest of the year.
const TWO_DAYS: [&str; 2] = ["2025-01-05;120.50;30;Comida", "2025-01-06;99.00;21;Ropa"];

pub(super) fn table(names: &str, rows: &[&str]) -> String {
    format!("{names}\n{}\n", rows.join("\n"))
}

pub(super) fn tree(cx: &mut VisualTestContext) -> Value {
    serde_json::from_str(&spoken(cx)).unwrap()
}

/// Everything that a screen reader says inside the part with this name.
pub(super) fn inside(tree: &Value, part: &str) -> String {
    let nodes = tree["nodes"].as_object().unwrap();
    let is_part = |node: &&Value| node["aria"]["role"] == "Group" && node["aria"]["label"] == part;
    let found = nodes.values().find(is_part);
    let mut waiting = vec![found.unwrap_or_else(|| panic!("no part {part}"))];
    let mut said = Vec::new();
    while let Some(node) = waiting.pop() {
        said.extend(node["aria"]["label"].as_str());
        said.extend(node["aria"]["value"].as_str());
        let children = node["children"].as_array().into_iter().flatten();
        // The last one of the list is the next one.
        let children = children.rev();
        waiting.extend(children.map(|child| &nodes[child.as_str().unwrap()]));
    }
    said.join("\n")
}

/// The name of what has the focus.
pub(super) fn focused(cx: &mut VisualTestContext) -> String {
    let tree = tree(cx);
    let focus = tree["gpui_focus"].as_str().unwrap_or_default();
    let name = tree["nodes"][focus]["aria"]["label"].as_str();
    name.unwrap_or_default().to_owned()
}

/// Goes to a button with the keyboard and presses it.
pub(super) fn answer(name: &str, cx: &mut VisualTestContext) {
    go_to(name, cx);
    press_keys("enter", cx);
}

/// The sentence of a finding of the file.
fn said(file: &FileView, is_it: impl Fn(&Finding) -> bool) -> String {
    let found = file.findings.iter().find(|view| is_it(&view.finding));
    let found = found.unwrap_or_else(|| panic!("not in {:?}", file.findings));
    let study = Example::asked();
    sentence(Language::En, &found.finding, &study, &file.columns)
}

pub(super) fn has(file: &FileView, is_it: impl Fn(&Finding) -> bool) -> bool {
    file.findings.iter().any(|view| is_it(&view.finding))
}

fn spend(file: &FileView) -> Option<(Option<Mark>, Option<guild_data::Dash>)> {
    match &file.mapping.fields.get("spend")?.source {
        NumberSource::Column { mark, dash, .. } => Some((*mark, *dash)),
        NumberSource::Rows => None,
    }
}

#[gpui::test]
fn a_finding_stands_in_the_part_of_the_page_that_it_is_about(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    let file = file(&shell, cx).unwrap();
    let columns = tree(cx);
    at_step(&shell, Step::Rows, cx);
    let rows = tree(cx);
    let no_column = said(&file, |finding| matches!(finding, Finding::NoSource { .. }));
    let new_text = said(&file, |finding| {
        matches!(finding, Finding::UnknownTexts { .. })
    });
    let totals = said(&file, |finding| matches!(finding, Finding::Totals { .. }));
    let parts = [
        (&columns, SPEND, &no_column),
        (&columns, KIND, &new_text),
        (&rows, ROWS, &totals),
    ];
    for (tree, part, sentence) in parts {
        let part = inside(tree, part);
        assert!(part.contains(sentence.as_str()), "{sentence} in {part}");
    }
    // A finding is in one part only.
    assert!(!inside(&rows, ROWS).contains(&no_column));
    assert!(!inside(&columns, SPEND).contains(&totals));
    assert!(spoken(cx).contains("The app needs 2 answers, the first one in “Columns”"));
}

#[gpui::test]
fn the_answer_to_a_finding_changes_how_the_app_reads_the_file(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let rows = ["03/04/25;1.234;30;Comida", "05/06/25;-;21;Ropa"];
    let (shell, cx) = with_text(&folder, &table(NAMES, &rows), cx);
    assert!(spoken(cx).contains("The app needs 3 answers about your file"));

    answer(texts::orders(Language::En, DateOrder::MonthFirst), cx);
    let now = file(&shell, cx).unwrap();
    let order = match now.mapping.date {
        Some(DateSource::Column { order, .. }) => order,
        _ => None,
    };
    assert_eq!(order, Some(DateOrder::MonthFirst));
    assert!(!has(&now, |finding| matches!(
        finding,
        Finding::UnclearDates { .. }
    )));
    // The button is not there now. The focus stays in the part of the page of the finding.
    assert_eq!(focused(cx), "Date");

    answer(texts::marks(Language::En, Mark::Comma), cx);
    answer(texts::zero(Language::En), cx);
    let now = file(&shell, cx).unwrap();
    assert_eq!(
        spend(&now),
        Some((Some(Mark::Comma), Some(guild_data::Dash::Zero)))
    );
    assert_eq!(focused(cx), SPEND);
    assert!(!has(&now, |finding| {
        matches!(
            finding,
            Finding::UnclearNumbers { .. } | Finding::Dashes { .. }
        )
    }));
    assert!(!spoken(cx).contains("The app needs 3 answers about your file"));
}

#[gpui::test]
fn the_person_says_that_a_finding_is_right_and_goes_on(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = with_text(&folder, &table(NAMES, &TWO_DAYS), cx);
    assert!(spoken(cx).contains("The app needs 2 answers about your file"));
    assert!(!file(&shell, cx).unwrap().is_ready);

    answer(CONFIRM, cx);
    let now = file(&shell, cx).unwrap();
    let confirmed = now.findings.iter().filter(|view| view.is_confirmed);
    assert_eq!(confirmed.count(), 1);
    let spoken_now = spoken(cx);
    assert!(spoken_now.contains(CONFIRMED));
    assert!(spoken_now.contains("The app needs 1 answer about your file"));
    assert_eq!(focused(cx), ROWS);

    // The file is not ready, so the button to go on is dim, and the line of the bar leads to what is open.
    press("next", cx);
    assert_eq!(view_of(&shell, cx), View::File(Example::undecided()));
    answer("The app needs 1 answer about your file", cx);
    assert_eq!(view_of(&shell, cx), View::File(Example::undecided()));

    answer(CONFIRM, cx);
    assert!(file(&shell, cx).unwrap().is_ready);
    assert!(!spoken(cx).contains("is missing"));
    answer(NEXT, cx);
    assert_eq!(view_of(&shell, cx), View::Study(Example::undecided()));
}

#[gpui::test]
fn a_person_goes_through_the_steps_of_a_file_with_the_keyboard_only(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = with_text(&folder, &table(NAMES, &TWO_DAYS), cx);
    // The only open questions are about the rows.
    assert_eq!(step(&shell, cx), Step::Rows);
    // Each step of the strip is a button.
    answer("File", cx);
    assert_eq!(step(&shell, cx), Step::File);
    answer("Next: columns", cx);
    assert_eq!(step(&shell, cx), Step::Columns);
    answer("Back to the file", cx);
    assert_eq!(step(&shell, cx), Step::File);
    answer("Next: columns", cx);
    answer("Next: rows", cx);
    assert_eq!(step(&shell, cx), Step::Rows);
    // The button to go on is dim while an answer is missing, so the keyboard does not stop at it.
    let stops = (0..40).map(|_| {
        press_keys("tab", cx);
        focused(cx)
    });
    let stops: Vec<String> = stops.collect();
    assert!(!stops.iter().any(|name| name == NEXT), "{stops:?}");
    assert!(stops.iter().any(|name| name == "Back to the columns"));
    // The line of the bar leads from another step to the first open question.
    answer("Columns", cx);
    answer("The app needs 2 answers, the first one in “Rows”", cx);
    assert_eq!(step(&shell, cx), Step::Rows);
    let open = file(&shell, cx).unwrap();
    let first = open.findings.iter().find(|view| !view.is_confirmed);
    let first = sentence(
        Language::En,
        &first.unwrap().finding,
        &Example::asked(),
        &open.columns,
    );
    assert_eq!(focused(cx), first);
    answer(CONFIRM, cx);
    answer(CONFIRM, cx);
    assert!(spoken(cx).contains("The app has every answer that it needs"));
    answer(NEXT, cx);
    assert_eq!(view_of(&shell, cx), View::Study(Example::undecided()));
}

#[gpui::test]
fn the_line_of_the_bar_leads_to_the_first_open_finding_in_whichever_step(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    let file = file(&shell, cx).unwrap();
    // The person looks at another step than the one of the finding.
    at_step(&shell, Step::File, cx);
    answer("The app needs 2 answers, the first one in “Columns”", cx);
    assert_eq!(step(&shell, cx), Step::Columns);
    // The field is above the categories on the page.
    let first = said(&file, |finding| matches!(finding, Finding::NoSource { .. }));
    assert_eq!(focused(cx), first);
    assert_eq!(view_of(&shell, cx), View::File(Example::undecided()));
    // The next key goes on from the finding.
    press_keys("tab", cx);
    assert_ne!(focused(cx), first);
}

#[gpui::test]
fn the_button_to_go_on_waits_for_the_answers_that_the_app_still_sends(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = with_text(&folder, &table(NAMES, &TWO_DAYS), cx);
    let page = shell.read_with(cx, |shell, _| shell.forms.file.clone());
    let page = page.unwrap().1;
    let open = file(&shell, cx).unwrap().findings;
    page.update_in(cx, |page, window, cx| {
        for view in open {
            let finding = view.finding;
            page.answer(move |_| Some(Answer::Confirm { finding }), window, cx);
        }
        page.next(cx);
    });
    // The file was not ready at the press.
    assert_eq!(view_of(&shell, cx), View::File(Example::undecided()));
    cx.run_until_parked();
    assert_eq!(view_of(&shell, cx), View::Study(Example::undecided()));
}

#[gpui::test]
fn the_button_to_go_on_does_not_leave_with_a_file_that_nobody_saw(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = with_text(&folder, &table(NAMES, &TWO_DAYS), cx);
    answer(CONFIRM, cx);
    answer(CONFIRM, cx);
    assert!(file(&shell, cx).unwrap().is_ready);
    let page = shell.read_with(cx, |shell, _| shell.forms.file.clone());
    let page = page.unwrap().1;
    page.update_in(cx, |page, window, cx| {
        // The page still shows the file before, and that one is ready.
        page.open(&Chosen::example(SALES), window, cx);
        page.next(cx);
    });
    cx.run_until_parked();
    assert!(!file(&shell, cx).unwrap().is_ready);
    assert_eq!(view_of(&shell, cx), View::File(Example::undecided()));
}

#[gpui::test]
fn the_person_says_what_to_do_with_equal_rows_and_can_change_it(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let rows = [TWO_DAYS[0], TWO_DAYS[1], TWO_DAYS[1]];
    let (shell, cx) = with_text(&folder, &table(NAMES, &rows), cx);
    let before = file(&shell, cx).unwrap();
    let equal = said(&before, |finding| {
        matches!(finding, Finding::EqualRows { .. })
    });
    assert!(inside(&tree(cx), ROWS).contains(&equal));
    assert!(!spoken(cx).contains(texts::chosen_equal(Language::En)));

    answer(texts::keep(Language::En), cx);
    let now = file(&shell, cx).unwrap();
    assert_eq!(now.mapping.equal_rows, Some(Keep::Keep));
    assert_eq!((now.report.equal, now.report.used), (0, 3));
    assert!(!inside(&tree(cx), ROWS).contains(&equal));

    // The choice stays on the page, so the person can take it back.
    go_to(texts::chosen_equal(Language::En), cx);
    press_keys("enter down enter", cx);
    let now = file(&shell, cx).unwrap();
    assert_eq!(now.mapping.equal_rows, Some(Keep::LeaveOut));
    assert_eq!((now.report.equal, now.report.used), (1, 2));
    let part = inside(&tree(cx), ROWS);
    for text in [
        texts::rows_in_file(Language::En),
        texts::equal(Language::En),
        texts::used(Language::En),
    ] {
        assert!(part.contains(text), "{text} in {part}");
    }
    assert!(!part.contains(texts::totals(Language::En)));
}

#[gpui::test]
fn the_person_leaves_out_rows_by_a_column_and_takes_that_back(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let names = format!("{NAMES};Estado");
    let rows = [
        "2025-01-05;120.50;30;Comida;Pagada",
        "2025-01-06;99.00;21;Ropa;Cancelada",
        "2025-01-07;80.00;11;Ropa;Pagada",
    ];
    let (shell, cx) = with_text(&folder, &table(&names, &rows), cx);
    let filters = |shell: &Entity<Shell>, cx: &VisualTestContext| {
        let filters = file(shell, cx).unwrap().mapping.filters;
        let names = filters.into_iter().map(|filter| filter.column.name);
        names.flatten().collect::<Vec<_>>()
    };
    let remove = texts::remove_filter(Language::En, "Estado");
    assert!(!spoken(cx).contains(&remove));

    // The app saw a column that can say which sales did not happen. Its two answers say what happens to the rows.
    let part = inside(&tree(cx), ROWS);
    assert!(part.contains(texts::keep(Language::En)), "{part}");
    answer(texts::choose_rows(Language::En), cx);
    assert_eq!(filters(&shell, cx), ["Estado"]);
    assert_eq!(focused(cx), ROWS);

    answer(&remove, cx);
    assert!(filters(&shell, cx).is_empty());
    assert_eq!(focused(cx), ROWS);

    // The person can also choose a column that the app did not see.
    go_to(texts::filter(Language::En), cx);
    press_keys("enter down enter", cx);
    assert_eq!(filters(&shell, cx), ["Gasto por cliente"]);
    go_to(texts::filter(Language::En), cx);
    press_keys("enter end enter", cx);
    assert_eq!(filters(&shell, cx), ["Gasto por cliente", "Estado"]);
}
