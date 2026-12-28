//! The desktop app of Federated Guild.

// On Windows, no console opens next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code, reason = "the screens that use every part are not all here")]

mod app;
mod assets;
mod copies;
mod file;
mod format;
mod groups;
mod history;
mod parts;
mod propose;
mod result;
#[cfg(any(test, feature = "scenes"))]
mod scenes;
mod studies;
mod study;
#[cfg(test)]
mod testing;
mod texts;
mod theme;
mod work;

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;

use gpui::{App, AppContext};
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
    let end = Rc::new(Cell::new(ExitCode::SUCCESS));
    let at_end = end.clone();
    // It returns when the last window is closed.
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| start(work, at_end, cx));
    engine.close();
    end.get()
}

/// The options of the command line, with the usual data folder of this system.
fn options() -> Result<Options, String> {
    let folder = dirs::data_local_dir().ok_or("This system has no folder for the data of apps")?;
    Options::from_arguments(folder.join(APP_ID), std::env::args_os().skip(1))
}

/// Opens the window. `end` gets the exit code of a program without one.
fn start(work: Work, end: Rc<Cell<ExitCode>>, cx: &mut App) {
    cx.set_app_identity(APP_ID, APP_NAME);
    cx.set_global(work);
    if let Err(error) = load_fonts(cx) {
        eprintln!("The font was not loaded: {error}");
    }
    app::choices::start(cx);
    app::keys::bind(cx);
    parts::bind(cx);
    cx.on_text_scale_factor_change(App::refresh_windows)
        .detach();
    let options = app::place::options(app::choices::choices(cx).window, cx);
    let window = cx.open_window(options, |window, cx| cx.new(|cx| Shell::new(window, cx)));
    cx.spawn(async move |cx| match window.await {
        Ok(_) => cx.update(|cx| cx.activate(true)),
        Err(error) => {
            eprintln!("The window did not open: {error}");
            end.set(ExitCode::FAILURE);
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
