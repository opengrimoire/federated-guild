//! The rules that neither the compiler nor Clippy knows.

mod colors;
mod outside;
mod packages;
mod promises;
mod space;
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

/// Every rule about the content of one file, with what it looks at.
const RULES: &[(&str, Applies, Check)] = &[
    ("colors", colors::applies, colors::check),
    (
        "texts outside the catalogs",
        outside::applies,
        outside::check,
    ),
    ("packages", packages::applies, packages::check),
    ("space", space::applies, space::check),
    ("words", texts::applies, texts::check),
];

/// Checks every file.
///
/// # Errors
///
/// Fails with the list of the broken rules.
pub fn run() -> Result<(), String> {
    let mut problems = Vec::new();
    let mut code = Vec::new();
    let mut used = BTreeSet::new();
    for file in files::all()? {
        let rules = RULES.iter().filter(|(_, applies, _)| applies(&file));
        let rules: Vec<&Check> = rules
            .map(|(name, _, check)| {
                used.insert(*name);
                check
            })
            .collect();
        let has_tests = promises::has_tests(&file);
        if rules.is_empty() && !has_tests {
            continue;
        }
        let source = files::read(&file)?;
        for check in rules {
            problems.extend(check(&file, &source));
        }
        if has_tests {
            code.push((file, source));
        }
    }
    // A rule without a file checks nothing, and it would still say that all is well.
    if let Some((name, ..)) = RULES.iter().find(|(name, ..)| !used.contains(name)) {
        return Err(format!(
            "The rule about {name} found no file. Did its folder move?"
        ));
    }
    if code.is_empty() {
        return Err("No file can have the test of a promise. Did the code move?".to_owned());
    }
    let functions: BTreeSet<&str> = code
        .iter()
        .flat_map(|(file, source)| promises::functions(file, source))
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
