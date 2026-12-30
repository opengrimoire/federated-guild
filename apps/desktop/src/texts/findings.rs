//! What the app found in a file, in words and with an example of the file.

use guild_app::ColumnView;
use guild_data::{Days, Example, Finding, Rows};
use guild_study::Study;

use super::file::column_name;
use super::study::limits_range;
use super::time::range;
use super::{Language, texts};
use crate::format::{count, date, decimal, list, period};

texts! {
    example(line, text): given "line {line} (“{text}”)", "la línea {line} (“{text}”)";
    example_line(line): label "line {line}", "la línea {line}";
    some(count, of, first): given
        "{count} of {of}, for example {first}",
        "{count} de {of}, por ejemplo {first}";
    month_columns: line
        "The months are columns: make one row for each month, and choose the file again.",
        "Los meses son columnas: pon una fila para cada mes y elige el archivo otra vez.";
    wider_rows(rows): given
        "Rows with more cells than names, maybe because a comma divides a number: {rows}. Choose what is between the columns, or repair the file.",
        "Filas con más celdas que nombres, tal vez porque una coma divide un número: {rows}. Elige qué hay entre las columnas, o corrige el archivo.";
    extra_cells(rows): given
        "Rows with empty cells after the last column: {rows}. Look if each number is in its column.",
        "Filas con celdas vacías después de la última columna: {rows}. Revisa si cada número está en su columna.";
    short_rows(rows): given
        "Rows that end before the last column: {rows}.",
        "Filas que terminan antes de la última columna: {rows}.";
    other_sheet(expected, used): given
        "The file has no sheet “{expected}”, so the app reads “{used}”.",
        "El archivo no tiene la hoja “{expected}”, así que la aplicación lee “{used}”.";
    similar_sheets(sheets): given
        "The app does not read other sheets with the same columns: {sheets}.",
        "La aplicación no lee otras hojas con las mismas columnas: {sheets}.";
    unknown_sheets(sheets): given
        "The file is so large that the app did not look at these sheets: {sheets}.",
        "El archivo es tan grande que la aplicación no revisó estas hojas: {sheets}.";
    no_date: line
        "Choose the column with the date of each row.",
        "Elige la columna con la fecha de cada fila.";
    no_source: line
        "The app did not find this by its name, so choose the column that has it.",
        "La aplicación no lo encontró por su nombre, así que elige la columna que lo tiene.";
    missing_column(column): given
        "The file has no column “{column}”.",
        "El archivo no tiene la columna “{column}”.";
    same_column(column): given
        "Two numbers of the study use the column “{column}”.",
        "Dos números del estudio usan la columna “{column}”.";
    changed_field: line
        "Look if your column still fits, because the study now describes this number in another way.",
        "Revisa si tu columna todavía corresponde: el estudio ahora describe este número de otra forma.";
    unclear_numbers(example): given
        "What separates the decimals in {example}?",
        "¿Qué separa los decimales en {example}?";
    mixed_numbers(point, comma): given
        "Some decimals have a point and others a comma: {point} and {comma}. Repair them in the file, or use another column.",
        "Unos decimales tienen punto y otros coma: {point} y {comma}. Corrígelos en el archivo, o usa otra columna.";
    unclear_marks(one, other): given
        "What separates the decimals in {one} and {other}?",
        "¿Qué separa los decimales en {one} y {other}?";
    mixed_units(units): given
        "This column mixes units: {units}. Repair the file, or use another column.",
        "Esta columna mezcla unidades: {units}. Corrige el archivo, o usa otra columna.";
    other_unit(found, unit): given
        "Your file says “{found}”, and the study asks for “{unit}”.",
        "Tu archivo dice “{found}”, y el estudio pide “{unit}”.";
    factor(factor, largest): given
        "Your largest number is {largest}, so the unit of the study probably needs it multiplied by {factor}.",
        "Tu número más grande es {largest}, así que para la unidad del estudio probablemente hay que multiplicarlo por {factor}.";
    larger(largest): line
        "Your numbers are much larger than the last time: the largest is now {largest}.",
        "Tus números son mucho más grandes que la última vez: el mayor es ahora {largest}.";
    smaller(largest): line
        "Your numbers are much smaller than the last time: the largest is now {largest}.",
        "Tus números son mucho más pequeños que la última vez: el mayor es ahora {largest}.";
    dashes(example): given
        "What does a cell with only a dash mean, as in {example}?",
        "¿Qué significa una celda con solo un guion, como en {example}?";
    not_numbers(rows): given
        "Rows without a number here, which stay without a value: {rows}.",
        "Filas sin un número aquí, que quedan sin valor: {rows}.";
    missing_values(count, of): line
        "Empty cells, which stay without a value: {count} of {of}.",
        "Celdas vacías, que quedan sin valor: {count} de {of}.";
    out_of_bounds(count, of, limits, own): given
        "The app leaves out {count} of {of} numbers: the study accepts {limits}, and yours go {own}.",
        "La aplicación deja fuera {count} de {of} números: el estudio acepta {limits}, y los tuyos van {own}.";
    unclear_dates(example): given
        "What is the order of the date in {example}?",
        "¿Qué orden tiene la fecha en {example}?";
    mixed_dates(one, other): given
        "The dates do not have the same order: {one} and {other}. Repair them in the file, and choose it again.",
        "Las fechas no tienen el mismo orden: {one} y {other}. Corrígelas en el archivo y elígelo otra vez.";
    only_months(example): given
        "The study needs the day of each row, and this column has only months, for example {example}.",
        "El estudio necesita el día de cada fila, y esta columna solo tiene meses, por ejemplo {example}.";
    number_dates(days): given
        "The dates are stored as numbers, and the app reads them as {days}.",
        "Las fechas están guardadas como números, y la aplicación las lee como fechas {days}.";
    other_periods(rows): given
        "Rows outside the months of the study, which the app leaves out: {rows}.",
        "Filas fuera de los meses del estudio, que la aplicación no usa: {rows}.";
    without_date(rows): given
        "The app leaves out these rows, because they have no date that it can read: {rows}.",
        "La aplicación no usa estas filas, porque no tienen una fecha que pueda leer: {rows}.";
    totals(rows): given
        "Rows that look like totals, which the app leaves out: {rows}.",
        "Filas que parecen totales, que la aplicación no usa: {rows}.";
    maybe_totals(rows): given
        "Rows that could be totals, which would count twice: {rows}.",
        "Filas que podrían ser totales, que contarían dos veces: {rows}.";
    cancelled(column, rows): given
        "The app uses the rows that “{column}” marks as cancelled: {rows}.",
        "La aplicación usa las filas que “{column}” marca como canceladas: {rows}.";
    equal_rows(rows): given
        "Rows equal to an earlier one, by mistake or because two cases have the same data: {rows}.",
        "Filas iguales a una anterior, por error o porque dos casos tienen los mismos datos: {rows}.";
    unknown_texts: line
        "For each text of your file, choose its category in the study, or leave it out.",
        "Para cada texto de tu archivo, elige su categoría en el estudio, o déjalo fuera.";
    unknown_filter_texts: line "Choose which rows to use.", "Elige qué filas usar.";
    too_many_texts(column): given
        "“{column}” has too many different texts. Use another column.",
        "“{column}” tiene demasiados textos distintos. Usa otra columna.";
    no_rows: line
        "The app cannot use any row of this file.",
        "La aplicación no puede usar ninguna fila de este archivo.";
    no_rows_between(days): given
        "No row is inside the months of the study. The file goes {days}.",
        "Ninguna fila está dentro de los meses del estudio. El archivo va {days}.";
    too_many_rows(count, max): line
        "The file gives {count} rows, and the study accepts at most {max}.",
        "El archivo da {count} filas, y el estudio acepta {max} como máximo.";
    empty_periods(periods): given "There are no rows for {periods}.", "No hay filas para {periods}.";
    partial_period(period, days): given
        "Look if your file is complete, because {period} has no rows {days}.",
        "Revisa si tu archivo está completo, porque {period} no tiene filas {days}.";
}

