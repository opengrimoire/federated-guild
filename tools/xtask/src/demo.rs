//! Starts the app beside a server and 19 simulated organizations on this computer.

use std::path::PathBuf;
use std::process::Command;

use crate::files;

/// The package of the desktop app. Its program has the same name.
const APP: &str = "federated-guild";
/// The package with the server and the simulated organizations.
const LAB: &str = "guild-lab";

/// Builds the app and the simulated group, and returns when a person closes the app.
///
/// `options` go to the command `demo` of `guild-lab`: the scenario, the role and the seed.
///
/// # Errors
///
/// Fails when a program cannot be built or started, or when the demonstration ends with a problem.
pub fn run(options: &[&str]) -> Result<(), String> {
    let build = Command::new(env!("CARGO"))
        .args(["build", "--locked", "--package", APP, "--package", LAB])
        .current_dir(files::root())
        .status()
        .map_err(|error| format!("The build did not start: {error}"))?;
    if !build.success() {
        return Err("The app was not built.".to_owned());
    }
    let demo = Command::new(program(LAB)?)
        .arg("demo")
        .args(options)
        .arg("--app")
        .arg(program(APP)?)
        .current_dir(files::root())
        .status()
        .map_err(|error| format!("The demonstration did not start: {error}"))?;
    if demo.success() {
        Ok(())
    } else {
        Err("The demonstration ended with a problem.".to_owned())
    }
}

/// The path of a program of this workspace. Cargo puts it beside this one, because both have the same profile.
fn program(name: &str) -> Result<PathBuf, String> {
    let own = std::env::current_exe()
        .map_err(|error| format!("This program does not know its own place: {error}"))?;
    let folder = own
        .parent()
        .ok_or("This program has no folder around it.")?;
    Ok(folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
}
