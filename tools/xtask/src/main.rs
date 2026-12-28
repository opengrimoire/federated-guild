//! The checks and the tools of this repository. `cargo xtask <name>` runs one.

mod files;
mod rules;
mod shots;

use std::process::ExitCode;

const USAGE: &str = "Usage: cargo xtask <name>

  rules          Checks the rules of the repository
  shots [SCENE]  Saves an image of each example state of the app in target/shots";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let done = match arguments.as_slice() {
        ["rules"] => rules::run(),
        ["shots"] => shots::run(None),
        ["shots", scene] => shots::run(Some(scene)),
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
