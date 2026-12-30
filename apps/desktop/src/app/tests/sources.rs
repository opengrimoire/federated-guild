//! The places of a file that have what a study asks for.

use std::path::PathBuf;

use guild_app::Answer;
use guild_data::{ColumnRef, Dash, DateOrder, DateSource, Mark, NumberSource, SegmentLink};

use super::file::{choose, drop_files, file, file_page, written};
use super::*;
use crate::scenes::SALES;

const FACTOR: &str = "Multiply by";
const NO_COLUMN: &str = "Choose a column";
/// A file whose names say nothing about the date.
const PLAIN: &str =
    "Uno;Dos;Importe;Giro\n2025;3;1.234;Comida\n2025;4;2.500;Comida\n2025;5;-;Ropa\n";
/// A file whose dates and numbers can be read in more than one way.
const UNCLEAR: &str =
    "Fecha;Importe;Giro\n03/04/25;1.234;Comida\n05/06/25;2.500;Comida\n07/08/25;-;Ropa\n";

fn column(name: &str) -> ColumnRef {
    ColumnRef {
        name: Some(name.to_owned()),
        number: 1,
    }
}

/// The page with the invented file of a shop.
pub(super) fn with_sales(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, cx) = file_page(cx);
    choose(Some(PathBuf::from(SALES)), cx);
    (shell, cx)
}

/// The page with a file that has this text.
pub(super) fn with_text<'a>(
    folder: &Folder,
    text: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let (shell, cx) = file_page(cx);
    choose(Some(written(folder, "tabla.csv", text.as_bytes())), cx);
    (shell, cx)
}

/// Where the numbers of a field come from.
fn number(shell: &Entity<Shell>, field: &str, cx: &VisualTestContext) -> Option<NumberSource> {
    let mapping = file(shell, cx)?.mapping;
    mapping.fields.get(field).map(|link| link.source.clone())
}

/// Sends an answer as a control of the page does.
fn answer(shell: &Entity<Shell>, answer: Answer, cx: &mut VisualTestContext) {
    let page = shell.read_with(cx, |shell, _| shell.forms.file.clone());
    let page = page.unwrap().1;
    page.update_in(cx, |page, window, cx| {
        page.answer(move |_| Some(answer), window, cx);
    });
    cx.run_until_parked();
}

/// Writes a text in the place of the text of the field with the focus.
fn write(text: &str, cx: &mut VisualTestContext) {
    press_keys("ctrl-a", cx);
    cx.simulate_input(text);
    cx.run_until_parked();
}

#[gpui::test]
fn each_thing_of_the_study_has_its_row_with_examples_of_the_file(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    let spoken = spoken(cx);
    for text in [
        "\"Group\"",
        "Gasto por cliente",
        "El ticket promedio del día, con impuestos",
        "MXN",
        "personas",
        "Tipo de tienda",
        // The file has two columns that can be the spend, so the person says which one.
        NO_COLUMN,
        "01/01/2025 · 02/01/2025",
        "Alimentos · Bebidas",
        FACTOR,
        // The question mark beside the factor says it.
        "For a column in thousands, write 1000.",
    ] {
        assert!(spoken.contains(text), "{text} in {spoken}");
    }
    assert_eq!(number(&shell, "spend", cx), None);
}

#[gpui::test]
fn a_person_chooses_the_column_of_a_field_with_the_keyboard(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    go_to("Gasto por cliente", cx);
    press_keys("enter down enter", cx);
    assert_eq!(
        number(&shell, "spend", cx),
        Some(NumberSource::column(column("Ticket promedio")))
    );
    let spoken = spoken(cx);
    assert!(spoken.contains("$161.37 · $162.74"), "{spoken}");
    assert!(!spoken.contains(NO_COLUMN), "{spoken}");
}

#[gpui::test]
fn only_a_sum_can_count_each_row_as_one(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    go_to("Clientes", cx);
    press_keys("enter end enter", cx);
    assert_eq!(number(&shell, "clients", cx), Some(NumberSource::Rows));
    // The spend is an average, so its last choice is a column.
    go_to("Gasto por cliente", cx);
    press_keys("enter end enter", cx);
    let spend = number(&shell, "spend", cx);
    assert!(
        matches!(spend, Some(NumberSource::Column { .. })),
        "{spend:?}"
    );
}

#[gpui::test]
fn a_factor_changes_the_unit_and_a_wrong_text_says_why(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    let factor = |cx: &VisualTestContext| match number(&shell, "clients", cx) {
        Some(NumberSource::Column { factor, .. }) => factor.to_string(),
        other => panic!("no column: {other:?}"),
    };
    assert_eq!(factor(cx), "1");
    // Only a window in front says that a control lost the focus.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    go_to(FACTOR, cx);
    write("1000", cx);
    assert_eq!(factor(cx), "1", "the page waits for the end of the number");
    press_keys("enter", cx);
    assert_eq!(factor(cx), "1000");

    write("0", cx);
    assert!(spoken(cx).contains("Write a positive number"));
    press_keys("enter", cx);
    assert_eq!(factor(cx), "1000");

    // Leaving the field also sends the number.
    write("2.50", cx);
    assert!(!spoken(cx).contains("Write a positive number"));
    press_keys("shift-tab", cx);
    assert_eq!(factor(cx), "2.5");
}

