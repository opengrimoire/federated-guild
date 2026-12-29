//! Every promise of the contract with the users names a test, and the test exists.

use std::collections::BTreeSet;

use super::Problem;

/// The contract with the users.
pub const DOCUMENT: &str = "docs/privacy.md";
/// The title of its part with the promises. The tables after it have the tests in their last column.
const SECTION: &str = "## Promises";
/// The first cell of the first row of a table.
const HEADS: &[&str] = &["Promise", "Fact"];
/// The folders with the code that can have such a test.
const CODE: &[&str] = &["crates/", "apps/desktop/src/"];

/// Tells whether a file can have the test of a promise.
pub fn has_tests(file: &str) -> bool {
    file.ends_with(".rs") && CODE.iter().any(|folder| file.starts_with(folder))
}

/// The names of the functions of a file.
pub fn functions(source: &str) -> impl Iterator<Item = &str> {
    let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    source.split("fn ").skip(1).filter_map(move |rest| {
        let end = rest.find(|letter| !is_word(letter))?;
        (end > 0 && rest[end..].starts_with(['(', '<'])).then_some(&rest[..end])
    })
}

/// Finds a promise without a test, and a test that no file has.
pub fn check(document: &str, functions: &BTreeSet<&str>) -> Vec<Problem> {
    let problem = |line: usize, message: String| Problem {
        file: DOCUMENT.to_owned(),
        line,
        message,
    };
    let lines = (1..).zip(document.lines());
    let mut rows = lines.skip_while(|(_, text)| text.trim_end() != SECTION);
    if rows.next().is_none() {
        return vec![problem(1, "no section with the promises".to_owned())];
    }
    let mut problems = Vec::new();
    for (line, text) in rows {
        let Some(cells) = cells(text) else {
            continue;
        };
        let first = cells[0].trim();
        let is_rule = first.chars().all(|letter| letter == '-' || letter == ':');
        if cells.len() < 2 || is_rule || HEADS.contains(&first) {
            continue;
        }
        let tests: Vec<&str> = names(cells[cells.len() - 1]).collect();
        if tests.is_empty() {
            problems.push(problem(line, "a promise without a test".to_owned()));
        }
        let missing = tests.iter().filter(|test| !functions.contains(*test));
        problems.extend(missing.map(|test| {
            problem(
                line,
                format!("a promise with a test that does not exist: {test}"),
            )
        }));
    }
    problems
}

/// The cells of a row of a table.
fn cells(line: &str) -> Option<Vec<&str>> {
    let inside = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    Some(inside.split('|').collect())
}

/// The names that a cell has between backticks.
fn names(cell: &str) -> impl Iterator<Item = &str> {
    let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    // The parts at the odd places are between backticks.
    let marked = cell.split('`').skip(1).step_by(2);
    marked.filter(move |name| !name.is_empty() && name.chars().all(is_word))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "#[test]\nfn stops_it() {}\n\nfn generic<T>(value: T) {}\n";

    fn document(row: &str) -> String {
        format!(
            "# Privacy\n\n| Promise | Tests |\n| --- | --- |\n| Before the part | |\n\n## Promises\n\n| Promise | Tests |\n| --- | --- |\n{row}\n"
        )
    }

    fn problems(document: &str) -> Vec<String> {
        let functions: BTreeSet<&str> = functions(CODE).collect();
        let problems = check(document, &functions);
        problems.iter().map(Problem::to_string).collect()
    }

    #[test]
    fn a_promise_with_a_test_that_exists_is_right() {
        let row = "| The server cannot do it | `stops_it`, `generic` |";
        assert_eq!(problems(&document(row)), [] as [&str; 0]);
    }

    #[test]
    fn a_promise_without_a_test_is_found() {
        for row in [
            "| The server cannot do it | |",
            "| The server cannot do it | stops_it |",
        ] {
            let expected = "docs/privacy.md:11 a promise without a test";
            assert_eq!(problems(&document(row)), [expected], "{row}");
        }
    }

    #[test]
    fn a_test_that_no_file_has_is_found() {
        let row = "| The server cannot do it | `stops_it`, `stops` |";
        let expected = "docs/privacy.md:11 a promise with a test that does not exist: stops";
        assert_eq!(problems(&document(row)), [expected]);
    }

    #[test]
    fn a_later_table_also_needs_its_tests() {
        let more = "\n## What the app says\n\n| Fact | Name | Tests |\n| --- | --- | --- |\n| One can know it | `name` | `nothing` |";
        let row = format!("| The server cannot do it | `stops_it` |{more}");
        let found = problems(&document(&row));
        assert_eq!(found.len(), 1);
        assert!(found[0].ends_with("does not exist: nothing"), "{found:?}");
    }

    #[test]
    fn a_document_without_the_section_is_found() {
        let found =
            problems("# Privacy\n\n| Promise | Tests |\n| --- | --- |\n| One | `stops_it` |\n");
        assert_eq!(found, ["docs/privacy.md:1 no section with the promises"]);
    }

    #[test]
    fn only_the_code_of_the_product_can_have_the_test() {
        assert!(has_tests("crates/guild-member/src/attacks.rs"));
        assert!(has_tests("apps/desktop/src/notify.rs"));
        assert!(!has_tests("tools/xtask/src/rules/promises.rs"));
        assert!(!has_tests("crates/guild-member/Cargo.toml"));
    }
}
