//! Texts of moments, of distances in time and of periods.

use super::texts;

texts! {
    month_of(month, year): label "{month} {year}", "{month} de {year}";
    short_month_of(month, year): label "{month} {year}", "{month} {year}";
    quarter_of(quarter, year): label "Q{quarter} {year}", "Trimestre {quarter} de {year}";
    day_of(day, month, year): label "{month} {day}, {year}", "{day} de {month} de {year}";
    near_day_of(day, month): label "{month} {day}", "{day} de {month}";
    at_one(day, time): label "{day} at {time}", "{day} a la {time}";
    at(day, time): label "{day} at {time}", "{day} a las {time}";
    morning(time): label "{time} AM", "{time} a.m.";
    afternoon(time): label "{time} PM", "{time} p.m.";
    in_minutes #(): label "in 1 minute", "in {count} minutes"; "dentro de 1 minuto", "dentro de {count} minutos";
    in_hours #(): label "in 1 hour", "in {count} hours"; "dentro de 1 hora", "dentro de {count} horas";
    in_days #(): label "in 1 day", "in {count} days"; "dentro de 1 día", "dentro de {count} días";
    minutes_ago #(): label "1 minute ago", "{count} minutes ago"; "hace 1 minuto", "hace {count} minutos";
    hours_ago #(): label "1 hour ago", "{count} hours ago"; "hace 1 hora", "hace {count} horas";
    days_ago #(): label "1 day ago", "{count} days ago"; "hace 1 día", "hace {count} días";
    minutes_to_decide #(): label "1 minute to decide", "{count} minutes to decide"; "1 minuto para decidir", "{count} minutos para decidir";
    hours_to_decide #(): label "1 hour to decide", "{count} hours to decide"; "1 hora para decidir", "{count} horas para decidir";
    days_to_decide #(): label "1 day to decide", "{count} days to decide"; "1 día para decidir", "{count} días para decidir";
    range_of(first, last): line "{first} to {last}", "{first} a {last}";
    range(first, last): line "from {first} to {last}", "de {first} a {last}";
    two(one, other): given "{one} and {other}", "{one} y {other}";
    two_before_i(one, other): given "{one} and {other}", "{one} e {other}";
    many(some, last): given "{some}, and {last}", "{some} y {last}";
    many_before_i(some, last): given "{some}, and {last}", "{some} e {last}";
}

/// The months of a year. Spanish writes them with a small letter.
pub fn months(language: super::Language) -> &'static [&'static str; 12] {
    match language {
        super::Language::En => &[
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        super::Language::Es => &[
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
        ],
    }
}

/// The months of a year for a small place, such as the axis of a chart.
pub fn short_months(language: super::Language) -> &'static [&'static str; 12] {
    match language {
        super::Language::En => &[
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ],
        super::Language::Es => &[
            "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
        ],
    }
}
