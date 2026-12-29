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

/// Tells whether a line marks the function after it as a test, as `#[test]` and `#[tokio::test(...)]` do.
fn is_test_mark(line: &str) -> bool {
    let Some(mark) = line.strip_prefix("#[") else {
        return false;
    };
    let path = mark.split(['(', ']']).next().unwrap_or_default();
    path.rsplit("::").next() == Some("test")
}

/// The file with the checks that `guild-lab` runs with real programs. They are functions in a list, not tests of Cargo.
const LAB: &str = "crates/guild-lab/src/checks.rs";
/// The start and the end of that list.
const LIST: (&str, &str) = ("const CHECKS", "];");

/// Tells whether a letter can be in a name.
fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// The name of the function that a line starts, if it starts one.
fn function(line: &str) -> Option<&str> {
    let rest = line.split("fn ").nth(1)?;
    let end = rest.find(|letter| !is_word(letter))?;
    (end > 0 && rest[end..].starts_with(['(', '<'])).then_some(&rest[..end])
}

/// The names in a file that can prove a promise.
pub fn functions<'a>(file: &str, source: &'a str) -> Vec<&'a str> {
    let mut names: Vec<&str> = tests(source).collect();
    if file == LAB {
        names.extend(listed(source));
    }
    names
}

/// The functions of the file of `guild-lab` that its list of checks names.
fn listed(source: &str) -> impl Iterator<Item = &str> {
    let after = source.split_once(LIST.0).map_or("", |(_, after)| after);
    let list = after.split_once(LIST.1).map_or("", |(list, _)| list);
    let words: BTreeSet<&str> = list.split(|letter| !is_word(letter)).collect();
    let lines = source
        .lines()
        .filter(|line| !line.starts_with(char::is_whitespace));
    lines
        .filter_map(function)
        .filter(move |name| words.contains(name))
}

/// The names of the tests of a file. A function with the right name that is not a test proves nothing.
fn tests(source: &str) -> impl Iterator<Item = &str> {
    let mut is_test = false;
    source.lines().filter_map(move |line| {
        let line = line.trim_start();
        // Other marks and comments can stand between the mark of a test and its function.
        if line.starts_with("#[") || line.starts_with("//") {
            is_test |= is_test_mark(line);
            return None;
        }
        if !std::mem::take(&mut is_test) {
            return None;
        }
        function(line)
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
            // Markdown shows such a line as a row, so its promise would pass without a test.
            if text.trim_start().starts_with('|') {
                problems.push(problem(line, "a row of a table without its end".to_owned()));
            }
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

    const CODE: &str = "#[test]\nfn stops_it() {}\n\n#[tokio::test(flavor = \"multi_thread\")]\n#[ignore = \"slow\"]\n// A note.\nasync fn generic<T>() {}\n\nfn helper() {}\n\n#[derive(Debug)]\nfn derived() {}\n";

    fn document(row: &str) -> String {
        format!(
            "# Privacy\n\n| Promise | Tests |\n| --- | --- |\n| Before the part | |\n\n## Promises\n\n| Promise | Tests |\n| --- | --- |\n{row}\n"
        )
    }

    fn problems(document: &str) -> Vec<String> {
        let functions: BTreeSet<&str> = tests(CODE).collect();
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
    fn a_function_that_is_not_a_test_proves_nothing() {
        for name in ["helper", "derived"] {
            let row = format!("| The server cannot do it | `{name}` |");
            let expected =
                format!("docs/privacy.md:11 a promise with a test that does not exist: {name}");
            assert_eq!(problems(&document(&row)), [expected]);
        }
    }

    #[test]
    fn a_check_of_the_lab_counts_only_from_its_list() {
        let source = "fn leaks(settings: Settings) {}\n\nfn helper() {}\n\nconst CHECKS: [(&str, Check); 2] = [\n    (\"leaks\", leaks),\n    (\"rollback\", |settings| false_failure(settings, false)),\n];\n\nfn false_failure(settings: Settings, is_one: bool) {}\n\npub fn run(settings: Settings) {}\n";
        assert_eq!(functions(LAB, source), ["leaks", "false_failure"]);
        assert_eq!(
            functions("crates/guild-lab/src/demo.rs", source),
            [] as [&str; 0]
        );
    }

    #[test]
    fn a_row_without_its_end_is_found() {
        let row = "| The server cannot do it | `nothing`";
        let expected = "docs/privacy.md:11 a row of a table without its end";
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
