//! Words with the same meaning in Spanish and English, to suggest a connection. A person always sees the suggestion.

use crate::words;

/// Words that say nothing about the content of a column.
const FILLERS: [&str; 26] = [
    "a", "al", "an", "and", "by", "con", "de", "del", "e", "el", "en", "for", "in", "la", "las",
    "los", "of", "on", "or", "per", "por", "the", "to", "un", "una", "y",
];

/// Each group is one meaning. The words are singular and without accents.
const GROUPS: &[&[&str]] = &[
    &[
        "ingreso",
        "venta",
        "sale",
        "revenue",
        "income",
        "facturacion",
        "turnover",
        "facturado",
    ],
    &["importe", "monto", "amount"],
    &["cost", "costo", "coste"],
    &["gasto", "expense", "egreso", "spending"],
    &["price", "precio", "tarifa", "rate"],
    &["ticket", "boleto"],
    &["customer", "cliente", "client", "comprador", "buyer"],
    &["guest", "huesped"],
    &["visitor", "visitante", "visit", "visita"],
    &[
        "employee",
        "empleado",
        "personal",
        "staff",
        "trabajador",
        "worker",
    ],
    &["night", "noche", "pernocta"],
    &["room", "habitacion", "cuarto"],
    &["occupancy", "ocupacion", "occupied", "ocupada", "ocupado"],
    &["available", "disponible"],
    &["order", "pedido", "orden"],
    &["purchase", "compra"],
    &["transaction", "transaccion", "operacion", "operation"],
    &["product", "producto", "articulo", "item"],
    &["unit", "unidad", "pieza", "piece"],
    &["quantity", "cantidad", "qty", "cant"],
    &["number", "numero", "num", "no", "nro", "count", "conteo"],
    &["hour", "hora"],
    &["day", "dia"],
    &["week", "semana"],
    &["month", "mes"],
    &["year", "ano", "anio", "ejercicio"],
    &["date", "fecha", "periodo", "period"],
    &["average", "promedio", "medio", "media", "mean"],
    &["surface", "superficie", "area"],
    &["energy", "energia", "electricity", "electricidad", "luz"],
    &["water", "agua"],
    &["salary", "salario", "sueldo", "nomina", "payroll", "wage"],
    &["profit", "utilidad", "ganancia", "beneficio"],
    &["margin", "margen"],
    &["discount", "descuento"],
    &["return", "devolucion", "refund"],
    &["advertising", "publicidad", "marketing"],
    &["capacity", "capacidad"],
    &["region", "zona", "zone"],
    &["state", "estado", "provincia", "province"],
    &["city", "ciudad", "municipio", "municipality"],
    &["country", "pais"],
    &["store", "tienda", "shop", "sucursal", "branch", "local"],
    &[
        "type",
        "tipo",
        "category",
        "categoria",
        "class",
        "clase",
        "giro",
    ],
    &["sector", "ramo", "industry", "industria"],
    &["channel", "canal"],
    &["size", "tamano"],
    &["north", "norte"],
    &["south", "sur"],
    &["east", "este", "oriente"],
    &["west", "oeste", "poniente", "occidente"],
    &["center", "centre", "central", "centro"],
    &["northeast", "noreste", "nororiente"],
    &["northwest", "noroeste", "norponiente"],
    &["southeast", "sureste", "suroriente"],
    &["southwest", "suroeste", "surponiente"],
    &["coast", "costa"],
    &["restaurant", "restaurante"],
    &["museum", "museo"],
    &["travel", "viaje", "trip"],
    &["food", "alimento", "comida"],
    &["drink", "bebida", "beverage"],
    &["clothing", "ropa", "clothes"],
    &["small", "pequeno", "pequena", "chico", "chica"],
    &["medium", "mediano", "mediana"],
    &["large", "grande", "big"],
    &["yes", "si"],
    &["other", "otro", "otra"],
];

/// The parts of the dictionary that say when something happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TimeWord {
    Year,
    Month,
    Day,
    Date,
}

/// The words of a text that say something.
pub(crate) fn tokens(text: &str) -> Vec<String> {
    words::plain(text)
        .replace('%', " % ")
        .split_whitespace()
        .filter(|word| !FILLERS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// The word and its singular forms. "Hoteles" loses two letters and "clientes" one, so both are tried.
fn forms(word: &str) -> impl Iterator<Item = &str> {
    let short = |end: &str| word.strip_suffix(end).filter(|stem| stem.len() > 2);
    [Some(word), short("s"), short("es")].into_iter().flatten()
}

fn group(word: &str) -> Option<&'static [&'static str]> {
    let mut groups = GROUPS.iter();
    groups
        .find(|group| forms(word).any(|form| group.contains(&form)))
        .copied()
}

/// Whether two words mean the same.
pub(crate) fn same(one: &str, other: &str) -> bool {
    let same_form = forms(one).any(|form| forms(other).any(|other| form == other));
    same_form || group(one).is_some_and(|group| forms(other).any(|form| group.contains(&form)))
}

/// Whether two texts have words with the same meaning, in any order.
pub(crate) fn equal(one: &[String], other: &[String]) -> bool {
    !one.is_empty()
        && one.len() == other.len()
        && one
            .iter()
            .all(|word| other.iter().any(|other| same(word, other)))
        && other
            .iter()
            .all(|word| one.iter().any(|one| same(word, one)))
}

/// How much two texts have in common, from 0 to 100.
pub(crate) fn likeness(one: &[String], other: &[String]) -> usize {
    let shared = one
        .iter()
        .filter(|word| other.iter().any(|other| same(word, other)))
        .count();
    let all = one.len() + other.len() - shared.min(other.len());
    (shared * 100).checked_div(all).unwrap_or(0)
}

/// What a word says about time.
pub(crate) fn time_word(word: &str) -> Option<TimeWord> {
    let kinds = [
        ("year", TimeWord::Year),
        ("month", TimeWord::Month),
        ("day", TimeWord::Day),
        ("date", TimeWord::Date),
    ];
    let found = kinds.into_iter().find(|(name, _)| same(word, name));
    found.map(|(_, kind)| kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_in_one_group() {
        let words: Vec<_> = GROUPS.iter().copied().flatten().collect();
        let different: std::collections::BTreeSet<_> = words.iter().collect();
        assert_eq!(words.len(), different.len());
    }

    #[test]
    fn compares_words_of_two_languages() {
        let same_text = |one: &str, other: &str| equal(&tokens(one), &tokens(other));
        assert!(same_text("Número de habitaciones", "Number of rooms"));
        assert!(same_text("HOTELES", "Hotel"));
        assert!(same_text("Zona Norte", "north region"));
        assert!(!same_text("Norte", "Sur"));
        assert!(!same_text("Norte", "Noreste"));
        assert!(!same_text("", ""));
        assert_eq!(likeness(&tokens("Ventas netas"), &tokens("Sales")), 50);
        assert_eq!(likeness(&tokens("Folio"), &tokens("Sales")), 0);
        assert_eq!(time_word("año").or(time_word("ano")), Some(TimeWord::Year));
    }
}
