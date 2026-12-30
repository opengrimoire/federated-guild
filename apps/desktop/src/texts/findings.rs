//! What the app found in a file, in words and with an example of the file.

use guild_app::ColumnView;
use guild_data::{Days, Example, Finding, Rows};
use guild_study::Study;

use super::file::column_name;
use super::study::limits_range;
use super::time::range;
use super::{Detail, Language, texts};
use crate::format::{count, date, decimal, list, period};

texts! {
    example(line, text): given "line {line} (“{text}”)", "la línea {line} (“{text}”)";
    example_line(line): label "line {line}", "la línea {line}";
    some(count, of, first): given
        "{count} of {of}, for example {first}",
        "{count} de {of}, por ejemplo {first}";
    month_columns: detail
        "The names of the columns are months. The app needs one row for each month. Change the table in your spreadsheet, and choose the file again.",
        "Los nombres de las columnas son meses. La aplicación necesita una fila para cada mes. Cambia la tabla en tu hoja de cálculo y elige el archivo otra vez.";
    wider_rows(rows): given
        "Rows with more cells than names: {rows}. Maybe a comma inside a number divides it. Choose what is between the columns, or repair the file.",
        "Filas con más celdas que nombres: {rows}. Tal vez una coma dentro de un número lo divide. Elige qué hay entre las columnas, o corrige el archivo.";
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
        "Other sheets have the same columns, and the app does not read them: {sheets}.",
        "Otras hojas tienen las mismas columnas, y la aplicación no las lee: {sheets}.";
    unknown_sheets(sheets): given
        "The file is so large that the app did not look at these sheets: {sheets}.",
        "El archivo es tan grande que la aplicación no revisó estas hojas: {sheets}.";
    no_date: line
        "Choose the column with the date of each row.",
        "Elige la columna con la fecha de cada fila.";
    no_source: detail
        "The app did not find this in your file. Choose a column.",
        "La aplicación no encontró esto en tu archivo. Elige una columna.";
    missing_column(column): given
        "The file has no column “{column}”.",
        "El archivo no tiene la columna “{column}”.";
    same_column(column): given
        "Two numbers of the study use the column “{column}”.",
        "Dos números del estudio usan la columna “{column}”.";
    changed_field: detail
        "The study describes this number in another way than the last time. Look if your column still fits.",
        "El estudio describe este número de otra forma que la última vez. Revisa si tu columna todavía corresponde.";
    unclear_numbers(example): given
        "What separates the decimals in {example}?",
        "¿Qué separa los decimales en {example}?";
    mixed_numbers(point, comma): given
        "Some numbers have a point for the decimals and others a comma: {point} and {comma}. Repair them in the file, or use another column.",
        "Unos números tienen punto para los decimales y otros tienen coma: {point} y {comma}. Corrígelos en el archivo, o usa otra columna.";
    unclear_marks(one, other): given
        "What separates the decimals in {one} and {other}?",
        "¿Qué separa los decimales en {one} y {other}?";
    mixed_units(units): given
        "This column mixes units: {units}. Repair the file, or use another column.",
        "Esta columna mezcla unidades: {units}. Corrige el archivo, o usa otra columna.";
    other_unit(found, unit): given
        "Your file says “{found}”, and the study asks for “{unit}”.",
        "Tu archivo dice “{found}”, y el estudio pide “{unit}”.";
    factor(factor, largest): detail
        "Your largest number is {largest}. In the unit of the study, it probably needs to be multiplied by {factor}.",
        "Tu número más grande es {largest}. Para la unidad del estudio, probablemente hay que multiplicarlo por {factor}.";
    larger(largest): detail
        "Your numbers are much larger than the last time. The largest one is {largest}.",
        "Tus números son mucho más grandes que la última vez. El más grande es {largest}.";
    smaller(largest): detail
        "Your numbers are much smaller than the last time. The largest one is {largest}.",
        "Tus números son mucho más pequeños que la última vez. El más grande es {largest}.";
    dashes(example): given
        "Some cells have only a dash, for example {example}. What does it mean?",
        "Algunas celdas tienen solo un guion, por ejemplo {example}. ¿Qué significa?";
    not_numbers(rows): given
        "Rows without a number here: {rows}. They have no value.",
        "Filas sin un número aquí: {rows}. Quedan sin valor.";
    missing_values(count, of): detail
        "Empty cells: {count} of {of}. They have no value.",
        "Celdas vacías: {count} de {of}. Quedan sin valor.";
    out_of_bounds(count, of, limits, own): detail
        "Numbers outside the limits of the study: {count} of {of}. The study accepts {limits}, and yours go {own}. The app leaves these numbers out.",
        "Números fuera de los límites del estudio: {count} de {of}. El estudio acepta {limits}, y los tuyos van {own}. La aplicación deja fuera estos números.";
    unclear_dates(example): given
        "What is the order of the date in {example}?",
        "¿Qué orden tiene la fecha en {example}?";
    mixed_dates(one, other): given
        "The dates do not have the same order: {one} and {other}. Repair them in the file, and choose it again.",
        "Las fechas no tienen el mismo orden: {one} y {other}. Corrígelas en el archivo y elígelo otra vez.";
    only_months(example): given
        "The study needs the day of each row, and this column has only months, for example {example}.",
        "El estudio necesita el día de cada fila, y esta columna solo tiene meses, por ejemplo {example}.";
    number_dates(days): detail
        "The dates are stored as numbers. The app reads them as {days}.",
        "Las fechas están guardadas como números. La aplicación las lee como fechas {days}.";
    other_periods(rows): given
        "Rows outside the months of the study: {rows}. The app leaves them out.",
        "Filas fuera de los meses del estudio: {rows}. La aplicación las deja fuera.";
    without_date(rows): given
        "Rows without a date that the app can read: {rows}. The app leaves them out.",
        "Filas sin una fecha que la aplicación pueda leer: {rows}. La aplicación las deja fuera.";
    totals(rows): given
        "Rows that look like totals: {rows}. The app leaves them out.",
        "Filas que parecen totales: {rows}. La aplicación las deja fuera.";
    maybe_totals(rows): given
        "Rows that could be totals: {rows}. A total would count twice.",
        "Filas que podrían ser totales: {rows}. Un total contaría dos veces.";
    cancelled(column, rows): given
        "Rows that “{column}” marks as cancelled: {rows}. The app uses them.",
        "Filas que “{column}” marca como canceladas: {rows}. La aplicación las usa.";
    equal_rows(rows): given
        "Rows that are equal to an earlier one: {rows}. They can be a mistake, or two cases with the same data.",
        "Filas iguales a una anterior: {rows}. Pueden ser un error, o dos casos con los mismos datos.";
    unknown_texts: line
        "For each text of your file, choose its category in the study, or leave it out.",
        "Para cada texto de tu archivo, elige su categoría en el estudio, o déjalo fuera.";
    unknown_filter_texts: line "Choose which rows to use.", "Elige qué filas usar.";
    too_many_texts(column): given
        "“{column}” has too many different texts to be a category. Use another column.",
        "“{column}” tiene demasiados textos distintos para ser una categoría. Usa otra columna.";
    no_rows: line
        "The app cannot use any row of this file.",
        "La aplicación no puede usar ninguna fila de este archivo.";
    no_rows_between(days): detail
        "No row is inside the months of the study. The file goes {days}.",
        "Ninguna fila está dentro de los meses del estudio. El archivo va {days}.";
    too_many_rows(count, max): line
        "The file gives {count} rows, and the study accepts at most {max}.",
        "El archivo da {count} filas, y el estudio acepta {max} como máximo.";
    empty_periods(periods): given "There are no rows for {periods}.", "No hay filas para {periods}.";
    partial_period(period, days): detail
        "{period} has no rows {days}. Look if this time is complete in your file.",
        "{period} no tiene filas {days}. Revisa si ese tiempo está completo en tu archivo.";
}

