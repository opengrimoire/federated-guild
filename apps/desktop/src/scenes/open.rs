//! Opens one scene in a window, from the command line.

use std::str::FromStr;

use gpui::{App, AppContext};
use guild_app::{Language, Percent, Preferences, Theme};

use super::{SCENES, Scene, Stage};
use crate::assets::Assets;

/// The option that asks for a scene in place of the app.
const OPTION: &str = "--scene";

/// Opens the scene that the command line asks for. Without one it answers `false`.
pub fn show() -> bool {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [option, name, options @ ..] = arguments.as_slice() else {
        return false;
    };
    if option != OPTION {
        return false;
    }
    let asked = named(name)
        .ok_or_else(|| {
            let names: Vec<&str> = SCENES.iter().map(|scene| scene.name).collect();
            format!("The scenes are: {}", names.join(", "))
        })
        .and_then(|scene| Ok((scene, preferences(options)?)));
    match asked {
        Ok((scene, preferences)) => gpui_platform::application()
            .with_assets(Assets)
            .run(move |cx| start(scene, preferences, cx)),
        Err(problem) => eprintln!("{problem}"),
    }
    true
}

fn named(name: &str) -> Option<&'static Scene> {
    SCENES.iter().find(|scene| scene.name == name)
}

/// How the scene looks, from the options after its name.
fn preferences(options: &[String]) -> Result<Preferences, String> {
    let mut preferences = Preferences {
        language: Some(Language::En),
        ..Preferences::default()
    };
    for option in options.chunks(2) {
        let [key, value] = option else {
            return Err(format!("{} has no value", option.concat()));
        };
        let unknown = || format!("{key} cannot be {value}");
        let percent = || u16::from_str(value).map(Percent).map_err(|_| unknown());
        match (key.as_str(), value.as_str()) {
            ("--theme", "light") => preferences.theme = Theme::Light,
            ("--theme", "dark") => preferences.theme = Theme::Dark,
            ("--language", "en") => preferences.language = Some(Language::En),
            ("--language", "es") => preferences.language = Some(Language::Es),
            ("--text", _) => preferences.text_size = percent()?,
            ("--zoom", _) => preferences.zoom = percent()?,
            _ => return Err(unknown()),
        }
    }
    Ok(preferences)
}

fn start(scene: &'static Scene, preferences: Preferences, cx: &mut App) {
    if let Err(error) = scene.prepare(preferences, cx) {
        eprintln!("The scene did not start: {error}");
        return cx.quit();
    }
    let options = crate::app::place::options(None, cx);
    let window = cx.open_window(options, move |window, cx| {
        let stage = Stage::new(scene, window, cx);
        cx.new(|_| stage)
    });
    cx.spawn(async move |cx| {
        if let Err(error) = window.await {
            eprintln!("The window did not open: {error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
