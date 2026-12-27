//! The dialogs for files. They open here and not in the interface, so the interface can never choose a path.

use std::path::PathBuf;

use guild_app::{Fault, Result};
use tauri::async_runtime::channel;
use tauri::{AppHandle, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use crate::window;

/// Every kind of table that a person may try. The core explains the ones that it cannot read.
const TABLES: [&str; 10] = [
    "csv", "txt", "tsv", "tab", "xlsx", "xlsm", "xltx", "xlsb", "xls", "ods",
];

/// Asks for a table. `None` means that the person closed the dialog.
///
/// # Errors
///
/// Fails when the place is not a file of this computer.
pub async fn choose_table(app: &AppHandle) -> Result<Option<PathBuf>> {
    let small = TABLES.map(str::to_owned);
    // Linux distinguishes `VENTAS.CSV` from `ventas.csv`.
    let large = TABLES.map(str::to_uppercase);
    let endings: Vec<&str> = small.iter().chain(&large).map(String::as_str).collect();
    let dialog = file(app).add_filter("Excel, CSV", &endings);
    ask(|answer| dialog.pick_file(answer)).await
}

/// Asks for any file.
///
/// # Errors
///
/// Fails when the place is not a file of this computer.
pub async fn choose_file(app: &AppHandle) -> Result<Option<PathBuf>> {
    let dialog = file(app);
    ask(|answer| dialog.pick_file(answer)).await
}

/// Asks where to save a file, and suggests a name.
///
/// # Errors
///
/// Fails when the place is not on this computer.
pub async fn choose_place(app: &AppHandle, name: &str) -> Result<Option<PathBuf>> {
    let dialog = file(app).set_file_name(plain(name));
    ask(|answer| dialog.save_file(answer)).await
}

fn file(app: &AppHandle) -> FileDialogBuilder<Wry> {
    let dialog = app.dialog().file();
    match window::main(app) {
        Ok(window) => dialog.set_parent(&window),
        Err(_) => dialog,
    }
}

/// Waits for the person without a thread, so the work with the servers continues.
async fn ask(
    open: impl FnOnce(Box<dyn FnOnce(Option<FilePath>) + Send>),
) -> Result<Option<PathBuf>> {
    let (sender, mut answer) = channel(1);
    open(Box::new(move |chosen| {
        // The only receiver waits below.
        let _ = sender.try_send(chosen);
    }));
    let chosen = answer.recv().await.flatten();
    chosen
        .map(|path| path.into_path().map_err(|_| Fault::FileAccess))
        .transpose()
}

/// A title of a study can be part of a name, so every mark that a system does not accept becomes a space.
fn plain(name: &str) -> String {
    let is_refused = |mark: char| mark.is_control() || r#"/\:*?"<>|"#.contains(mark);
    let name: String = name
        .chars()
        .map(|mark| if is_refused(mark) { ' ' } else { mark })
        .collect();
    let words: Vec<&str> = name.split_whitespace().collect();
    words.join(" ").trim_start_matches(['.', ' ']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_never_a_path() {
        assert_eq!(plain("../../etc/passwd"), "etc passwd".to_owned());
        assert_eq!(
            plain("Ventas: ¿cuánto por mes?.csv"),
            "Ventas ¿cuánto por mes .csv"
        );
    }
}