/// Says a finding. The columns of the file give the name of each one.
pub fn finding(
    language: Language,
    finding: &Finding,
    study: &Study,
    columns: &[ColumnView],
) -> Detail {
    let at = |example: &Example| place(language, example);
    let some = |rows: &Rows| some_rows(language, rows);
    let days = |days: Days| range_of(language, days);
    let name = |column| column_name(language, column, columns);
    let field = |id: &str| study.fields.iter().find(|field| field.id == id);

    let text: Detail = match finding {
        Finding::MonthColumns => month_columns(language),
        Finding::NoDate => no_date(language).into(),
        Finding::NoSource { .. } => no_source(language),
        Finding::ChangedField { .. } => changed_field(language),
        Finding::UnknownTexts { .. } => unknown_texts(language).into(),
        Finding::UnknownFilterTexts { .. } => unknown_filter_texts(language).into(),
        Finding::WiderRows { rows } => return wider_rows(language, some(rows)).into(),
        Finding::ExtraCells { rows } => return extra_cells(language, some(rows)).into(),
        Finding::ShortRows { rows } => return short_rows(language, some(rows)).into(),
        Finding::OtherSheet { expected, used } => return other_sheet(language, expected, used).into(),
        Finding::SimilarSheets { sheets } => {
            return similar_sheets(language, list(language, sheets)).into();
        }
        Finding::UnknownSheets { sheets } => {
            return unknown_sheets(language, list(language, sheets)).into();
        }
        Finding::MissingColumn { column } => return missing_column(language, name(column)).into(),
        Finding::SameColumn { column } => return same_column(language, name(column)).into(),
        Finding::TooManyTexts { column } => return too_many_texts(language, name(column)).into(),
        Finding::UnclearNumbers { example, .. } => return unclear_numbers(language, at(example)).into(),
        Finding::MixedNumbers { point, comma, .. } if can_choose_mark(point, comma) => {
            return unclear_marks(language, at(point), at(comma)).into();
        }
        Finding::MixedNumbers { point, comma, .. } => {
            return mixed_numbers(language, at(point), at(comma)).into();
        }
        Finding::MixedUnits { units, .. } => return mixed_units(language, list(language, units)).into(),
        Finding::OtherUnit { field: id, unit } => {
            let asked = field(id).map_or("", |field| field.unit.as_str());
            return other_unit(language, unit, asked).into();
        }
        Finding::Factor {
            factor: by,
            largest,
            ..
        } => return factor(language, by, decimal(largest)),
        Finding::ChangedSize {
            is_larger, largest, ..
        } => {
            let sentence = if *is_larger { larger } else { smaller };
            return sentence(language, decimal(largest));
        }
        Finding::Dashes { example, .. } => return dashes(language, at(example)).into(),
        Finding::NotNumbers { rows, .. } => return not_numbers(language, some(rows)).into(),
        Finding::MissingValues {
            count: empty, of, ..
        } => {
            return missing_values(language, count(empty), count(of));
        }
        Finding::OutOfBounds {
            field: id,
            count: outside,
            of,
            smallest,
            largest,
        } => {
            let limits = field(id).map_or_else(String::new, |field| limits_range(language, field));
            let own = range(language, decimal(smallest), decimal(largest));
            return out_of_bounds(language, count(outside), count(of), limits, own);
        }
        Finding::UnclearDates { example } => return unclear_dates(language, at(example)).into(),
        Finding::MixedDates { one, other } => return mixed_dates(language, at(one), at(other)).into(),
        Finding::OnlyMonths { example } => return only_months(language, at(example)).into(),
        Finding::NumberDates { days: found } => return number_dates(language, days(*found)),
        Finding::OtherPeriods { rows, .. } => return other_periods(language, some(rows)).into(),
        Finding::WithoutDate { rows } => return without_date(language, some(rows)).into(),
        Finding::Totals { rows, .. } => return totals(language, some(rows)).into(),
        Finding::MaybeTotals { rows } => return maybe_totals(language, some(rows)).into(),
        Finding::Cancelled { column, rows } => {
            return cancelled(language, name(column), some(rows)).into();
        }
        Finding::EqualRows { rows } => return equal_rows(language, some(rows)).into(),
        Finding::NoRows { days: Some(found) } => return no_rows_between(language, days(*found)),
        Finding::NoRows { days: None } => no_rows(language).into(),
        Finding::TooManyRows { count: rows, max } => {
            return too_many_rows(language, count(rows), count(max)).into();
        }
        Finding::EmptyPeriods { periods } => {
            let names: Vec<String> = periods.iter().map(|it| period(language, *it)).collect();
            return empty_periods(language, list(language, &names)).into();
        }
        Finding::PartialPeriod {
            period: partial,
            empty,
        } => return partial_period(language, period(language, *partial), days(*empty)),
    };
    text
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
