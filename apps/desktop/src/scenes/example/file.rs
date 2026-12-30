//! An invented study and the invented file of a shop for it. The real code of the core reads the file.

use std::path::Path;

use guild_app::{Exposure, GroupView, StudyLine, StudyPage};
use guild_member::SentSum;
use guild_study::{
    Analysis, Combine, FORMAT, Field, Level, Measure, RowUnit, Rules, Segment, Statistic, Study,
};

/// Seconds between the approval of the person and the first sum, in the example.
const TIME_TO_DECIDE: i64 = 2 * 86_400;

/// The name of the invented file. A scene opens it by this name, without a disk.
pub const SALES: &str = "ventas 2025.csv";

/// The name of the invented file of a shop that writes everything as the study does, so that nothing is open.
pub const SHOP: &str = "ventas por día.csv";

/// The name of an invented file that is a picture and no table.
pub const PICTURE: &str = "recibo.png";
/// How a picture of this kind starts.
const PICTURE_START: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

/// The name of the invented file of a market, with more kinds of shops than the study has.
pub const MARKET: &str = "puestos del mercado.csv";
/// What the stands of the market sell, as the market writes it. A later one has fewer rows.
const STANDS: [&str; 26] = [
    "Frutas y verduras",
    "Panadería",
    "Tortillería",
    "Carnicería",
    "Abarrotes",
    "Jugos y licuados",
    "Antojitos",
    "Comida corrida",
    "Dulces típicos",
    "Café de la sierra, tostado y molido en el puesto",
    "Hierbas y especias",
    "Mezcal",
    "Flores",
    "Cerámica",
    "Textiles bordados",
    "Ropa de manta",
    "Sombreros",
    "Huaraches",
    "Bolsas y cinturones de piel",
    "Platería",
    "Joyería de ámbar",
    "Juguetes de madera",
    "Papelería",
    "Reparación de calzado",
    "Artículos religiosos",
    "Otros",
];

/// The name of the invented file with the orders of a workshop: some rows are totals, repeated or cancelled.
pub const ORDERS: &str = "pedidos del taller.csv";

/// The months that the file of the market has.
const MARKET_MONTHS: usize = 4;

/// The invented file with this name, if the example has one. A scene opens it without a disk.
pub fn invented(path: &Path) -> Option<(&'static str, Vec<u8>)> {
    if path == Path::new(SALES) {
        Some((SALES, sales()))
    } else if path == Path::new(SHOP) {
        Some((SHOP, shop()))
    } else if path == Path::new(MARKET) {
        Some((MARKET, market()))
    } else if path == Path::new(ORDERS) {
        Some((ORDERS, orders()))
    } else if path == Path::new(PICTURE) {
        Some((PICTURE, PICTURE_START.to_vec()))
    } else {
        None
    }
}

/// Days of each month of the year of the file.
const DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
/// The month in which the shop was closed.
const CLOSED: usize = 9;

/// What the first study asks for. Every study of the example asks for the same.
pub fn content(title: &str) -> Study {
    let level = |id: &str, label: &str| Level {
        id: id.to_owned(),
        label: label.to_owned(),
    };
    Study {
        format: FORMAT,
        title: title.to_owned(),
        purpose:
            "Saber si las tiendas del centro venden más a cada cliente en los meses de fiesta."
                .to_owned(),
        row: RowUnit::Day,
        first_period: "2025-01".parse().expect("a correct period"),
        last_period: "2025-12".parse().expect("a correct period"),
        fields: vec![
            Field {
                id: "spend".to_owned(),
                label: "Gasto por cliente".to_owned(),
                meaning: "El ticket promedio del día, con impuestos".to_owned(),
                unit: "MXN".to_owned(),
                decimals: 2,
                min: 0,
                max: 500_000,
                combine: Combine::Mean,
                commercial: true,
            },
            Field {
                id: "clients".to_owned(),
                label: "Clientes".to_owned(),
                meaning: "Las personas que compraron ese día".to_owned(),
                unit: "personas".to_owned(),
                decimals: 0,
                min: 0,
                max: 5_000,
                combine: Combine::Sum,
                commercial: false,
            },
        ],
        segments: vec![Segment {
            id: "kind".to_owned(),
            label: "Tipo de tienda".to_owned(),
            levels: vec![
                level("food", "Alimentos y bebidas"),
                level("crafts", "Artesanías"),
                level("clothes", "Ropa y accesorios"),
                level("jewels", "Joyería"),
            ],
        }],
        analysis: Analysis::Benchmark {
            measures: ["spend", "clients"]
                .map(|field| Measure {
                    field: field.to_owned(),
                    statistics: vec![Statistic::Organizations, Statistic::Rows],
                })
                .to_vec(),
        },
        rules: Rules {
            min_organizations: 5,
            min_rows: 3,
            min_group: 20,
            max_rows: 366,
        },
    }
}

/// Everything about one study of the example.
pub fn page(line: StudyLine, group: &GroupView, content: Study, sent: Vec<SentSum>) -> StudyPage {
    let definition = String::from_utf8_lossy(&content.canonical_bytes()).into_owned();
    StudyPage {
        line,
        group_name: group.name.clone(),
        server: group.server.clone(),
        content,
        definition,
        asked: Some(group.members.clone()),
        participants: None,
        approved: sent.first().map(|sum| sum.moment - TIME_TO_DECIDE),
        exposures: vec![
            Exposure::OthersTogether,
            Exposure::MemberList,
            Exposure::Counts,
            Exposure::Rows,
            Exposure::LargeMember,
            Exposure::FewAverages,
            Exposure::FalseCount,
            Exposure::Participation,
            Exposure::Helpers,
        ],
        sent,
    }
}

