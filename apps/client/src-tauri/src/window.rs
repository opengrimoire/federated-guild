//! The main window: its theme and the moment when it appears.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use guild_app::{App, Theme};
use tauri::ipc::Channel;
use tauri::{
    AppHandle, Error, Manager, UserAttentionType, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

/// Name of the main window in `tauri.conf.json`.
const MAIN: &str = "main";
/// The interface shows the window when its first colors and texts are right. If it never does, the window appears after this time, so that an error is visible.
const LONGEST_WAIT: Duration = Duration::from_secs(3);

/// Asks the interface before the window closes.
#[derive(Default)]
pub struct Guard(Mutex<Option<Channel<()>>>);

impl Guard {
    /// Asks this page from now on. A page that loads again takes the place of the last one.
    pub fn follow(&self, page: Channel<()>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(page);
    }

    /// Tells whether somebody can answer.
    fn ask(&self) -> bool {
        let page = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        page.as_ref().is_some_and(|page| page.send(()).is_ok())
    }
}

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
        .build()?
        .on_window_event({
            let app = app.clone();
            move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event
                    && app.state::<App>().needs_computer()
                    && app.state::<Guard>().ask()
                {
                    api.prevent_close();
                }
            }
        });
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

/// The main window.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(MAIN).ok_or(Error::WindowNotFound)
}

fn native(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// Hides the window in the list of the system. The work continues.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn minimize(app: &AppHandle) -> tauri::Result<()> {
    main(app)?.minimize()
}

/// Closes the window without a question, and the app ends.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn close(app: &AppHandle) -> tauri::Result<()> {
    main(app)?.destroy()
}

/// Marks the window in the list of the system until the person looks at it.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn call_attention(app: &AppHandle) -> tauri::Result<()> {
    let window = main(app)?;
    if !window.is_focused()? {
        window.request_user_attention(Some(UserAttentionType::Informational))?;
    }
    Ok(())
}