/// Says a finding in one or two sentences: what is there, and what the person can do when no button does it. The columns of the file give the name of each one.
pub fn finding(
    language: Language,
    finding: &Finding,
    study: &Study,
    columns: &[ColumnView],
) -> String {
    let at = |example: &Example| place(language, example);
    let some = |rows: &Rows| some_rows(language, rows);
    let days = |days: Days| range_of(language, days);
    let name = |column| column_name(language, column, columns);
    let field = |id: &str| study.fields.iter().find(|field| field.id == id);

    match finding {
        Finding::MonthColumns => month_columns(language).to_owned(),
        Finding::NoDate => no_date(language).to_owned(),
        Finding::NoSource { .. } => no_source(language).to_owned(),
        Finding::ChangedField { .. } => changed_field(language).to_owned(),
        Finding::UnknownTexts { .. } => unknown_texts(language).to_owned(),
        Finding::UnknownFilterTexts { .. } => unknown_filter_texts(language).to_owned(),
        Finding::WiderRows { rows } => wider_rows(language, some(rows)),
        Finding::ExtraCells { rows } => extra_cells(language, some(rows)),
        Finding::ShortRows { rows } => short_rows(language, some(rows)),
        Finding::OtherSheet { expected, used } => other_sheet(language, expected, used),
        Finding::SimilarSheets { sheets } => similar_sheets(language, list(language, sheets)),
        Finding::UnknownSheets { sheets } => unknown_sheets(language, list(language, sheets)),
        Finding::MissingColumn { column } => missing_column(language, name(column)),
        Finding::SameColumn { column } => same_column(language, name(column)),
        Finding::TooManyTexts { column } => too_many_texts(language, name(column)),
        Finding::UnclearNumbers { example, .. } => unclear_numbers(language, at(example)),
        Finding::MixedNumbers { point, comma, .. } if can_choose_mark(point, comma) => {
            unclear_marks(language, at(point), at(comma))
        }
        Finding::MixedNumbers { point, comma, .. } => mixed_numbers(language, at(point), at(comma)),
        Finding::MixedUnits { units, .. } => mixed_units(language, list(language, units)),
        Finding::OtherUnit { field: id, unit } => {
            let asked = field(id).map_or("", |field| field.unit.as_str());
            other_unit(language, unit, asked)
        }
        Finding::Factor {
            factor: by,
            largest,
            ..
        } => factor(language, by, decimal(largest)),
        Finding::ChangedSize {
            is_larger, largest, ..
        } => {
            let sentence = if *is_larger { larger } else { smaller };
            sentence(language, decimal(largest))
        }
        Finding::Dashes { example, .. } => dashes(language, at(example)),
        Finding::NotNumbers { rows, .. } => not_numbers(language, some(rows)),
        Finding::MissingValues {
            count: empty, of, ..
        } => missing_values(language, count(empty), count(of)),
        Finding::OutOfBounds {
            field: id,
            count: outside,
            of,
            smallest,
            largest,
        } => {
            let limits = field(id).map_or_else(String::new, |field| limits_range(language, field));
            let own = range(language, decimal(smallest), decimal(largest));
            out_of_bounds(language, count(outside), count(of), limits, own)
        }
        Finding::UnclearDates { example } => unclear_dates(language, at(example)),
        Finding::MixedDates { one, other } => mixed_dates(language, at(one), at(other)),
        Finding::OnlyMonths { example } => only_months(language, at(example)),
        Finding::NumberDates { days: found } => number_dates(language, days(*found)),
        Finding::OtherPeriods { rows, .. } => other_periods(language, some(rows)),
        Finding::WithoutDate { rows } => without_date(language, some(rows)),
        Finding::Totals { rows, .. } => totals(language, some(rows)),
        Finding::MaybeTotals { rows } => maybe_totals(language, some(rows)),
        Finding::Cancelled { column, rows } => cancelled(language, name(column), some(rows)),
        Finding::EqualRows { rows } => equal_rows(language, some(rows)),
        Finding::NoRows { days: Some(found) } => no_rows_between(language, days(*found)),
        Finding::NoRows { days: None } => no_rows(language).to_owned(),
        Finding::TooManyRows { count: rows, max } => {
            too_many_rows(language, count(rows), count(max))
        }
        Finding::EmptyPeriods { periods } => {
            let names: Vec<String> = periods.iter().map(|it| period(language, *it)).collect();
            empty_periods(language, list(language, &names))
        }
        Finding::PartialPeriod {
            period: partial,
            empty,
        } => partial_period(language, period(language, *partial), days(*empty)),
    }
}

fn place(language: Language, place: &Example) -> String {
    let line = count(place.line);
    if place.text.is_empty() {
        example_line(language, line)
    } else {
        example(language, line, &place.text)
    }
}

fn some_rows(language: Language, rows: &Rows) -> String {
    let first = place(language, &rows.first);
    some(language, count(rows.count), count(rows.of), first)
}

fn range_of(language: Language, days: Days) -> String {
    range(
        language,
        date(language, days.first),
        date(language, days.last),
    )
}

/// Tells whether a person can say what separates the decimals. The file itself already proves two different marks otherwise.
pub fn can_choose_mark(point: &Example, comma: &Example) -> bool {
    is_doubtful(&point.text) && is_doubtful(&comma.text)
}

/// Tells whether the mark of a number such as `1.234` can separate thousands or decimals.
fn is_doubtful(text: &str) -> bool {
    let number = text.trim_matches(|letter: char| !letter.is_ascii_digit());
    let is_digits = |text: &str| text.bytes().all(|digit| digit.is_ascii_digit());
    number.split_once(['.', ',']).is_some_and(|(whole, part)| {
        (1..=3).contains(&whole.len()) && is_digits(whole) && part.len() == 3 && is_digits(part)
    })
}
