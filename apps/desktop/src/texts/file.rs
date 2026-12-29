//! Texts of the page that connects a file with a study. The findings have their own topic.

use guild_app::ColumnView;
use guild_data::{ColumnRef, DateOrder, Delimiter, Encoding, Mark};

use super::{Language, texts};
use crate::format::count;

texts! {
    title: "Connect a file", "Conectar un archivo";
    open: "Choose a file", "Elegir un archivo";
    other: "Choose another file", "Elegir otro archivo";
    kinds:
        "An Excel file (.xlsx) or a CSV file. The app only reads it, and the file stays on this computer.",
        "Un archivo de Excel (.xlsx) o un CSV. La aplicación solo lo lee, y el archivo se queda en esta computadora.";
    drop: "You can also drop the file on this window.", "También puedes soltar el archivo en esta ventana.";
    one_file: "The app connects one file. Drop only one.", "La aplicación conecta un archivo. Suelta solo uno.";
    no_dialog:
        "The system did not open its window for files. On Linux, this window comes from the package xdg-desktop-portal.",
        "El sistema no abrió su ventana para archivos. En Linux, esa ventana viene del paquete xdg-desktop-portal.";
    reading: "How the app reads it", "Cómo lo lee la aplicación";
    encoding: "Letters", "Letras";
    encodings[Encoding]: {
        Utf8: "Unicode (UTF-8)", "Unicode (UTF-8)";
        Utf16Le: "Unicode (UTF-16)", "Unicode (UTF-16)";
        Utf16Be: "Unicode (UTF-16, other order)", "Unicode (UTF-16, otro orden)";
        Windows1252: "Windows, western Europe", "Windows, Europa occidental";
        Cp850: "MS-DOS, western Europe", "MS-DOS, Europa occidental";
    }
    delimiter: "Between the columns", "Entre las columnas";
    delimiters[Delimiter]: {
        Tab: "Tab", "Tabulador";
        Semicolon: "Semicolon", "Punto y coma";
        Pipe: "Vertical bar", "Barra vertical";
        Comma: "Comma", "Coma";
    }
    sheet: "Sheet", "Hoja";
    header: "Names of the columns", "Nombres de las columnas";
    header_line(line): "In line {line}", "En la línea {line}";
    no_header: "The file has none", "El archivo no tiene";
    preview: "First lines of the file", "Primeras líneas del archivo";
    line: "Line", "Línea";
    unnamed(number): "Column {number}", "Columna {number}";
    repeated(name, number): "{name} ({number})", "{name} ({number})";
    connection: "What the study asks", "Lo que pide el estudio";
    choose_column: "Choose a column", "Elige una columna";
    date: "Date", "Fecha";
    parts: "Year and month in separate columns", "Año y mes en columnas separadas";
    year: "Year", "Año";
    month: "Month", "Mes";
    day: "Day", "Día";
    no_day: "There is none", "No hay";
    count_rows: "Each row counts as one", "Cada fila cuenta como uno";
    all_rows(option): "All rows: {option}", "Todas las filas: {option}";
    factor: "Multiply by", "Multiplicar por";
    factor_note:
        "Only when the column has another unit than the study. For a column in thousands, write 1000.",
        "Solo si la columna tiene otra unidad que el estudio. Si la columna está en miles, escribe 1000.";
    factor_error:
        "Write a positive number, with a point for the decimals.",
        "Escribe un número positivo, con punto para los decimales.";
    orders[DateOrder]: {
        DayFirst: "Day, month, year", "Día, mes, año";
        MonthFirst: "Month, day, year", "Mes, día, año";
        YearFirst: "Year, month, day", "Año, mes, día";
    }

    in_file: "In your file", "En tu archivo";
    text_rows: "Rows", "Filas";
    in_study: "In the study", "En el estudio";
    choose: "Choose", "Elige";
    empty: "(empty)", "(vacío)";
    leave_text_out: "Leave out", "Dejar fuera";
    keep_text: "Use", "Usar";
    leave_others:
        "Leave out the ones without an answer",
        "Dejar fuera los que no tienen respuesta";
    more: "Show more", "Mostrar más";

    rows: "Rows of your file", "Filas de tu archivo";
    rows_in_file: "In the file", "En el archivo";
    totals: "Totals, left out", "Totales, fuera";
    equal: "Repeated, left out", "Repetidas, fuera";
    without_date: "Without a date", "Sin fecha";
    filtered: "Left out by you", "Las que dejaste fuera";
    other_categories: "Of other categories", "De otras categorías";
    other_periods: "Of other months", "De otros meses";
    used: "Used", "Usadas";
    filter: "Leave out rows by a column", "Dejar fuera filas según una columna";
    remove_filter(column):
        "Use all rows of “{column}”",
        "Usar todas las filas de “{column}”";

    confirm: "That is right", "Es correcto";
    confirmed: "You said that it is right", "Dijiste que es correcto";
    marks[Mark]: {
        Point: "The point", "El punto";
        Comma: "The comma", "La coma";
    }
    zero: "Zero", "Cero";
    missing_value: "No value", "Sin valor";
    keep: "Use them", "Usarlas";
    leave_out: "Leave them out", "Dejarlas fuera";
    multiply(factor): "Multiply by {factor}", "Multiplicar por {factor}";
    choose_rows: "Choose which rows to use", "Elegir qué filas usar";
    chosen_mark: "Decimals after", "Decimales después de";
    chosen_dash: "A cell with only a dash", "Una celda con solo un guion";
    chosen_order: "Order of the date", "Orden de la fecha";
    chosen_totals: "Rows that could be totals", "Filas que podrían ser totales";
    chosen_equal: "Repeated rows", "Filas repetidas";
    missing #():
        "The app needs 1 answer about your file", "The app needs {count} answers about your file";
        "La aplicación necesita 1 respuesta sobre tu archivo",
        "La aplicación necesita {count} respuestas sobre tu archivo";
    next: "Go on to the decision", "Continuar a la decisión";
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
