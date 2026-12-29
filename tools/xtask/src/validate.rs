//! Every check of the repository, one after the other, so that a small computer has enough memory.

use std::process::{Command, Stdio};
use std::time::Instant;

use crate::{commits, files, licenses, oracle, rules};

/// The tool that runs Python with the packages of the lock file, and the start of each of its commands.
const UV: &str = "uv";
const PYTHON: [&str; 4] = ["run", "--locked", "--project", "tools/oracle"];
/// The folder with the Python code.
const PYTHON_CODE: &str = "tools/oracle";
/// The options of Clippy that make a warning a failure.
const STRICT: [&str; 3] = ["--", "-D", "warnings"];

/// What a step runs.
enum Work {
    /// Cargo, with these arguments.
    Cargo(&'static [&'static str]),
    /// Tests of Cargo that a name chooses. A name that no test has is a failure.
    Named(&'static [&'static str]),
    /// A tool of the Python project, with these arguments.
    Python(&'static [&'static str]),
    /// Another program of `uv`, with these arguments.
    Uv(&'static [&'static str]),
    /// A check of this program.
    Own(fn() -> Result<(), String>),
}

/// The checks, in the order from the fastest answer to the slowest.
const STEPS: &[(&str, Work)] = &[
    ("Format of Rust", Work::Cargo(&["fmt", "--all", "--check"])),
    (
        "Format of Python",
        Work::Python(&["ruff", "format", "--check", PYTHON_CODE]),
    ),
    ("Rules of the repository", Work::Own(rules::run)),
    ("Commit messages", Work::Own(commits::check_branch)),
    (
        "Clippy",
        Work::Cargo(&["clippy", "--workspace", "--all-targets", "--locked"]),
    ),
    (
        "Clippy with the example pages",
        Work::Cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--all-features",
            "--locked",
        ]),
    ),
    ("Build", Work::Cargo(&["build", "--workspace", "--locked"])),
    (
        "Lint of Python",
        Work::Python(&["ruff", "check", PYTHON_CODE]),
    ),
    (
        "Types of Python",
        Work::Python(&[
            "mypy",
            "--config-file",
            "tools/oracle/pyproject.toml",
            PYTHON_CODE,
        ]),
    ),
    ("Tests", Work::Cargo(&["test", "--workspace", "--locked"])),
    (
        "Studies with real programs",
        Work::Cargo(&[
            "run",
            "--locked",
            "--package",
            "guild-lab",
            "--",
            "federation",
            "--members",
            "6",
        ]),
    ),
    ("Statistics against Python", Work::Own(oracle::run)),
    (
        "The complete path in the app",
        Work::Named(&[
            "test",
            "--locked",
            "--package",
            "federated-guild",
            "--",
            "--ignored",
            "--test-threads",
            "1",
            "path::",
        ]),
    ),
    ("Licenses", Work::Own(licenses::run)),
    (
        "Advisories of Rust",
        Work::Cargo(&["audit", "--deny", "warnings"]),
    ),
    (
        "Advisories of Python",
        Work::Uv(&["audit", "--locked", "--project", PYTHON_CODE]),
    ),
];

/// Runs every check and stops at the first one that fails.
///
/// # Errors
///
/// Fails with the name of the check that failed.
pub fn run() -> Result<(), String> {
    let start = Instant::now();
    for (name, work) in STEPS {
        let step = Instant::now();
        println!("\n== {name}");
        let done = match work {
            Work::Cargo(arguments) => {
                let is_clippy = arguments.first() == Some(&"clippy");
                let strict: &[&str] = if is_clippy { &STRICT } else { &[] };
                program(env!("CARGO"), &[arguments, strict].concat())
            }
            Work::Named(arguments) => {
                named_tests(arguments).and_then(|()| program(env!("CARGO"), arguments))
            }
            Work::Python(arguments) => program(UV, &[&PYTHON, *arguments].concat()),
            Work::Uv(arguments) => program(UV, arguments),
            Work::Own(check) => check(),
        };
        done.map_err(|problem| format!("{problem}\nFailed: {name}"))?;
        println!("== {name}: {} s", step.elapsed().as_secs());
    }
    let seconds = start.elapsed().as_secs();
    println!("\nEvery check passed in {seconds} s.");
    Ok(())
}

/// The end of the line of a test in the list that a test program prints.
const TEST_LINE: &str = ": test";

/// Fails when the name in a command of `cargo test` chooses no test.
/// Cargo passes then, so a test that moved would stop running without a word.
///
/// # Errors
///
/// Fails when the tests do not build, or when none has the name.
pub fn named_tests(arguments: &[&str]) -> Result<(), String> {
    let command = format!("cargo {} --list", arguments.join(" "));
    let output = Command::new(env!("CARGO"))
        .args(arguments)
        .arg("--list")
        .current_dir(files::root())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("`{command}` did not start: {error}"))?;
    if !output.status.success() {
        return Err(format!("`{command}` found a problem."));
    }
    if count_tests(&String::from_utf8_lossy(&output.stdout)) == 0 {
        return Err(format!("`{command}` found no test with this name."));
    }
    Ok(())
}

/// The number of tests in the list of a test program.
fn count_tests(list: &str) -> usize {
    let lines = list.lines();
    lines.filter(|line| line.ends_with(TEST_LINE)).count()
}

/// Runs one program in the folder of the repository.
fn program(name: &str, arguments: &[&str]) -> Result<(), String> {
    let status = Command::new(name)
        .args(arguments)
        .current_dir(files::root())
        .status()
        .map_err(|error| format!("`{name}` did not start: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{name} {}` found a problem.", arguments.join(" ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_does_not_exist_is_a_problem() {
        assert_eq!(program(env!("CARGO"), &["--version"]), Ok(()));
        assert!(program("no-such-program-of-federated-guild", &[]).is_err());
    }

    #[test]
    fn a_name_that_no_test_has_is_seen() {
        let list = "app::tests::path::a_member_takes_part: test\napp::bench: benchmark\n\n1 test, 1 benchmark\n";
        assert_eq!(count_tests(list), 1);
        assert_eq!(count_tests("0 tests, 0 benchmarks\n"), 0);
    }

    #[test]
    fn each_check_has_its_own_name() {
        let mut names: Vec<&str> = STEPS.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), STEPS.len());
    }
}
