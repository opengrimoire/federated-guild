//! The desktop app of Federated Guild.

// On Windows, no console opens next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code, reason = "the screens that use every part are not all here")]

mod app;
mod assets;
mod format;
mod parts;
#[cfg(feature = "scenes")]
mod scenes;
#[cfg(test)]
mod testing;
mod texts;
mod theme;
mod work;

use std::process::ExitCode;

use gpui::{App, AppContext, WindowOptions};
use guild_app::Options;

use app::Shell;
use assets::{Assets, load_fonts};
use work::{Engine, Work};

/// Identifier of the app for the system. It is also the name of its data folder.
const APP_ID: &str = "org.opengrimoire.guild";
/// Name of the app for the system.
const APP_NAME: &str = "Federated Guild";
/// Exit code of a program that does not understand its arguments.
const WRONG_ARGUMENTS: u8 = 2;

fn main() -> ExitCode {
    #[cfg(feature = "scenes")]
    if scenes::show() {
        return ExitCode::SUCCESS;
    }
    let options = match options() {
        Ok(options) => options,
        Err(problem) => {
            eprintln!("{problem}");
            return ExitCode::from(WRONG_ARGUMENTS);
        }
    };
    let engine = match Engine::new(options) {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("The program did not start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let work = engine.work();
    // It returns when the last window is closed.
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| start(work, cx));
    engine.close();
    ExitCode::SUCCESS
}

/// The options of the command line, with the usual data folder of this system.
fn options() -> Result<Options, String> {
    let folder = dirs::data_local_dir().ok_or("This system has no folder for the data of apps")?;
    Options::from_arguments(folder.join(APP_ID), std::env::args_os().skip(1))
}

fn start(work: Work, cx: &mut App) {
    cx.set_app_identity(APP_ID, APP_NAME);
    cx.set_global(work);
    if let Err(error) = load_fonts(cx) {
        eprintln!("The font was not loaded: {error}");
    }
    app::choices::start(cx);
    parts::field::bind(cx);
    cx.on_text_scale_factor_change(App::refresh_windows)
        .detach();
    let options = WindowOptions {
        app_id: Some(APP_ID.to_owned()),
        ..WindowOptions::default()
    };
    let window = cx.open_window(options, |window, cx| cx.new(|cx| Shell::new(window, cx)));
    cx.spawn(async move |cx| {
        if let Err(error) = window.await {
            eprintln!("The window did not open: {error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
