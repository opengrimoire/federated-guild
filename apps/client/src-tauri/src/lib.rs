//! The desktop app: a thin layer between the interface and the member runtime.

/// Starts the app and returns when its window closes.
///
/// # Errors
///
/// Returns an error when the window cannot be created.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default().run(tauri::generate_context!())
}
