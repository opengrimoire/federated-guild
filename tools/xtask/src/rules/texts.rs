//! The texts that a person reads promise only what the project can prove, and have the same form everywhere.

use super::Problem;

/// The catalog of texts.
const CATALOG: &str = "apps/desktop/src/texts/";
/// Its tests also say what a text cannot have.
const TESTS: &str = "apps/desktop/src/texts/tests.rs";
/// Starts of words that promise more than the project can prove, in both languages.
const PROMISING_STARTS: &[&str] = &["anonym", "guarant", "anónim", "garant", "auditad"];
/// Words that promise more than the project can prove. "Security" alone promises nothing.
const PROMISES: &[&str] = &[
    "audited", "secure", "secured", "securely", "safe", "safely", "seguro", "segura", "seguros",
    "seguras",
];
/// Words of the makers of the program, which the person never reads. `docs/ui.md` has the words that the interface says in their place.
const TECHNICAL: &[&str] = &[
    "federation",
    "node",
    "client",
    "tenant",
    "job",
    "task",
    "round",
    "session",
    "payload",
    "ciphertext",
    "threshold",
    "token",
    "credential",
    "seed",
    "aggregating",
    "federación",
    "nodo",
    "sesión",
    "ronda",
    "umbral",
    "credencial",
    "semilla",
];
/// The same, with more than one word.
const TECHNICAL_PHRASES: &[&str] = &["masked vector", "key material"];
/// Dashes and ellipses, which a text writes in another way.
const REFUSED: &[&str] = &["\u{2013}", "\u{2014}", "\u{2026}", "--", "..."];

/// Tells whether the rule is for a file.
pub fn applies(file: &str) -> bool {
    file.starts_with(CATALOG) && file != TESTS
}

/// Finds the wrong texts of a file.
pub fn check(file: &str, source: &str) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (line, text) in (1..).zip(source.lines()) {
        for text in literals(text) {
            problems.extend(faults(text).map(|fault| Problem {
                file: file.to_owned(),
                line,
                message: format!("{fault}: {text}"),
            }));
        }
    }
    problems
}

/// The texts of one line of code. A text of the catalog is never on two lines.
fn literals(line: &str) -> impl Iterator<Item = &str> {
    let code = if line.trim_start().starts_with("//") {
        ""
    } else {
        line
    };
    // The parts at the odd places are between quotation marks.
    code.split('"').skip(1).step_by(2)
}

/// What is wrong in a text.
fn faults(text: &str) -> impl Iterator<Item = &'static str> {
    let lower = text.to_lowercase();
    let words = || lower.split(|letter: char| !letter.is_alphabetic());
    let has_promise = words().any(|word| {
        PROMISES.contains(&word) || PROMISING_STARTS.iter().any(|start| word.starts_with(start))
    });
    let is_technical = words().any(|word| TECHNICAL.contains(&word))
        || TECHNICAL_PHRASES
            .iter()
            .any(|phrase| lower.contains(phrase));
    [
        (has_promise, "a promise without a proof"),
        (is_technical, "a word of the makers of the program"),
        (
            REFUSED.iter().any(|refused| text.contains(refused)),
            "a dash or an ellipsis",
        ),
        (text.trim() != text, "a space at an end"),
    ]
    .into_iter()
    .filter_map(|(is_wrong, fault)| is_wrong.then_some(fault))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "apps/desktop/src/texts/study.rs";

    #[test]
    fn a_promise_without_a_proof_is_found() {
        for line in [
            r#"note: "Your data is safe", "Tus datos no salen";"#,
            r#"note: "Protected", "Es Anónimo";"#,
            r#"note: "We guarantee it", "Lo hacemos";"#,
            r#"note: "Protected", "Garantizado";"#,
            r#"note: "Protected", "Una conexión segura";"#,
        ] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
    }

    #[test]
    fn a_word_of_the_makers_of_the_program_is_found() {
        for line in [
            r#"note: "The round ended", "El estudio terminó";"#,
            r#"note: "Protected", "El nodo no responde";"#,
            r#"note: "The masked vector left", "Salió";"#,
            r#"note: "Paste the Token", "Pega la invitación";"#,
        ] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
    }

    #[test]
    fn a_wrong_form_is_found() {
        for line in [
            r#"note: "Loading...", "Cargando";"#,
            "note: \"One \u{2014} two\", \"Uno\";",
            r#"note: "One", " uno";"#,
        ] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
    }

    #[test]
    fn an_ordinary_text_is_right() {
        for line in [
            r#"note: "Security", "Seguridad de la red";"#,
            r#"range(low, high): "{low} to {high}", "{low} a {high}";"#,
            r#"note: "Around 5 clients", "Unos 5 clientes en la tienda";"#,
            "// The name is \"safe\" here.",
        ] {
            assert_eq!(check(FILE, line), [], "{line}");
        }
    }

    #[test]
    fn only_the_catalog_has_this_rule() {
        assert!(applies(FILE));
        assert!(!applies(TESTS));
        assert!(!applies("apps/desktop/src/format.rs"));
    }
}
