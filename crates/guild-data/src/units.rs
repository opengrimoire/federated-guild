//! Units that a text says: currencies, percent, thousands and millions.

use std::collections::BTreeSet;

use crate::words;

const UNITS: [(&str, &str); 25] = [
    ("%", "%"),
    ("percent", "%"),
    ("porcentaje", "%"),
    ("mxn", "MXN"),
    ("mxp", "MXN"),
    ("usd", "USD"),
    ("dlls", "USD"),
    ("dolar", "USD"),
    ("dolares", "USD"),
    ("dollar", "USD"),
    ("dollars", "USD"),
    ("eur", "EUR"),
    ("euro", "EUR"),
    ("euros", "EUR"),
    ("€", "EUR"),
    ("gbp", "GBP"),
    ("libras", "GBP"),
    ("cop", "COP"),
    ("ars", "ARS"),
    ("clp", "CLP"),
    ("pen", "PEN"),
    ("soles", "PEN"),
    ("cad", "CAD"),
    ("brl", "BRL"),
    ("reales", "BRL"),
];

const FACTORS: [(&str, &str); 8] = [
    ("miles", "1000"),
    ("thousand", "1000"),
    ("thousands", "1000"),
    ("millon", "1000000"),
    ("millones", "1000000"),
    ("million", "1000000"),
    ("millions", "1000000"),
    ("mdp", "1000000"),
];

/// The units of a text.
pub(crate) fn of(text: &str) -> BTreeSet<&'static str> {
    let plain = words::plain(text).replace('%', " % ");
    let known = |word: &str| UNITS.iter().find(|(name, _)| *name == word);
    let mut units: BTreeSet<_> = plain
        .split(' ')
        .filter_map(known)
        .map(|(_, unit)| *unit)
        .collect();
    // The comparison of words takes signs away.
    if text.contains('€') {
        units.insert("EUR");
    }
    units
}

/// The factor of a text such as "miles de pesos".
pub(crate) fn factor(text: &str) -> Option<&'static str> {
    let plain = words::plain(text);
    let known = |word: &str| FACTORS.iter().find(|(name, _)| *name == word);
    plain.split(' ').find_map(known).map(|(_, factor)| *factor)
}

/// Whether a word says only the unit or the factor of a number.
pub(crate) fn is_unit_word(word: &str) -> bool {
    let factors = FACTORS.iter().map(|(name, _)| name);
    let mut words = UNITS.iter().map(|(name, _)| name).chain(factors);
    is_peso(word) || words.any(|name| *name == word)
}

fn is_peso(word: &str) -> bool {
    matches!(word, "peso" | "pesos")
}

/// Whether a unit is a currency.
pub(crate) fn is_money(unit: &str) -> bool {
    unit.contains('$')
        || of(unit).iter().any(|unit| *unit != "%")
        || words::plain(unit).split(' ').any(is_peso)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_units_in_names() {
        assert_eq!(of("Ingresos (USD)"), BTreeSet::from(["USD"]));
        assert_eq!(of("%Ocupación"), BTreeSet::from(["%"]));
        assert_eq!(of("Venta €"), BTreeSet::from(["EUR"]));
        assert_eq!(of("Ingresos"), BTreeSet::new());
        assert_eq!(factor("Ventas (miles de pesos)"), Some("1000"));
        assert_eq!(factor("Familiares"), None);
        assert!(is_money("pesos") && is_money("MXN") && !is_money("%"));
    }
}
