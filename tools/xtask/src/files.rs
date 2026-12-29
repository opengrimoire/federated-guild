//! The files of the repository.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The folder of the repository.
pub fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.ancestors().nth(2).unwrap_or(here).to_owned()
}

/// Paths of the files that Git has or would add, from the folder of the repository.
///
/// # Errors
///
/// Fails if Git does not answer.
pub fn all() -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(root())
        .output()
        .map_err(|error| format!("Git did not start: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let names = String::from_utf8_lossy(&output.stdout);
    // A file that is deleted and not committed is still in the list.
    let exists = |name: &&str| root().join(name).is_file();
    Ok(names.lines().filter(exists).map(str::to_owned).collect())
}

/// The text of a file.
///
/// # Errors
///
/// Fails if it cannot be read as text.
pub fn read(name: &str) -> Result<String, String> {
    std::fs::read_to_string(root().join(name)).map_err(|error| format!("{name}: {error}"))
}
