//! The desktop app: a thin layer between the interface and `guild-app`.

mod commands;
mod window;

use commands::Follower;
use guild_app::{App, Options};
use tauri::Manager;

/// Starts the app and returns when its window closes.
///
/// # Errors
///
/// Returns an error when an argument of the program does not fit, or the window cannot be created.
pub fn run() -> tauri::Result<()> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    tauri::Builder::default()
        .setup(|handle| {
            let folder = handle.path().app_local_data_dir()?;
            let app = App::new(Options::from_arguments(folder, arguments)?);
            let theme = app.preferences().theme;
            handle.manage(app);
            handle.manage(Follower::default());
            window::create(handle.handle(), theme)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::preferences,
            commands::save_setting,
            commands::about,
            commands::show_window,
            commands::follow_overview,
            commands::look,
        ])
        .run(tauri::generate_context!())
}