/// The file of a bakery, as a program for shops writes it: a title above the names of the columns, days before months, a sum after each month, money with its sign, a dash for a day without sales, and a department that the study does not have.
pub fn sales() -> Vec<u8> {
    let mut lines = vec![
        "Ventas Panadería Marisol".to_owned(),
        "Fecha,Departamento,Ticket promedio,Clientes".to_owned(),
    ];
    let mut day_of_year = 0_u32;
    for (month, (name, days)) in MONTHS.iter().zip(DAYS).enumerate() {
        let month = month + 1;
        if month == CLOSED {
            day_of_year += days;
            continue;
        }
        let mut clients_of_month = 0;
        for day in 1..=days {
            day_of_year += 1;
            let department = if day_of_year % 7 == 3 {
                "Bebidas"
            } else {
                "Alimentos"
            };
            // A closed day has no ticket.
            let is_closed = day_of_year % 61 == 5;
            let clients = if is_closed {
                0
            } else {
                36 + day_of_year * 7 % 19
            };
            let cents = 16_000 + day_of_year * 137 % 4_000;
            let ticket = if is_closed {
                "-".to_owned()
            } else {
                format!("${}.{:02}", cents / 100, cents % 100)
            };
            clients_of_month += clients;
            lines.push(format!(
                "{day:02}/{month:02}/2025,{department},{ticket},{clients}"
            ));
        }
        lines.push(format!("Total {name},,,{clients_of_month}"));
    }
    // Programs for shops on Windows write one byte for each letter.
    let text = lines.join("\n");
    text.chars()
        .map(|letter| u8::try_from(u32::from(letter)).expect("a letter of western Europe"))
        .collect()
}

/// The file of a market, with the names that the study uses and one row for each stand that opened on a day. The market has many more kinds of stands than the study has kinds of shops.
pub fn market() -> Vec<u8> {
    let mut lines = vec!["Fecha;Gasto por cliente;Clientes;Tipo de tienda".to_owned()];
    let mut day_of_year = 0_usize;
    for (month, days) in DAYS.iter().take(MARKET_MONTHS).enumerate() {
        let month = month + 1;
        for day in 1..=*days {
            // A stand that is later in the list opens on fewer days.
            let open = STANDS
                .iter()
                .enumerate()
                .filter(|(stand, _)| day_of_year.is_multiple_of(stand + 1));
            for (stand, name) in open {
                let cents = 4_000 + (day_of_year * 137 + stand * 911) % 30_000;
                let clients = 8 + (day_of_year * 7 + stand * 3) % 40;
                lines.push(format!(
                    "2025-{month:02}-{day:02};{}.{:02};{clients};{name}",
                    cents / 100,
                    cents % 100
                ));
            }
            day_of_year += 1;
        }
    }
    lines.join("\n").into_bytes()
}

/// The file of a shop with the names that the study uses, one row for each day. The shop writes its jewels every second day, and none in one month.
fn shop() -> Vec<u8> {
    days(|month, day| {
        let has_jewels = month != CLOSED && day % 2 == 0;
        if has_jewels {
            ("Joyería", 52_000)
        } else {
            ("Artesanías", 16_000)
        }
    })
}

/// The orders of a workshop with the names that the study uses, one row for each day. The program of the workshop adds a total with the date of the last day of each month, writes some days twice and keeps the orders that somebody cancelled.
fn orders() -> Vec<u8> {
    let mut lines = vec!["Fecha;Gasto por cliente;Clientes;Tipo de tienda;Estado".to_owned()];
    let mut day_of_year = 0_u32;
    for (month, (name, days)) in MONTHS.iter().zip(DAYS).enumerate() {
        let month = month + 1;
        let mut clients_of_month = 0;
        for day in 1..=days {
            day_of_year += 1;
            let cents = 24_000 + day_of_year * 137 % 6_000;
            let clients = 12 + day_of_year * 7 % 19;
            clients_of_month += clients;
            let state = if day_of_year % 23 == 7 {
                "Cancelado"
            } else {
                "Entregado"
            };
            let line = format!(
                "2025-{month:02}-{day:02};{}.{:02};{clients};Artesanías;{state}",
                cents / 100,
                cents % 100
            );
            if day_of_year % 73 == 11 {
                lines.push(line.clone());
            }
            lines.push(line);
        }
        lines.push(format!(
            "2025-{month:02}-{days:02};;{clients_of_month};Artesanías;Total {name}"
        ));
    }
    lines.join("\n").into_bytes()
}

/// The numbers of a restaurant. In the month when it was closed it only sold crafts.
pub fn restaurant() -> Vec<u8> {
    days(|month, _| match month {
        CLOSED => ("Artesanías", 16_000),
        _ => ("Alimentos y bebidas", 16_000),
    })
}

/// A table with the names of the study and one row for each day, with the kind of shop and the usual cents of a day.
fn days(kind_of: impl Fn(usize, u32) -> (&'static str, u32)) -> Vec<u8> {
    let mut lines = vec!["Fecha;Gasto por cliente;Clientes;Tipo de tienda".to_owned()];
    let mut day_of_year = 0_u32;
    for (month, days) in DAYS.iter().enumerate() {
        let month = month + 1;
        for day in 1..=*days {
            day_of_year += 1;
            let (kind, usual) = kind_of(month, day);
            let cents = usual + day_of_year * 137 % 4_000;
            let clients = 36 + day_of_year * 7 % 19;
            lines.push(format!(
                "2025-{month:02}-{day:02};{}.{:02};{clients};{kind}",
                cents / 100,
                cents % 100
            ));
        }
    }
    lines.join("\n").into_bytes()
}

impl super::Example {
    /// What every study of the example asks for.
    #[cfg(test)]
    pub fn asked() -> Study {
        content("")
    }
}
