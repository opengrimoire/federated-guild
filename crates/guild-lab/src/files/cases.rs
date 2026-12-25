//! The difficult files.

use std::fmt::Write;

use guild_data::{Dash, DateOrder, Keep, Mark};
use jiff::civil::Date;

use super::workbook::{Value, compound, serial, xls, xlsx};
use super::zip::zip;
use super::{
    Answer, Case, DAYS, EARLY_DAYS, Help, Sale, category, date_order, equal_rows, income_column,
    income_dash, income_factor, income_mark, only, rows, sales, totals,
};

const MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

/// How a text file shows its content.
struct Style {
    names: [&'static str; 4],
    delimiter: char,
    day: fn(Date) -> String,
    income: fn(i64) -> String,
    zones: [&'static str; 2],
}

const ENGLISH: Style = Style {
    names: ["Date", "Region", "Income", "Nights"],
    delimiter: ',',
    day: iso,
    income: point,
    zones: ["North", "South"],
};

const SPANISH: Style = Style {
    names: ["Fecha", "Zona", "Ingresos", "Noches"],
    delimiter: ';',
    day: day_first,
    income: comma,
    zones: ["Norte", "Sur"],
};

fn iso(day: Date) -> String {
    day.to_string()
}

fn day_first(day: Date) -> String {
    format!("{:02}/{:02}/{}", day.day(), day.month(), day.year())
}

fn month_first(day: Date) -> String {
    format!("{}/{}/{}", day.month(), day.day(), day.year())
}

fn month_name(day: Date) -> String {
    let month = MONTHS[usize::from(day.month().unsigned_abs()) - 1];
    format!("{}-{month}-{}", day.day(), day.year())
}

fn point(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

fn comma(cents: i64) -> String {
    let whole = cents / 100;
    if whole < 1000 {
        return format!("{whole},{:02}", cents % 100);
    }
    format!("{}.{:03},{:02}", whole / 1000, whole % 1000, cents % 100)
}

fn dollars(cents: i64) -> String {
    let whole = cents / 100;
    format!(
        "\"$ {},{:03}.{:02}\"",
        whole / 1000,
        whole % 1000,
        cents % 100
    )
}

fn whole_comma(cents: i64) -> String {
    let whole = cents / 100;
    format!("\"{},{:03}\"", whole / 1000, whole % 1000)
}

impl Style {
    fn line(&self, cells: &[&str]) -> String {
        let mut line = cells.join(&self.delimiter.to_string());
        line.push('\n');
        line
    }

    fn sale(&self, sale: &Sale) -> String {
        self.line(&[
            &(self.day)(sale.date),
            self.zones[usize::from(sale.is_south)],
            &(self.income)(sale.income),
            &sale.nights.to_string(),
        ])
    }

    fn table(&self, sales: &[Sale]) -> String {
        let lines = sales.iter().map(|sale| self.sale(sale));
        std::iter::once(self.line(&self.names))
            .chain(lines)
            .collect()
    }
}

/// The content with whole amounts, so that "1,234" has two meanings.
fn whole_sales(days: [i8; 8]) -> Vec<Sale> {
    let whole = |sale: Sale| Sale {
        income: sale.income / 100 * 100,
        ..sale
    };
    sales(days).into_iter().map(whole).collect()
}

fn values(sales: &[Sale]) -> Vec<Vec<Value>> {
    let names = SPANISH.names.map(Value::from).to_vec();
    let rows = sales.iter().map(|sale| {
        vec![
            Value::Day(sale.date),
            SPANISH.zones[usize::from(sale.is_south)].into(),
            Value::Number(cents(sale.income)),
            Value::Number(sale.nights as f64),
        ]
    });
    std::iter::once(names).chain(rows).collect()
}

fn cents(income: i64) -> f64 {
    income as f64 / 100.0
}

/// Replaces one cell of the first row with content.
fn with_cell(mut rows: Vec<Vec<Value>>, column: usize, value: Value) -> Vec<Vec<Value>> {
    rows[1][column] = value;
    rows
}

/// All the cases. The first ones are usual exports.
pub fn cases() -> Vec<Case> {
    let mut cases = usual();
    cases.extend(questions());
    cases.extend(messages());
    cases
}

fn case(
    name: &'static str,
    help: Help,
    file: impl Into<Vec<u8>>,
    sales: &[Sale],
    answer: Option<Answer>,
) -> Case {
    Case {
        name,
        help,
        file: file.into(),
        rows: rows(sales),
        answer,
        refused: None,
    }
}

fn usual() -> Vec<Case> {
    let sales = sales(DAYS);
    let easy = |name, file: Vec<u8>| case(name, Help::Nothing, file, &sales, None);
    let spanish = SPANISH.table(&sales);
    let english = ENGLISH.table(&sales);

    let mut wide_bytes = vec![0xFF, 0xFE];
    let tabs = Style {
        delimiter: '\t',
        ..SPANISH
    }
    .table(&sales);
    wide_bytes.extend(tabs.encode_utf16().flat_map(u16::to_le_bytes));

    let accents = Style {
        names: ["Día", "Región", "Facturación", "Número de noches"],
        ..SPANISH
    }
    .table(&sales);
    let latin: Vec<u8> = accents
        .chars()
        .map(|letter| u8::try_from(u32::from(letter)).unwrap_or(b'?'))
        .collect();

    let preamble = format!("Hotel de prueba;;;\nReporte de ventas;;;\n;;;\n{spanish}");
    let mut totals = SPANISH.line(&SPANISH.names);
    for month in sales.chunks(DAYS.len()) {
        totals.extend(month.iter().map(|sale| SPANISH.sale(sale)));
        let sum = month.iter().map(|sale| sale.income).sum();
        totals += &format!("Subtotal;;{};\n", comma(sum));
    }
    let sum = sales.iter().map(|sale| sale.income).sum();
    let _ = writeln!(totals, "Total general;;{};", comma(sum));

    let mut parts = "Año,Mes,Día,Zona,Ventas,Noches,Folio\n".to_owned();
    for (folio, sale) in sales.iter().enumerate() {
        let month =
            ["Enero", "Febrero", "Marzo"][usize::from(sale.date.month().unsigned_abs()) - 1];
        let zone = SPANISH.zones[usize::from(sale.is_south)];
        let (day, income, nights) = (sale.date.day(), point(sale.income), sale.nights);
        let _ = writeln!(
            parts,
            "2025,{month},{day},{zone},{income},{nights},{}",
            folio + 1
        );
    }

    let mut other_columns = String::new();
    for (place, line) in english.lines().enumerate() {
        let id = if place == 0 {
            "Folio"
        } else {
            &(1000 + place).to_string()
        };
        let note = if place == 0 {
            "Notes"
        } else {
            "\"Paid, by card\""
        };
        let _ = writeln!(other_columns, "{id},{line},{note},,");
    }

    let titled: Vec<Vec<Value>> = [vec!["Reporte de ventas 2025".into()], Vec::new()]
        .into_iter()
        .chain(values(&sales))
        .chain([vec![
            "TOTAL".into(),
            Value::Empty,
            Value::Number(cents(sum)),
            Value::Empty,
        ]])
        .collect();
    let texts: Vec<Vec<Value>> = english
        .lines()
        .map(|line| line.split(',').map(Value::from).collect())
        .collect();
    let notes = vec![vec!["Precios sin IVA".into()]];

    vec![
        easy("CSV in English", english.into_bytes()),
        easy("CSV in Spanish with decimal commas", spanish.into_bytes()),
        easy("Tabs and two bytes for each letter", wide_bytes),
        easy("Old Windows letters with accents", latin),
        easy("A title before the names", preamble.into_bytes()),
        easy("Subtotals and a total", totals.into_bytes()),
        easy(
            "Currency signs and thousands",
            Style {
                income: dollars,
                ..ENGLISH
            }
            .table(&sales)
            .into(),
        ),
        easy(
            "Month before the day",
            Style {
                day: month_first,
                ..ENGLISH
            }
            .table(&sales)
            .into(),
        ),
        easy(
            "Names of months",
            Style {
                day: month_name,
                ..SPANISH
            }
            .table(&sales)
            .into(),
        ),
        easy("Year, month and day in three columns", parts.into_bytes()),
        easy("Other columns and empty ones", other_columns.into_bytes()),
        easy("Excel", xlsx(&[("Ventas", values(&sales))])),
        easy(
            "Excel with a title, a total and a sheet of notes",
            xlsx(&[("Notas", notes), ("Ventas", titled)]),
        ),
        easy("Excel with everything as text", xlsx(&[("Sheet1", texts)])),
        easy("Excel 97", xls("Ventas", &values(&sales))),
    ]
}

fn questions() -> Vec<Case> {
    let plain = sales(DAYS);
    let table = ENGLISH.table(&plain);
    let early = sales(EARLY_DAYS);
    let whole = whole_sales(DAYS);

    let mut zero = plain.clone();
    zero[4].income = 0;
    let mut dash = plain.clone();
    dash[4].income = -1;
    let dashes = Style {
        income: |cents| if cents < 0 { "-".into() } else { point(cents) },
        ..ENGLISH
    };

    let mut repeated = plain.clone();
    repeated.push(plain[23]);

    let thousands: Vec<Sale> = plain
        .iter()
        .map(|sale| Sale {
            income: sale.income / 10_000 * 10_000,
            ..*sale
        })
        .collect();
    let in_thousands = Style {
        names: ["Fecha", "Zona", "Ingresos (miles)", "Noches"],
        income: |cents| format!("{}.{}", cents / 100_000, cents / 10_000 % 10),
        ..ENGLISH
    };

    let mut cancelled = "Fecha,Zona,Ingresos,Noches,Estado\n".to_owned();
    for (place, line) in table.lines().skip(1).enumerate() {
        let state = if place % 5 == 0 {
            "Cancelada"
        } else {
            "Pagada"
        };
        let _ = writeln!(cancelled, "{line},{state}");
    }
    let paid: Vec<Sale> = (0..)
        .zip(&plain)
        .filter(|(place, _): &(i32, _)| place % 5 != 0)
        .map(|(_, sale)| *sale)
        .collect();

    let mut taxes = "Fecha,Zona,Ventas,Ventas con IVA,Noches\n".to_owned();
    let mut same = "Fecha,Zona,Venta neta,Venta total,Noches\n".to_owned();
    for sale in &plain {
        let (day, zone) = (iso(sale.date), ENGLISH.zones[usize::from(sale.is_south)]);
        let (income, taxed) = (point(sale.income), point(sale.income * 116 / 100));
        let _ = writeln!(taxes, "{day},{zone},{income},{taxed},{}", sale.nights);
        let _ = writeln!(same, "{day},{zone},{income},{taxed},{}", sale.nights);
    }

    let serials = Style {
        day: |day| serial(day).to_string(),
        ..ENGLISH
    };
    let mut ends: Vec<Sale> = plain.clone();
    ends.truncate(18);

    let gap: Vec<Sale> = plain
        .iter()
        .filter(|sale| sale.date.month() != 2 || sale.date.day() < 10)
        .copied()
        .collect();
    let mut subtotals = String::new();
    for (place, line) in table.lines().enumerate() {
        let _ = writeln!(subtotals, "{line}");
        if place > 0 && place % 8 == 0 {
            let _ = writeln!(subtotals, "2025-{:02},North,9000.50,50", place / 8);
        }
    }

    vec![
        case(
            "Subtotals with the name of the month",
            Help::Answer,
            subtotals,
            &plain,
            totals(Keep::LeaveOut),
        ),
        case(
            "The year first with two digits",
            Help::Answer,
            table.replace("2025-", "25-"),
            &plain,
            date_order(DateOrder::YearFirst),
        ),
        case(
            "The zero of the accounting format",
            Help::Answer,
            Style {
                income: |cents| if cents < 0 { "$-".into() } else { point(cents) },
                ..ENGLISH
            }
            .table(&dash),
            &zero,
            income_dash(Dash::Zero),
        ),
        case(
            "A column that says which sales are cancelled",
            Help::Answer,
            cancelled
                .replace(",Cancelada", ",Sí")
                .replace("Pagada", "No")
                .replace("Estado", "Cancelada"),
            &paid,
            only("Cancelada", &[("No", Keep::Keep), ("Sí", Keep::LeaveOut)]),
        ),
        case(
            "Two weeks without sales",
            Help::Confirmation,
            ENGLISH.table(&gap),
            &gap,
            None,
        ),
        case(
            "Two columns with similar names",
            Help::Nothing,
            taxes,
            &plain,
            None,
        ),
        case(
            "Two columns with equally good names",
            Help::Answer,
            same,
            &plain,
            income_column("Venta neta"),
        ),
        case(
            "Thousands or decimals",
            Help::Answer,
            Style {
                income: whole_comma,
                ..ENGLISH
            }
            .table(&whole),
            &whole,
            income_mark(Mark::Point),
        ),
        case(
            "Day or month first",
            Help::Answer,
            Style {
                day: day_first,
                ..ENGLISH
            }
            .table(&early),
            &early,
            date_order(DateOrder::DayFirst),
        ),
        case(
            "A dash that means zero",
            Help::Answer,
            dashes.table(&dash),
            &zero,
            income_dash(Dash::Zero),
        ),
        case(
            "An equal row that is a second sale",
            Help::Answer,
            ENGLISH.table(&repeated),
            &repeated,
            equal_rows(Keep::Keep),
        ),
        case(
            "An equal row that is a mistake",
            Help::Answer,
            ENGLISH.table(&repeated),
            &plain,
            equal_rows(Keep::LeaveOut),
        ),
        case(
            "Amounts in thousands",
            Help::Answer,
            in_thousands.table(&thousands),
            &thousands,
            income_factor("1000"),
        ),
        case(
            "Amounts in cents",
            Help::Answer,
            Style {
                income: |cents| cents.to_string(),
                ..ENGLISH
            }
            .table(&plain),
            &plain,
            income_factor("0.01"),
        ),
        case(
            "Cancelled sales",
            Help::Answer,
            cancelled,
            &paid,
            only(
                "Estado",
                &[("Pagada", Keep::Keep), ("Cancelada", Keep::LeaveOut)],
            ),
        ),
        case(
            "A short name for a category",
            Help::Answer,
            table.replace("South", "S."),
            &plain,
            category("S.", "south"),
        ),
        case(
            "Dates as plain numbers",
            Help::Confirmation,
            serials.table(&plain),
            &plain,
            None,
        ),
        case(
            "A file that ends inside a month",
            Help::Confirmation,
            ENGLISH.table(&ends),
            &ends,
            None,
        ),
    ]
}

fn messages() -> Vec<Case> {
    let sales = sales(DAYS);
    let message = |name, file: Vec<u8>| case(name, Help::Message, file, &sales, None);
    let english = ENGLISH.table(&sales);
    let book = xlsx(&[("Ventas", values(&sales))]);

    let mixed_dates = english
        .replace("2025-01-03", "3/1/2025")
        .replace("2025-01-22", "22/1/2025")
        .replace("2025-01-25", "1/25/2025");
    let changed_dates = |rows: Vec<Vec<Value>>| with_cell(rows, 0, "14/01/2025".into());
    let months: String = std::iter::once("Zona,Concepto,Enero,Febrero,Marzo\n".to_owned())
        .chain(["Norte", "Sur"].map(|zone| format!("{zone},Ingresos,1200.5,1300.5,1400.5\n")))
        .collect();
    let mut by_zone: Vec<(&str, Vec<Vec<Value>>)> = Vec::new();
    for (name, is_south) in [("Norte", false), ("Sur", true)] {
        let zone: Vec<Sale> = sales
            .iter()
            .filter(|sale| sale.is_south == is_south)
            .copied()
            .collect();
        by_zone.push((name, values(&zone)));
    }
    let no_names: String = english
        .lines()
        .skip(1)
        .map(|line| format!("{line}\n"))
        .collect();
    let locked: Vec<u8> = compound("EncryptedPackage", vec![1; 5000]);
    let binary = zip(&[("xl/workbook.bin", b"")]);
    let open_document = zip(&[("content.xml", b"<office/>")]);
    let page = format!("<html><table><tr><td>{english}</td></tr></table></html>");
    let quote = english.replacen("North", "\"North", 1);

    let refused = |name, kind, file: String| Case {
        refused: Some(kind),
        ..message(name, file.into_bytes())
    };
    // The comma of the thousands moves the nights to an empty column.
    let mut shifted = "Date,Region,Income,Nights,Notes\n".to_owned();
    for sale in &sales {
        let (day, zone) = (iso(sale.date), ENGLISH.zones[usize::from(sale.is_south)]);
        let (thousands, rest) = (sale.income / 100_000, sale.income / 100 % 1000);
        let _ = writeln!(
            shifted,
            "{day},{zone},{thousands},{rest:03},{},",
            sale.nights
        );
    }

    vec![
        refused("Thousands between commas", "extra_cells", shifted),
        refused(
            "Dollars in the name of the column",
            "other_unit",
            english.replacen("Income", "Income US$", 1),
        ),
        refused(
            "A cell that was too narrow",
            "not_numbers",
            english.replacen("1234.56", "####", 1),
        ),
        message(
            "Dates without a year",
            Style {
                day: |day| month_name(day).replace("-2025", ""),
                ..ENGLISH
            }
            .table(&sales)
            .into(),
        ),
        message("Dates in two orders", mixed_dates.into_bytes()),
        message(
            "Excel that read only some dates",
            xlsx(&[("Ventas", changed_dates(values(&sales)))]),
        ),
        message(
            "Points and commas for the decimals",
            english.replacen("1234.56", "\"1.234,56\"", 1).into_bytes(),
        ),
        message(
            "Decimal commas between commas",
            Style {
                income: |cents| format!("{},{:02}", cents / 100, cents % 100),
                ..ENGLISH
            }
            .table(&sales)
            .into(),
        ),
        message("One column for each month", months.into_bytes()),
        message("No names", no_names.into_bytes()),
        message(
            "No column for the nights",
            english.replace("Nights", "Folio").into_bytes(),
        ),
        message(
            "Another year",
            english.replace("2025-", "2023-").into_bytes(),
        ),
        message(
            "Two currencies",
            english
                .replacen("1234.56", "USD 1234.56", 1)
                .replacen("1548.83", "EUR 1548.83", 1)
                .into_bytes(),
        ),
        message("A quote that never closes", quote.into_bytes()),
        message(
            "Excel formulas without results",
            xlsx(&[(
                "Ventas",
                values(&sales)
                    .into_iter()
                    .map(|mut row| {
                        if matches!(row[2], Value::Number(_)) {
                            row[2] = Value::Formula("A1*2".into());
                        }
                        row
                    })
                    .collect(),
            )]),
        ),
        message("Excel with a password", locked),
        message("Excel that is cut", book[..book.len() - 200].to_vec()),
        message("Binary Excel", binary),
        message("LibreOffice", open_document),
        message(
            "A web page with the name of an Excel file",
            page.into_bytes(),
        ),
        message("A PDF document", b"%PDF-1.7\n1 0 obj\n".to_vec()),
        message("An empty file", Vec::new()),
        message(
            "Only names",
            english
                .lines()
                .next()
                .unwrap_or_default()
                .as_bytes()
                .to_vec(),
        ),
        Case {
            refused: Some("similar_sheets"),
            ..message("One sheet for each zone", xlsx(&by_zone))
        },
    ]
}
