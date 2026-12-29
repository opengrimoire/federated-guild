//! Compares the statistics of the product with the ones of `statsmodels` and `scikit-learn`.
//!
//! `guild-lab` writes its numbers, and the Python program reads them and calculates the same with the other libraries.

use std::process::{Command, Stdio};

use crate::files;

/// The package that writes the numbers of the product.
const LAB: &str = "guild-lab";
/// The folder of the Python project, and its program.
const PROJECT: &str = "tools/oracle";
const PROGRAM: &str = "tools/oracle/oracle.py";
/// The tool that runs Python with the packages of the lock file.
const UV: &str = "uv";

/// Runs the comparison.
///
/// # Errors
///
/// Fails when a program does not start, or when one of both ends with a problem.
pub fn run() -> Result<(), String> {
    let mut lab = Command::new(env!("CARGO"));
    lab.args(["run", "--quiet", "--locked", "--package", LAB, "--"])
        .arg("oracle")
        .current_dir(files::root());
    let mut python = Command::new(UV);
    python
        .args(["run", "--locked", "--project", PROJECT, PROGRAM])
        .current_dir(files::root());
    match pipe(lab, python)? {
        (true, true) => Ok(()),
        (false, _) => Err("The product did not write its numbers.".to_owned()),
        (true, false) => Err("The numbers of the product are not the ones of Python.".to_owned()),
    }
}

/// Gives the output of a program to another one, and tells whether each ended well.
fn pipe(mut writer: Command, mut reader: Command) -> Result<(bool, bool), String> {
    let mut writer = writer
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("The first program did not start: {error}"))?;
    let output = writer
        .stdout
        .take()
        .ok_or("The first program has no output.")?;
    // When the reader does not start, the command drops its end, and the writer stops alone.
    let reader = reader.stdin(Stdio::from(output)).status();
    let writer = writer
        .wait()
        .map_err(|error| format!("The first program did not end: {error}"))?;
    let reader = reader.map_err(|error| format!("The second program did not start: {error}"))?;
    Ok((writer.success(), reader.success()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cargo is the only program that every computer with these tests has.
    fn cargo(argument: &str) -> Command {
        let mut command = Command::new(env!("CARGO"));
        command
            .arg(argument)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    #[test]
    fn both_programs_must_end_well() {
        assert_eq!(
            pipe(cargo("--version"), cargo("--version")),
            Ok((true, true))
        );
        assert_eq!(
            pipe(cargo("--version"), cargo("--no-such-option")),
            Ok((true, false))
        );
        assert_eq!(
            pipe(cargo("--no-such-option"), cargo("--version")),
            Ok((false, true))
        );
    }

    #[test]
    fn a_program_that_does_not_exist_is_a_problem() {
        let missing = Command::new("no-such-program-of-federated-guild");
        assert!(pipe(cargo("--version"), missing).is_err());
    }
}
