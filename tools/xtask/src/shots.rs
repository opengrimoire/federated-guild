//! Saves an image of each example state of the app, for a person to look at.

use std::process::Command;

use crate::{files, validate};

/// The folder of the images. Git ignores it.
const FOLDER: &str = "target/shots";
/// The package of the desktop app.
const APP: &str = "federated-guild";
/// The command of Cargo for the test that draws the images.
const TEST: [&str; 8] = [
    "test",
    "--locked",
    "--package",
    APP,
    "--",
    "--ignored",
    "--exact",
    "scenes::images::save_the_images",
];
/// Runs a command with the highest number of open files that the system permits.
/// Each image keeps files open, and all scenes together need more than the usual limit of a shell.
const WITH_MORE_FILES: [&str; 3] = ["-c", "ulimit -n \"$(ulimit -Hn)\" && exec \"$@\"", "sh"];

/// Saves the images of all scenes, or of one.
///
/// # Errors
///
/// Fails when the folder cannot be made or the app cannot draw the images.
pub fn run(scene: Option<&str>) -> Result<(), String> {
    if !cfg!(target_os = "linux") {
        return Err(
            "Images need Linux, because GPUI draws without a window only there.".to_owned(),
        );
    }
    let folder = files::root().join(FOLDER);
    std::fs::create_dir_all(&folder).map_err(|error| format!("No folder for images: {error}"))?;
    validate::named_tests(&TEST)?;
    let mut tests = Command::new("sh");
    tests
        .args(WITH_MORE_FILES)
        .arg(env!("CARGO"))
        .args(TEST)
        .current_dir(files::root())
        .env("GUILD_SHOTS", &folder);
    if let Some(scene) = scene {
        tests.env("GUILD_SCENE", scene);
    }
    let status = tests
        .status()
        .map_err(|error| format!("The images did not start: {error}"))?;
    if !status.success() {
        return Err("Some images were not saved.".to_owned());
    }
    println!("The images are in {}", folder.display());
    Ok(())
}
