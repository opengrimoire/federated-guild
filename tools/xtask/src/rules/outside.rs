//! A text that a person reads comes from the catalog, so that it exists in every language.

use super::Problem;

/// The interface.
const INTERFACE: &str = "apps/desktop/src/";
/// The catalog, the parts that are not in a release, and the start of the program, which writes to the terminal before it knows the language.
const FREE: &[&str] = &[
    "apps/desktop/src/main.rs",
    "apps/desktop/src/texts/",
    "apps/desktop/src/scenes",
    "apps/desktop/src/testing",
];
/// The tests of a file come after these two lines.
const TESTS: &str = "#[cfg(test)]";
/// A part of the second line.
const MODULE: &str = "mod tests";
/// Code that writes for a developer or for the terminal, where no catalog is open yet.
const FOR_DEVELOPERS: &[&str] = &[
    "eprintln!",
    "expect(",
    "reason = ",
    "panic!",
    "unreachable!",
    "assert!",
    "assert_eq!",
    "#[",
];
/// Names that are the same in every language.
const NAMES: &[&str] = &["Federated Guild", "Source Sans 3"];

/// Tells whether the rule is for a file.
pub fn applies(file: &str) -> bool {
    let is_test = file.contains("/tests/") || file.ends_with("/tests.rs");
    file.starts_with(INTERFACE)
        && file.ends_with(".rs")
        && !is_test
        && !FREE.iter().any(|free| file.starts_with(free))
}

/// Finds the texts of a file that are not in the catalog.
pub fn check(file: &str, source: &str) -> Vec<Problem> {
    let lines: Vec<&str> = source.lines().collect();
    let is_start = |pair: &[&str]| pair[0].trim() == TESTS && pair[1].contains(MODULE);
    let end = lines.windows(2).position(is_start).unwrap_or(lines.len());
    let code = lines.into_iter().take(end);
    let mut problems = Vec::new();
    for (line, code) in (1..).zip(code) {
        let is_for_developers = FOR_DEVELOPERS.iter().any(|sign| code.contains(sign));
        if is_for_developers || code.trim_start().starts_with("//") {
            continue;
        }
        let texts = code.split('"').skip(1).step_by(2);
        problems.extend(texts.filter(|text| is_sentence(text)).map(|text| Problem {
            file: file.to_owned(),
            line,
            message: format!("a text outside the catalog: {text}"),
        }));
    }
    problems
}

/// Tells whether a person would read this: words with a space between them, or a word that starts as a sentence does. A name of the code has neither.
fn is_sentence(text: &str) -> bool {
    if NAMES.contains(&text) {
        return false;
    }
    let letters: Vec<char> = text.chars().collect();
    let has_words = letters.windows(2).any(|pair| {
        (pair[0].is_alphabetic() && pair[1] == ' ') || (pair[0] == ' ' && pair[1].is_alphabetic())
    });
    let starts_as_sentence = matches!(
        letters.as_slice(),
        [first, second, ..] if first.is_uppercase() && second.is_lowercase()
    );
    has_words || starts_as_sentence
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "apps/desktop/src/study/page.rs";

    #[test]
    fn a_text_in_the_code_is_found() {
        for line in [
            r#"div().child("Approve and take part")"#,
            r#"button("save", "Save", cx)"#,
            r#"format!("{low} to {high}")"#,
            r#"let text = if open { "Close" } else { words::open(language) };"#,
        ] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
    }

    #[test]
    fn names_of_the_code_and_words_for_developers_are_right() {
        for line in [
            r#"div().id("open-join").child(words::join(language))"#,
            r#"format!("{}: {}", name, value)"#,
            r#".expect("The window is open")"#,
            r#"#[expect(clippy::cast_precision_loss, reason = "A count of rows is small")]"#,
            r#"// It says "Close the app" there."#,
            r#"const APP_NAME: &str = "Federated Guild";"#,
        ] {
            assert_eq!(check(FILE, line), [], "{line}");
        }
    }

    #[test]
    fn the_tests_of_a_file_are_free() {
        let source = "fn a() {}\n#[cfg(test)]\nmod tests {\n    const A: &str = \"One two\";\n}\n";
        assert_eq!(check(FILE, source), []);
    }

    #[test]
    fn only_the_code_of_a_release_has_this_rule() {
        assert!(applies(FILE));
        for file in [
            "apps/desktop/src/texts/study.rs",
            "apps/desktop/src/scenes/example.rs",
            "apps/desktop/src/scenes.rs",
            "apps/desktop/src/testing.rs",
            "apps/desktop/src/app/tests/path.rs",
            "apps/desktop/src/app/tests.rs",
            "crates/guild-app/src/lib.rs",
        ] {
            assert!(!applies(file), "{file}");
        }
    }
}
