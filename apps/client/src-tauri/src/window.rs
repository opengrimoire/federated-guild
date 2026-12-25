//! The main window: its theme and the moment when it appears.

use std::time::Duration;

use guild_app::Theme;
use tauri::{AppHandle, Error, Manager, WebviewWindow, WebviewWindowBuilder};

/// Name of the main window in `tauri.conf.json`.
const MAIN: &str = "main";
/// The interface shows the window when its first colors and texts are right. If it never does, the window appears after this time, so that an error is visible.
const LONGEST_WAIT: Duration = Duration::from_secs(3);

/// Creates the main window. It stays hidden until [`show`].
///
/// # Errors
///
/// Fails if the configuration has no main window or the system cannot create it.
pub fn create(app: &AppHandle, theme: Theme) -> tauri::Result<()> {
    let windows = &app.config().app.windows;
    let config = windows.iter().find(|window| window.label == MAIN);
    WebviewWindowBuilder::from_config(app, config.ok_or(Error::WindowNotFound)?)?
        .theme(native(theme))
        .build()?;
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(LONGEST_WAIT);
        // The app may already be closing. Then there is nothing to show.
        let _ = show(&handle);
    });
    Ok(())
}

/// Shows the main window. A second call changes nothing.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn show(app: &AppHandle) -> tauri::Result<()> {
    let window = main(app)?;
    if !window.is_visible()? {
        window.show()?;
        window.set_focus()?;
    }
    Ok(())
}

/// Gives the title bar the theme of the interface.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn set_theme(app: &AppHandle, theme: Theme) -> tauri::Result<()> {
    main(app)?.set_theme(native(theme))
}

fn main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(MAIN).ok_or(Error::WindowNotFound)
}

fn native(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}
