//! Example states of the app, for images, for tests and for checks from outside. The app that ships does not have them.

mod controls;
mod example;
#[cfg(all(test, target_os = "linux"))]
mod images;
#[cfg(test)]
mod walk;

use std::io;
use std::str::FromStr;

use gpui::{AnyView, App, AppContext, Context, IntoElement, Render, Window};
use guild_app::{Fault, Language, Percent, Preferences, Theme};

pub use example::Example;
#[cfg(test)]
pub use example::Start;
#[cfg(not(test))]
use example::Start;

use crate::app::route::View;
use crate::app::{Shell, choices};
use crate::assets::Assets;
use crate::work::Work;

/// The option that asks for a scene in place of the app.
const OPTION: &str = "--scene";

/// An example state.
struct Scene {
    name: &'static str,
    /// What the core knows.
    start: fn() -> Start,
    open: fn(&mut Window, &mut App) -> AnyView,
}

/// The whole app, as it is after its start.
const fn app(name: &'static str, start: fn() -> Start) -> Scene {
    Scene {
        name,
        start,
        open: |window, cx| cx.new(|cx| Shell::new(window, cx)).into(),
    }
}

/// The whole app with a view on the page.
macro_rules! at {
    ($name:literal, $start:expr, $view:expr) => {
        Scene {
            name: $name,
            start: || $start,
            open: |window, cx| {
                let shell = cx.new(|cx| Shell::new(window, cx));
                shell.update(cx, |shell, cx| shell.open($view, cx));
                shell.into()
            },
        }
    };
}

/// All scenes. The name is the one of the image.
const SCENES: &[Scene] = &[
    Scene {
        name: "controls",
        start: || Start::Empty,
        open: |window, cx| cx.new(|cx| controls::Controls::new(window, cx)).into(),
    },
    app("studies", || Start::Usual),
    app("studies-empty", || Start::Empty),
    app("studies-offline", || Start::Offline),
    app("studies-loading", || Start::Loading),
    app("studies-lost", || Start::Fault(Fault::KeyMissing)),
    app("studies-locked", || Start::FaultOnce(Fault::Keyring)),
    app("studies-damaged", || Start::Fault(Fault::DamagedData)),
    app("studies-newer", || Start::Fault(Fault::OtherVersion)),
    app("studies-open-twice", || Start::Fault(Fault::AlreadyOpen)),
    at!("groups", Start::Usual, View::Groups),
    at!("history", Start::Usual, View::History),
];

impl Scene {
    fn named(name: &str) -> Option<&'static Self> {
        SCENES.iter().find(|scene| scene.name == name)
    }

    /// Prepares the program for this scene, before it has a window.
    fn prepare(&self, preferences: Preferences, cx: &mut App) -> io::Result<()> {
        cx.set_global(Work::example(Example::new((self.start)(), preferences))?);
        if let Err(error) = crate::assets::load_fonts(cx) {
            eprintln!("The font was not loaded: {error}");
        }
        choices::start(cx);
        crate::app::keys::bind(cx);
        crate::parts::bind(cx);
        Ok(())
    }
}

/// The content of the window of a scene.
struct Stage(AnyView);

impl Stage {
    fn new(scene: &Scene, window: &mut Window, cx: &mut App) -> Self {
        Self((scene.open)(window, cx))
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The page of the controls does not do it.
        choices::set_sizes(window, cx);
        self.0.clone()
    }
}

/// Opens the scene that the command line asks for. Without one it answers `false`.
pub fn show() -> bool {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [option, name, options @ ..] = arguments.as_slice() else {
        return false;
    };
    if option != OPTION {
        return false;
    }
    let asked = Scene::named(name)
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
