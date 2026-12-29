//! Saves an image of each scene. `cargo xtask shots` starts it.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{AppContext, HeadlessAppContext, px, size};
use guild_app::{Language, Percent, Preferences, Theme};

use super::{SCENES, Scene, Stage};
use crate::assets::Assets;

/// The folder of the images.
const FOLDER: &str = "GUILD_SHOTS";
/// The only scene to save.
const ONLY: &str = "GUILD_SCENE";
const WIDTHS: [f32; 3] = [480.0, 800.0, 1280.0];
const HEIGHT: f32 = 900.0;
/// Another height for the window, to see the end of a long page.
const OTHER_HEIGHT: &str = "GUILD_SHOT_HEIGHT";
/// Everything twice as large, as with the largest text of the system.
const LARGE: Percent = Percent(200);

/// The looks of each scene, with a name for the file. The large one needs only one theme, and Spanish has the longer words.
fn looks() -> Vec<(String, Preferences)> {
    let languages = [("en", Language::En), ("es", Language::Es)];
    let themes = [("light", Theme::Light), ("dark", Theme::Dark)];
    let mut looks = Vec::new();
    for (language_name, language) in languages {
        for (theme_name, theme) in themes {
            let look = Preferences {
                language: Some(language),
                theme,
                ..Preferences::default()
            };
            looks.push((format!("{theme_name}-{language_name}"), look));
        }
    }
    let large = Preferences {
        language: Some(Language::Es),
        theme: Theme::Light,
        zoom: LARGE,
        ..Preferences::default()
    };
    looks.push(("light-es-large".to_owned(), large));
    looks
}

fn save(
    scene: &'static Scene,
    look: Preferences,
    width: f32,
    path: PathBuf,
) -> Result<(), Box<dyn Error>> {
    let letters = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(letters, Arc::new(Assets), || {
        gpui_platform::current_headless_renderer()
    });
    cx.update(|cx| scene.prepare(look, cx))?;
    let height = match std::env::var(OTHER_HEIGHT) {
        Ok(height) => height.parse()?,
        Err(_) => HEIGHT,
    };
    let window = cx.open_window(size(px(width), px(height)), |window, cx| {
        let stage = Stage::new(scene, window, cx);
        cx.new(|_| stage)
    })?;
    cx.run_until_parked();
    // What waits for its first size is right in the next frame.
    for _ in 0..2 {
        cx.update_window(window.into(), |_, window, _| window.refresh())?;
        cx.run_until_parked();
    }
    let image = cx.capture_screenshot(window.into())?;
    image.save(path)?;
    Ok(())
}

#[test]
#[ignore = "it saves images for a person and checks nothing"]
fn save_the_images() {
    let folder = PathBuf::from(std::env::var_os(FOLDER).expect("the folder of the images"));
    let only = std::env::var(ONLY).ok();
    let scenes = SCENES
        .iter()
        .filter(|scene| only.as_deref().is_none_or(|only| only == scene.name));
    let mut saved = 0;
    for scene in scenes {
        for (look, preferences) in looks() {
            for width in WIDTHS {
                let name = format!("{}-{width}-{look}.png", scene.name);
                save(scene, preferences.clone(), width, folder.join(name)).unwrap();
                saved += 1;
            }
        }
    }
    assert!(saved > 0, "no scene has this name");
}
