//! The commands of the laboratory.

use std::process::ExitCode;

use guild_lab::Scenario;
use guild_lab::bridge;
use guild_lab::checks;
use guild_lab::demo::{self, Role};
use guild_lab::files;
use guild_lab::measure::{self, Settings};
use guild_lab::oracle;

const HELP: &str = "Usage: guild-lab COMMAND

Commands:
  measure [--seeds NUMBER] [--threads NUMBER]  Measures when a federation helps
  federation [--members NUMBER] [--seed NUMBER] [--only NAME]
                                               Runs complete studies with real programs
  files                                        Connects difficult files and shows the help that each needs
  demo [region|shops|offices] [--role member|administrator] [--seed NUMBER] --app FILE
                                               Opens the desktop app in a local group with simulated organizations
  bridge [region|shops|offices] [--role member|administrator] [--seed NUMBER]
                                               Does the same for a browser test, with lines of JSON
  oracle                                       Prints cases for tools/oracle as JSON";

/// Reads options such as `--seeds 200`. Every option has a number.
fn number(options: &[String], name: &str, default: u64) -> Result<u64, String> {
    let Some(position) = options.iter().position(|option| option == name) else {
        return Ok(default);
    };
    let value = options
        .get(position + 1)
        .and_then(|value| value.parse().ok());
    value.ok_or_else(|| format!("{name} needs a number"))
}

fn measure(options: &[String]) -> Result<(), String> {
    let settings = Settings {
        seeds: number(options, "--seeds", 200)?,
        threads: usize::try_from(number(options, "--threads", 2)?).map_err(|it| it.to_string())?,
    };
    if settings.seeds == 0 || settings.threads == 0 {
        return Err("The numbers must be larger than zero".to_owned());
    }
    println!("Seeds for each combination: {}", settings.seeds);
    measure::survival(settings)
        .and_then(|()| measure::noise(settings))
        .and_then(|()| measure::models(settings))
        .map_err(|error| format!("{error:?}"))
}

fn federation(options: &[String]) -> Result<(), String> {
    let settings = checks::Settings {
        members: usize::try_from(number(options, "--members", 30)?).map_err(|it| it.to_string())?,
        seed: number(options, "--seed", 1)?,
    };
    let only = options.iter().position(|option| option == "--only");
    let only = only.and_then(|position| options.get(position + 1));
    checks::run(settings, only.map(String::as_str)).map_err(|error| error.to_string())
}

/// The text after a name such as `--role`.
fn text<'a>(options: &'a [String], name: &str) -> Option<&'a str> {
    let position = options.iter().position(|option| option == name)?;
    options.get(position + 1).map(String::as_str)
}

fn demonstration(options: &[String]) -> Result<demo::Settings, String> {
    let scenario = match options.first().filter(|first| !first.starts_with("--")) {
        None => Scenario::Shops,
        Some(name) => Scenario::ALL
            .into_iter()
            .find(|scenario| scenario.name() == name)
            .ok_or_else(|| format!("There is no scenario {name}"))?,
    };
    let role = text(options, "--role").unwrap_or("member");
    Ok(demo::Settings {
        scenario,
        role: Role::from_name(role).ok_or_else(|| format!("There is no role {role}"))?,
        seed: number(options, "--seed", 1)?,
    })
}

fn show(options: &[String]) -> Result<(), String> {
    let program = text(options, "--app").ok_or("--app needs the file of the desktop app")?;
    wait(demo::run(demonstration(options)?, program.as_ref()))
}

fn answer_lines(options: &[String]) -> Result<(), String> {
    wait(bridge::run(demonstration(options)?))
}

/// Works until the end of a task.
fn wait(
    task: impl Future<Output = Result<(), Box<dyn std::error::Error + Send + Sync>>>,
) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(task).map_err(|error| error.to_string())
}

fn print_cases() -> Result<(), String> {
    let cases = oracle::cases().map_err(|error| format!("{error:?}"))?;
    serde_json::to_writer(std::io::stdout().lock(), &cases).map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.split_first() {
        Some((command, options)) if command == "measure" => measure(options),
        Some((command, options)) if command == "federation" => federation(options),
        Some((command, [])) if command == "files" => files::run(),
        Some((command, options)) if command == "demo" => show(options),
        Some((command, options)) if command == "bridge" => answer_lines(options),
        Some((command, [])) if command == "oracle" => print_cases(),
        _ => Err(HELP.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
