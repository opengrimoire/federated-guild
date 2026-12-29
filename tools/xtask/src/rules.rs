//! The rules that neither the compiler nor Clippy knows.

mod colors;
mod outside;
mod packages;
mod promises;
mod texts;

use std::collections::BTreeSet;
use std::fmt;

use crate::files;

/// One broken rule, with its place.
#[derive(Debug, PartialEq, Eq)]
pub struct Problem {
    file: String,
    line: usize,
    message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{} {}", self.file, self.line, self.message)
    }
}

/// Tells whether a rule is for a file.
type Applies = fn(&str) -> bool;
/// Finds the problems of a file with its content.
type Check = fn(&str, &str) -> Vec<Problem>;

/// Every rule about the content of one file.
const RULES: &[(Applies, Check)] = &[
    (colors::applies, colors::check),
    (outside::applies, outside::check),
    (packages::applies, packages::check),
    (texts::applies, texts::check),
];

/// Checks every file.
///
/// # Errors
///
/// Fails with the list of the broken rules.
pub fn run() -> Result<(), String> {
    let mut problems = Vec::new();
    let mut code = Vec::new();
    for file in files::all()? {
        let rules = RULES.iter().filter(|(applies, _)| applies(&file));
        let rules: Vec<&Check> = rules.map(|(_, check)| check).collect();
        let has_tests = promises::has_tests(&file);
        if rules.is_empty() && !has_tests {
            continue;
        }
        let source = files::read(&file)?;
        for check in rules {
            problems.extend(check(&file, &source));
        }
        if has_tests {
            code.push(source);
        }
    }
    let functions: BTreeSet<&str> = code
        .iter()
        .flat_map(|source| promises::functions(source))
        .collect();
    problems.extend(promises::check(
        &files::read(promises::DOCUMENT)?,
        &functions,
    ));
    if problems.is_empty() {
        println!("Rules: no problem");
        return Ok(());
    }
    let lines: Vec<String> = problems.iter().map(Problem::to_string).collect();
    Err(lines.join("\n"))
}