#[gpui::test]
fn the_date_can_have_a_column_for_each_part(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = with_text(&folder, PLAIN, cx);
    let date = |cx: &VisualTestContext| file(&shell, cx).unwrap().mapping.date;
    let before = date(cx);
    assert!(!matches!(before, Some(DateSource::Parts { .. })));

    go_to("Date", cx);
    press_keys("enter end enter", cx);
    let spoken_now = spoken(cx);
    for text in ["Year", "Month", "Day", "There is none"] {
        assert!(spoken_now.contains(text), "{text} in {spoken_now}");
    }
    go_to("Year", cx);
    press_keys("enter enter", cx);
    assert_eq!(date(cx), before, "a date needs its month");
    go_to("Month", cx);
    press_keys("enter down enter", cx);
    let parts = DateSource::Parts {
        year: column("Uno"),
        month: column("Dos"),
        day: None,
    };
    assert_eq!(date(cx), Some(parts));
    assert!(spoken(cx).contains("There is none"));

    // One column takes the place of the parts.
    go_to("Date", cx);
    press_keys("enter home enter", cx);
    assert!(matches!(date(cx), Some(DateSource::Column { .. })));
    assert!(!spoken(cx).contains("There is none"));
}

#[gpui::test]
fn the_person_changes_how_the_app_reads_a_date_and_a_number(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = with_text(&folder, UNCLEAR, cx);
    let order = Some(DateOrder::DayFirst);
    let source = DateSource::Column {
        column: column("Fecha"),
        order,
    };
    answer(
        &shell,
        Answer::Date {
            source: Some(source),
        },
        cx,
    );
    go_to("Order of the date", cx);
    // A year with two digits can stand first.
    press_keys("enter end enter", cx);
    let date = file(&shell, cx).unwrap().mapping.date;
    assert!(
        matches!(
            date,
            Some(DateSource::Column {
                order: Some(DateOrder::YearFirst),
                ..
            })
        ),
        "{date:?}"
    );

    let NumberSource::Column { factor, .. } = NumberSource::column(column("Importe")) else {
        unreachable!()
    };
    let source = NumberSource::Column {
        column: column("Importe"),
        mark: Some(Mark::Point),
        factor: factor.clone(),
        dash: Some(Dash::Zero),
    };
    answer(
        &shell,
        Answer::Field {
            field: "spend".to_owned(),
            source: Some(source),
        },
        cx,
    );
    go_to("Decimals after", cx);
    press_keys("enter end enter", cx);
    go_to("A cell with only a dash", cx);
    press_keys("enter end enter", cx);
    let read = NumberSource::Column {
        column: column("Importe"),
        mark: Some(Mark::Comma),
        factor,
        dash: Some(Dash::Missing),
    };
    assert_eq!(number(&shell, "spend", cx), Some(read));
}

#[gpui::test]
fn every_row_can_have_the_same_category(cx: &mut TestAppContext) {
    let (shell, cx) = with_sales(cx);
    go_to("Tipo de tienda", cx);
    press_keys("enter end enter", cx);
    let kind = file(&shell, cx).unwrap().mapping.segments.remove("kind");
    let level = "jewels".to_owned();
    assert_eq!(kind, Some(SegmentLink::Constant { level }));
    assert!(!spoken(cx).contains("Alimentos · Bebidas"));
}

#[gpui::test]
fn columns_with_the_same_name_or_without_one_say_their_number(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let text = "Ventas;Ventas;;Giro\n10;20;30;Comida\n11;21;31;Ropa\n";
    let (_, cx) = with_text(&folder, text, cx);
    go_to("Gasto por cliente", cx);
    press_keys("enter", cx);
    let spoken = spoken(cx);
    for name in ["Ventas (1)", "Ventas (2)", "Column 3", "Giro"] {
        assert!(spoken.contains(name), "{name} in {spoken}");
    }
}

#[gpui::test]
fn attack_a_factor_written_for_one_file_is_not_sent_for_the_next_file(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = with_sales(cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    go_to(FACTOR, cx);
    write("1000", cx);

    // The person drops another file while the number waits in its field.
    let other = "Fecha;Gasto por cliente;Clientes;Giro\n2025-01-05;120.50;30;Comida\n";
    drop_files(&[written(&folder, "otra.csv", other.as_bytes())], cx);
    // The last thing that the person did was a key, and the file opens all the same.
    assert_eq!(file(&shell, cx).unwrap().name, "otra.csv");
    // Leaving a field sends its number.
    press_keys("shift-tab", cx);
    for field in ["spend", "clients"] {
        match number(&shell, field, cx) {
            Some(NumberSource::Column { factor, .. }) => assert_eq!(factor.to_string(), "1"),
            other => panic!("no column: {other:?}"),
        }
    }
}
