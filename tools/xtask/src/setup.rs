//! Prepares a copy of the repository for work: the check of commit messages and the Python packages.

use std::process::Command;

use crate::files;

/// The folder with the programs that Git runs, from the folder of the repository.
const HOOKS: &str = "tools/hooks";
/// The folder of the Python project that checks the statistics.
const PYTHON: &str = "tools/oracle";

/// Tells Git where the hooks are and installs the Python packages of the lock file.
///
/// # Errors
///
/// Fails when Git or `uv` does not start or ends with a problem.
pub fn run() -> Result<(), String> {
    step("git", &["config", "core.hooksPath", HOOKS])?;
    step("uv", &["sync", "--locked", "--project", PYTHON])
}

/// Runs one program in the folder of the repository.
fn step(program: &str, arguments: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(arguments)
        .current_dir(files::root())
        .status()
        .map_err(|error| format!("`{program}` did not start: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "`{program} {}` ended with a problem.",
            arguments.join(" ")
        ))
    }
}
