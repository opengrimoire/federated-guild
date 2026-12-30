//! Texts of the page that connects a file with a study. The findings have their own topic.

use guild_app::ColumnView;
use guild_data::{ColumnRef, DateOrder, Delimiter, Encoding, Mark};

use super::{Language, texts};
use crate::file::Step;
use crate::format::count;

texts! {
    title: title "Connect a file", "Conectar un archivo";
    open: button "Choose a file", "Elegir un archivo";
    other: button "Choose another file", "Elegir otro archivo";
    kinds: line
        "An Excel file (.xlsx) or a CSV file, which you can also drop on this window.",
        "Un archivo de Excel (.xlsx) o un CSV, que también puedes soltar en esta ventana.";
    stays: line
        "The app only reads it, and the file stays on this computer.",
        "La aplicación solo lo lee, y el archivo se queda en esta computadora.";
    before_approval: line
        "No number leaves for this study before you approve it.",
        "Ningún número sale para este estudio antes de que lo apruebes.";
    one_file: line
        "The app connects one file at a time, so drop only one.",
        "La aplicación conecta un archivo a la vez, así que suelta solo uno.";
    no_dialog: line
        "The window for files did not open; on Linux it comes from the package xdg-desktop-portal.",
        "La ventana para archivos no se abrió; en Linux viene del paquete xdg-desktop-portal.";
    reading: title "How the app reads it", "Cómo lo lee la aplicación";
    encoding: label "Letters", "Letras";
    encodings[Encoding]: label {
        Utf8: "Unicode (UTF-8)", "Unicode (UTF-8)";
        Utf16Le: "Unicode (UTF-16)", "Unicode (UTF-16)";
        Utf16Be: "Unicode (UTF-16, other order)", "Unicode (UTF-16, otro orden)";
        Windows1252: "Windows, western Europe", "Windows, Europa occidental";
        Cp850: "MS-DOS, western Europe", "MS-DOS, Europa occidental";
    }
    delimiter: label "Between the columns", "Entre las columnas";
    delimiters[Delimiter]: label {
        Tab: "Tab", "Tabulador";
        Semicolon: "Semicolon", "Punto y coma";
        Pipe: "Vertical bar", "Barra vertical";
        Comma: "Comma", "Coma";
    }
    sheet: label "Sheet", "Hoja";
    header: label "Names of the columns", "Nombres de las columnas";
    header_line(line): label "In line {line}", "En la línea {line}";
    names_in(line): label "Names in line {line}", "Nombres en la línea {line}";
    no_header: label "The file has none", "El archivo no tiene";
    reading_now(what, text): given "{what} · {text}", "{what} · {text}";
    no_names: label "No names of columns", "Sin nombres de columnas";
    preview: label "First lines of the file", "Primeras líneas del archivo";
    line: label "Line", "Línea";
    unnamed(number): label "Column {number}", "Columna {number}";
    repeated(name, number): given "{name} ({number})", "{name} ({number})";
    choose_column: label "Choose a column", "Elige una columna";
    date: label "Date", "Fecha";
    parts: label "Year and month in separate columns", "Año y mes en columnas separadas";
    year: label "Year", "Año";
    month: label "Month", "Mes";
    day: label "Day", "Día";
    no_day: label "There is none", "No hay";
    count_rows: label "Each row counts as one", "Cada fila cuenta como uno";
    all_rows(option): title "All rows: {option}", "Todas las filas: {option}";
    factor: label "Multiply by", "Multiplicar por";
    factor_note: help
        "Only when the column has another unit than the study. For a column in thousands, write 1000.",
        "Solo si la columna tiene otra unidad que el estudio. Si la columna está en miles, escribe 1000.";
    factor_error: line
        "Write a positive number, with a point for the decimals.",
        "Escribe un número positivo, con punto para los decimales.";
    orders[DateOrder]: button {
        DayFirst: "Day, month, year", "Día, mes, año";
        MonthFirst: "Month, day, year", "Mes, día, año";
        YearFirst: "Year, month, day", "Año, mes, día";
    }

    texts_of: label "What each text is in the study", "Qué es cada texto en el estudio";
    in_file: label "In your file", "En tu archivo";
    text_rows: label "Rows", "Filas";
    in_study: label "In the study", "En el estudio";
    choose: label "Choose", "Elige";
    empty: label "(empty)", "(vacío)";
    leave_text_out: label "Leave out", "Dejar fuera";
    keep_text: label "Use", "Usar";
    leave_others: title
        "Leave out the ones without an answer",
        "Dejar fuera los que no tienen respuesta";
    more: button "Show more", "Mostrar más";

    rows: title "Rows of your file", "Filas de tu archivo";
    rows_in_file: label "Rows in the file", "Filas en el archivo";
    totals: label "Totals, left out", "Totales, fuera";
    equal: label "Repeated, left out", "Repetidas, fuera";
    without_date: label "Without a date", "Sin fecha";
    filtered: label "Left out by you", "Las que dejaste fuera";
    other_categories: label "Of other categories", "De otras categorías";
    other_periods: label "Of other months", "De otros meses";
    used: label "Rows used", "Filas usadas";
    filter: label "Leave out rows by a column", "Dejar fuera filas según una columna";
    remove_filter(column): line
        "Use all rows of “{column}”",
        "Usar todas las filas de “{column}”";

    confirm: button "That is right", "Es correcto";
    confirmed: label "You said that it is right", "Dijiste que es correcto";
    marks[Mark]: button {
        Point: "The point", "El punto";
        Comma: "The comma", "La coma";
    }
    zero: button "Zero", "Cero";
    missing_value: button "No value", "Sin valor";
    keep: button "Use them", "Usarlas";
    leave_out: button "Leave them out", "Dejarlas fuera";
    multiply(factor): button "Multiply by {factor}", "Multiplicar por {factor}";
    choose_rows: button "Choose which rows to use", "Elegir qué filas usar";
    chosen_mark: label "Decimals after", "Decimales después de";
    chosen_dash: label "A cell with only a dash", "Una celda con solo un guion";
    chosen_order: label "Order of the date", "Orden de la fecha";
    chosen_totals: label "Rows that could be totals", "Filas que podrían ser totales";
    chosen_equal: label "Repeated rows", "Filas repetidas";
    missing #(): line
        "The app needs 1 answer about your file", "The app needs {count} answers about your file";
        "La aplicación necesita 1 respuesta sobre tu archivo",
        "La aplicación necesita {count} respuestas sobre tu archivo";
    missing_in #(step): line
        "The app needs 1 answer in “{step}”",
        "The app needs {count} answers, the first one in “{step}”";
        "La aplicación necesita 1 respuesta en “{step}”",
        "La aplicación necesita {count} respuestas, la primera en “{step}”";
    next: button "Check what leaves and decide", "Revisar qué sale y decidir";
    complete: line
        "The app has every answer that it needs",
        "La aplicación tiene todas las respuestas que necesita";
    steps[Step]: label {
        File: "File", "Archivo";
        Columns: "Columns", "Columnas";
        Rows: "Rows", "Filas";
    }
    next_step[Step]: button {
        File: "Next: file", "Siguiente: archivo";
        Columns: "Next: columns", "Siguiente: columnas";
        Rows: "Next: rows", "Siguiente: filas";
    }
    back_to[Step]: button {
        File: "Back to the file", "Volver al archivo";
        Columns: "Back to the columns", "Volver a las columnas";
        Rows: "Back to the rows", "Volver a las filas";
    }
}

/// The name of a column as a person finds it in the file.
pub fn column_name(language: Language, column: &ColumnRef, columns: &[ColumnView]) -> String {
    let Some(name) = &column.name else {
        return unnamed(language, count(column.number));
    };
    let same = columns
        .iter()
        .filter(|view| view.column.name == column.name);
    if same.count() > 1 {
        repeated(language, name, count(column.number))
    } else {
        name.clone()
    }
}
