//! Units that a text says: currencies, percent, thousands and millions.

use std::collections::BTreeSet;

use crate::words;

const UNITS: [(&str, &str); 27] = [
    ("%", "%"),
    ("percent", "%"),
    ("porcentaje", "%"),
    ("mxn", "MXN"),
    ("mxp", "MXN"),
    ("usd", "USD"),
    ("dlls", "USD"),
    ("mdd", "USD"),
    ("pesos", "pesos"),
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

/// Signs of currencies. The longest comes first.
const SIGNS: [(&str, &str); 6] = [
    ("mxn$", "MXN"),
    ("mx$", "MXN"),
    ("us$", "USD"),
    ("€", "EUR"),
    ("£", "GBP"),
    ("$", "$"),
];

/// Currencies that use the sign `$`.
pub(crate) const DOLLARS: [&str; 7] = ["MXN", "USD", "COP", "ARS", "CLP", "CAD", "BRL"];
/// Currencies that are called pesos.
const PESOS: [&str; 4] = ["MXN", "COP", "ARS", "CLP"];

/// Words for a power of ten.
const POWERS: [(&str, i32); 9] = [
    ("miles", 3),
    ("thousand", 3),
    ("thousands", 3),
    ("millon", 6),
    ("millones", 6),
    ("million", 6),
    ("millions", 6),
    ("mdp", 6),
    ("mdd", 6),
];

/// The units of a text.
pub(crate) fn of(text: &str) -> BTreeSet<&'static str> {
    // The comparison of words takes signs away, so they are read first.
    let mut rest = text.to_lowercase();
    let mut signs = BTreeSet::new();
    for (sign, unit) in SIGNS {
        if rest.contains(sign) {
            signs.insert(unit);
            rest = rest.replace(sign, " ");
        }
    }
    let plain = words::plain(&rest).replace('%', " % ");
    let known = |word: &str| UNITS.iter().find(|(name, _)| *name == word);
    let mut units: BTreeSet<_> = plain
        .split(' ')
        .filter_map(known)
        .map(|(_, unit)| *unit)
        .collect();
    units.extend(signs);
    // "$" and "pesos" next to the code of a currency say nothing more.
    if units.iter().any(|unit| DOLLARS.contains(unit)) {
        units.remove("$");
    }
    if units.iter().any(|unit| PESOS.contains(unit)) {
        units.remove("pesos");
    }
    units
}

/// The units of a file that do not agree with the units of a study.
pub(crate) fn strange(
    found: &BTreeSet<&'static str>,
    wanted: &BTreeSet<&'static str>,
) -> Vec<&'static str> {
    let has = |unit: &str, names: &[&str]| names.contains(&unit);
    let is_part = |general: &str, unit: &str| match general {
        "$" => unit == "pesos" || has(unit, &DOLLARS),
        "pesos" => has(unit, &PESOS),
        _ => false,
    };
    let agrees = |unit: &str| {
        (wanted.iter()).any(|other| unit == *other || is_part(unit, other) || is_part(other, unit))
    };
    found.iter().copied().filter(|unit| !agrees(unit)).collect()
}

/// The power of ten of a text such as "miles de pesos". It is zero when the text says nothing.
pub(crate) fn power(text: &str) -> i32 {
    let plain = words::plain(text);
    let known = |word: &str| POWERS.iter().find(|(name, _)| *name == word);
    let power = plain.split(' ').find_map(known);
    power.map_or(0, |(_, power)| *power)
}

/// The factor that a power of ten means.
pub(crate) fn factor(power: i32) -> String {
    let zeros = |count: u32| "0".repeat(count as usize);
    match power {
        0.. => format!("1{}", zeros(power.unsigned_abs())),
        _ => format!("0.{}1", zeros(power.unsigned_abs() - 1)),
    }
}

/// Whether a word says only the unit or the factor of a number.
pub(crate) fn is_unit_word(word: &str) -> bool {
    let powers = POWERS.iter().map(|(name, _)| name);
    let mut words = UNITS.iter().map(|(name, _)| name).chain(powers);
    is_peso(word) || words.any(|name| *name == word)
}

fn is_peso(word: &str) -> bool {
    matches!(word, "peso" | "pesos")
}

/// Whether a unit is a currency.
pub(crate) fn is_money(unit: &str) -> bool {
    of(unit).iter().any(|unit| *unit != "%") || words::plain(unit).split(' ').any(is_peso)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_units_in_names() {
        assert_eq!(of("Ingresos (USD)"), BTreeSet::from(["USD"]));
        assert_eq!(of("%Ocupación"), BTreeSet::from(["%"]));
        assert_eq!(of("Venta €"), BTreeSet::from(["EUR"]));
        assert_eq!(of("Ingresos US$"), BTreeSet::from(["USD"]));
        assert_eq!(of("Ventas MDD"), BTreeSet::from(["USD"]));
        assert_eq!(of("Ventas ($)"), BTreeSet::from(["$"]));
        assert_eq!(of("$ MXN, pesos"), BTreeSet::from(["MXN"]));
        assert_eq!(of("Ingresos"), BTreeSet::new());
        assert!(is_money("pesos") && is_money("MXN") && is_money("$") && !is_money("%"));
    }

    #[test]
    fn finds_powers_in_names() {
        let powers = [
            ("Ventas (miles de pesos)", 3),
            ("Ventas MDD", 6),
            ("Familiares", 0),
        ];
        for (text, expected) in powers {
            assert_eq!(power(text), expected, "{text}");
        }
        assert_eq!([factor(3), factor(-3)], ["1000", "0.001"]);
    }

    #[test]
    fn a_general_sign_agrees_with_its_currencies() {
        let strange = |found: &str, wanted: &str| strange(&of(found), &of(wanted));
        for (found, wanted) in [("$", "MXN"), ("pesos", "$"), ("MXN", "pesos"), ("", "EUR")] {
            assert!(strange(found, wanted).is_empty(), "{found} {wanted}");
        }
        assert_eq!(strange("$", "EUR"), ["$"]);
        assert_eq!(strange("USD", "pesos"), ["USD"]);
        assert_eq!(strange("$", ""), ["$"]);
        assert_eq!(strange("MXN %", "%"), ["MXN"]);
    }
}
