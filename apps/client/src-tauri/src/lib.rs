//! The desktop app: a thin layer between the interface and `guild-app`.

mod commands;
mod dialogs;
mod window;

use commands::{ChosenCopy, Follower};
use guild_app::{App, Options};
use tauri::Manager;
use window::Guard;

/// Starts the app and returns when its window closes.
///
/// # Errors
///
/// Returns an error when an argument of the program does not fit, or the window cannot be created.
pub fn run() -> tauri::Result<()> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|handle| {
            let folder = handle.path().app_local_data_dir()?;
            let app = App::new(Options::from_arguments(folder, arguments)?);
            let theme = app.preferences().theme;
            handle.manage(app);
            handle.manage(Follower::default());
            handle.manage(ChosenCopy::default());
            handle.manage(Guard::default());
            window::create(handle.handle(), theme)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::preferences,
            commands::save_setting,
            commands::about,
            commands::show_window,
            commands::follow_closing,
            commands::minimize_window,
            commands::close_window,
            commands::follow_overview,
            commands::look,
            commands::read_invitation,
            commands::join,
            commands::create_group,
            commands::invite,
            commands::invitation,
            commands::make_copy,
            commands::choose_copy,
            commands::restore,
            commands::start_draft,
            commands::check_draft,
            commands::propose,
            commands::study,
            commands::decline,
            commands::stop,
            commands::start,
            commands::withdraw,
            commands::sent_numbers,
            commands::result,
            commands::export_result,
            commands::export_numbers,
            commands::open_file,
            commands::file,
            commands::answer,
            commands::planned_numbers,
            commands::approve,
        ])
        .run(tauri::generate_context!())
}
