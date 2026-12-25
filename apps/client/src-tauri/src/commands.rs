//! Commands of the interface. Each one calls one function of `guild-app`.

use std::sync::{Mutex, PoisonError};

use guild_app::{About, App, Overview, Preferences, Result, Setting};
use tauri::async_runtime::{JoinHandle, spawn};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::window;

/// The task that sends each new overview to the interface.
#[derive(Default)]
pub struct Follower(Mutex<Option<JoinHandle<()>>>);

#[tauri::command]
pub fn preferences(app: State<'_, App>) -> Preferences {
    app.preferences()
}

#[tauri::command]
pub fn save_setting(handle: AppHandle, app: State<'_, App>, setting: Setting) -> Result<()> {
    if let Setting::Theme(theme) = setting {
        // Only the title bar would keep the old theme.
        let _ = window::set_theme(&handle, theme);
    }
    app.save_setting(setting)
}

#[tauri::command]
pub fn about(app: State<'_, App>) -> About {
    app.about()
}

#[tauri::command]
pub fn show_window(handle: AppHandle) {
    // Without a window there is nobody who can see an error.
    let _ = window::show(&handle);
}

/// Sends the overview now and after each change. A page that loads again takes the place of the last one.
#[tauri::command]
pub async fn follow_overview(
    app: State<'_, App>,
    follower: State<'_, Follower>,
    channel: Channel<Overview>,
) -> Result<()> {
    let mut overview = app.follow().await?;
    let task = spawn(async move {
        loop {
            let current = overview.borrow_and_update().clone();
            if channel.send(current).is_err() || overview.changed().await.is_err() {
                return;
            }
        }
    });
    let last = follower
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(task);
    if let Some(last) = last {
        last.abort();
    }
    Ok(())
}

#[tauri::command]
pub async fn look(app: State<'_, App>) -> Result<()> {
    app.look().await;
    Ok(())
}
