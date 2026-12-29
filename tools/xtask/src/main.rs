//! The checks and the tools of this repository. `cargo xtask <name>` runs one.

mod demo;
mod files;
mod rules;
mod shots;

use std::process::ExitCode;

const USAGE: &str = "Usage: cargo xtask <name>

  rules          Checks the rules of the repository
  shots [SCENE]  Saves an image of each example state of the app in target/shots
  demo [region|shops|offices] [--role member|administrator] [--seed NUMBER]
                 Starts the app beside a local server and 19 simulated organizations";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let done = match arguments.as_slice() {
        ["rules"] => rules::run(),
        ["shots"] => shots::run(None),
        ["shots", scene] => shots::run(Some(scene)),
        ["demo", options @ ..] => demo::run(options),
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
