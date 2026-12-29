//! The checks and the tools of this repository. `cargo xtask <name>` runs one.

mod commits;
mod demo;
mod files;
mod licenses;
mod oracle;
mod package;
mod rules;
mod setup;
mod shots;
mod validate;

use std::process::ExitCode;

const USAGE: &str = "Usage: cargo xtask <name>

  validate       Runs every check, one after the other
  setup          Prepares this copy: the check of commit messages and the Python packages
  rules          Checks the rules of the repository
  commit-message [FILE]
                 Checks the commit messages of this branch, or the one that Git wrote in a file
  licenses       Checks the licenses of the Rust packages and the Python packages
  oracle         Compares the statistics with the ones of other programs, in Python
  shots [SCENE]  Saves an image of each example state of the app in target/shots
  package [deb|rpm|installer]
                 Builds the app for release and makes its packages in the folder `packages` of the build
  demo [region|shops|offices] [--role member|administrator] [--seed NUMBER]
                 Starts the app beside a local server and 19 simulated organizations";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let done = match arguments.as_slice() {
        ["validate"] => validate::run(),
        ["setup"] => setup::run(),
        ["rules"] => rules::run(),
        ["commit-message"] => commits::check_branch(),
        ["commit-message", file] => commits::check_file(file),
        ["licenses"] => licenses::run(),
        ["oracle"] => oracle::run(),
        ["shots"] => shots::run(None),
        ["shots", scene] => shots::run(Some(scene)),
        ["demo", options @ ..] => demo::run(options),
        ["package", kinds @ ..] => package::run(kinds),
        _ => Err(USAGE.to_owned()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}
