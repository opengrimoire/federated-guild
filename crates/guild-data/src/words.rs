//! Words in Spanish and English: comparison without accents, months, totals and missing values.

/// Small letters without accents. Everything that is not a letter or a digit becomes one space.
pub(crate) fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for letter in text.chars().flat_map(char::to_lowercase) {
        let letter = match letter {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            // Accents that are their own characters.
            '\u{300}'..='\u{36f}' => continue,
            letter if letter.is_alphanumeric() || letter == '%' => letter,
            _ => ' ',
        };
        if letter != ' ' || !(plain.is_empty() || plain.ends_with(' ')) {
            plain.push(letter);
        }
    }
    plain.truncate(plain.trim_end().len());
    plain
}

/// The number of a month from its name or its short name, without accents.
pub(crate) fn month(word: &str) -> Option<i8> {
    let month = match word {
        "enero" | "january" | "ene" | "jan" => 1,
        "febrero" | "february" | "feb" => 2,
        "marzo" | "march" | "mar" => 3,
        "abril" | "april" | "abr" | "apr" => 4,
        "mayo" | "may" => 5,
        "junio" | "june" | "jun" => 6,
        "julio" | "july" | "jul" => 7,
        "agosto" | "august" | "ago" | "aug" => 8,
        "septiembre" | "setiembre" | "september" | "sep" | "sept" | "set" => 9,
        "octubre" | "october" | "oct" => 10,
        "noviembre" | "november" | "nov" => 11,
        "diciembre" | "december" | "dic" | "dec" => 12,
        _ => return None,
    };
    Some(month)
}

/// Words of a date that say nothing about the day.
pub(crate) fn is_date_filler(word: &str) -> bool {
    const FILLERS: [&str; 31] = [
        "de",
        "del",
        "of",
        "the",
        "lunes",
        "martes",
        "miercoles",
        "jueves",
        "viernes",
        "sabado",
        "domingo",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
        "lun",
        "mie",
        "jue",
        "vie",
        "sab",
        "dom",
        "mon",
        "tue",
        "wed",
        "thu",
        "fri",
        "sat",
        "sun",
    ];
    FILLERS.contains(&word)
}

/// How much a text looks like the label of a total.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Total {
    /// The text is only the word.
    Certain,
    /// The text starts with the word, for example "Total enero" or "Total Fitness".
    Possible,
}

pub(crate) fn total(text: &str) -> Option<Total> {
    const CERTAIN: [&str; 11] = [
        "total",
        "totales",
        "totals",
        "subtotal",
        "subtotales",
        "sub total",
        "suma",
        "sumas",
        "gran total",
        "grand total",
        "total general",
    ];
    const STARTS: [&str; 8] = [
        "total ",
        "totales ",
        "subtotal ",
        "sub total ",
        "suma ",
        "gran total ",
        "grand total ",
        "acumulado ",
    ];
    // Most texts of a file are not totals, so look at the first letter before anything else.
    let first = text.trim_start_matches(|letter: char| !letter.is_alphanumeric());
    if !first.starts_with(['t', 'T', 's', 'S', 'g', 'G', 'a', 'A']) {
        return None;
    }
    let text = plain(first);
    if CERTAIN.contains(&text.as_str()) {
        return Some(Total::Certain);
    }
    let possible = STARTS.iter().any(|start| text.starts_with(start));
    possible.then_some(Total::Possible)
}

/// Words that say that a sale did not happen in the end.
const CANCELLED: [&str; 16] = [
    "cancelado",
    "cancelada",
    "cancelled",
    "canceled",
    "anulado",
    "anulada",
    "annulled",
    "void",
    "devuelto",
    "devuelta",
    "devolucion",
    "returned",
    "refund",
    "refunded",
    "reembolso",
    "reembolsado",
];

/// Whether a text says that a sale did not happen in the end.
pub(crate) fn is_cancelled(text: &str) -> bool {
    CANCELLED.contains(&plain(text).as_str())
}

/// Whether the name of a column asks if a sale was cancelled, for example "Cancelada" or "Fecha de cancelación".
pub(crate) fn asks_cancelled(name: &str) -> bool {
    const NOUNS: [&str; 2] = ["cancelacion", "cancellation"];
    const FILLERS: [&str; 11] = [
        "es", "fue", "esta", "is", "was", "fecha", "date", "dia", "day", "de", "of",
    ];
    let name = plain(name);
    let is_cancelled = |word: &&str| CANCELLED.contains(word) || NOUNS.contains(word);
    let mut others = name.split(' ').filter(|word| !is_cancelled(word));
    name.split(' ').any(|word| is_cancelled(&word)) && others.all(|word| FILLERS.contains(&word))
}

/// Whether a text is a clear no.
pub(crate) fn is_no(text: &str) -> bool {
    matches!(plain(text).as_str(), "no" | "n" | "false" | "falso")
}

/// Whether a text says that there is no value. A cell of only `#` hides a number that did not fit in its column, so it is not missing.
pub(crate) fn is_missing(text: &str) -> bool {
    const MISSING: [&str; 20] = [
        "",
        "na",
        "n a",
        "nd",
        "n d",
        "sd",
        "s d",
        "sin dato",
        "sin datos",
        "sin informacion",
        "no disponible",
        "no aplica",
        "no data",
        "not available",
        "null",
        "nulo",
        "none",
        "nan",
        "pendiente",
        "pending",
    ];
    let is_hidden = !text.is_empty() && text.bytes().all(|byte| byte == b'#');
    !is_hidden && text.len() <= 20 && MISSING.contains(&plain(text).as_str())
}

/// Whether a text is only a dash. It means zero in the format of accountants, and nothing in other files.
pub(crate) fn is_dash(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= 3
        && text.chars().all(|letter| matches!(letter, '-' | '–' | '—'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_without_accents_and_signs() {
        assert_eq!(
            plain("  Año_de   OPERACIÓN (2024) "),
            "ano de operacion 2024"
        );
        assert_eq!(plain("Regio\u{301}n"), "region");
        assert_eq!(plain("% ocupación"), "% ocupacion");
    }

    #[test]
    fn finds_totals_and_missing_values() {
        assert_eq!(total("TOTAL:"), Some(Total::Certain));
        assert_eq!(total("** Gran total **"), Some(Total::Certain));
        assert_eq!(total("Total enero"), Some(Total::Possible));
        assert_eq!(total("Totalmente"), None);
        assert_eq!(total("Hotel Total"), None);
        for text in ["N/A", "#N/A", "s/d", "Sin información", "?"] {
            assert!(is_missing(text), "{text}");
        }
        assert!(!is_missing("0") && !is_missing("####"));
        assert!(is_dash("-") && !is_dash("-1"));
    }

    #[test]
    fn finds_columns_that_ask_for_cancelled_sales() {
        for name in [
            "Cancelada",
            "¿Fue cancelado?",
            "Fecha de cancelación",
            "is_refunded",
        ] {
            assert!(asks_cancelled(name), "{name}");
        }
        for name in ["", "Fecha", "Ventas canceladas", "Monto reembolsado"] {
            assert!(!asks_cancelled(name), "{name}");
        }
    }
}
