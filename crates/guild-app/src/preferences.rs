use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// A language of the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// English.
    En,
    /// Spanish.
    Es,
}

/// The colors of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// As the system says.
    #[default]
    System,
    /// Light.
    Light,
    /// Dark.
    Dark,
}

/// A size compared with the usual one, in percent. The interface decides which sizes it offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Percent(pub u16);

impl Default for Percent {
    fn default() -> Self {
        Self(100)
    }
}

/// Where the window was, in pixels of the interface. The screens can be different the next time, so the interface checks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowPlace {
    /// Distance from the left side.
    pub x: i32,
    /// Distance from the top.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
    /// The window fills the screen. The other numbers are its place before that.
    pub is_maximized: bool,
}

/// The choices of the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Without a choice, the interface follows the system.
    pub language: Option<Language>,
    /// The colors.
    pub theme: Theme,
    /// Size of everything.
    pub zoom: Percent,
    /// Size of the text only.
    pub text_size: Percent,
    /// Changes move, in place of being there at once.
    pub motion: bool,
    /// The system tells the person when a study needs something.
    pub notifications: bool,
    /// Where the window was the last time.
    pub window: Option<WindowPlace>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: None,
            theme: Theme::default(),
            zoom: Percent::default(),
            text_size: Percent::default(),
            motion: true,
            notifications: true,
            window: None,
        }
    }
}

/// One choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "name",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Setting {
    /// The language. Without one, the interface follows the system.
    Language(Option<Language>),
    /// The colors.
    Theme(Theme),
    /// The size of everything.
    Zoom(Percent),
    /// The size of the text.
    TextSize(Percent),
    /// Whether changes move.
    Motion(bool),
    /// Whether the system tells about studies.
    Notifications(bool),
    /// Where the window is.
    Window(WindowPlace),
}

impl Preferences {
    /// Changes one choice.
    pub fn choose(&mut self, setting: Setting) {
        match setting {
            Setting::Language(language) => self.language = language,
            Setting::Theme(theme) => self.theme = theme,
            Setting::Zoom(zoom) => self.zoom = zoom,
            Setting::TextSize(size) => self.text_size = size,
            Setting::Motion(motion) => self.motion = motion,
            Setting::Notifications(notifications) => self.notifications = notifications,
            Setting::Window(place) => self.window = Some(place),
        }
    }
}

/// The file with the choices. They are not secret, and the interface needs them before the database is open.
pub(crate) struct PreferenceFile {
    path: PathBuf,
    current: Mutex<Preferences>,
}

/// The largest file that can be one of ours.
const SIZE: u64 = 64 * 1024;

impl PreferenceFile {
    /// Reads the file. A file that is missing or damaged gives the usual choices.
    pub fn open(folder: &Path) -> Self {
        let path = folder.join("preferences.json");
        let current = Self::read(&path).unwrap_or_default();
        Self {
            path,
            current: Mutex::new(current),
        }
    }

    fn read(path: &Path) -> Option<Preferences> {
        let is_small = std::fs::metadata(path).ok()?.len() <= SIZE;
        let bytes = is_small.then(|| std::fs::read(path).ok())??;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn current(&self) -> Preferences {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Preferences> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes one choice and writes the file. A crash leaves the old file or the new one.
    pub fn save(&self, setting: Setting) -> io::Result<()> {
        let mut current = self.lock();
        current.choose(setting);
        let draft = self.path.with_extension("draft");
        let mut file = std::fs::File::create(&draft)?;
        file.write_all(&serde_json::to_vec_pretty(&*current)?)?;
        file.sync_all()?;
        std::fs::rename(&draft, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Folder;

    #[test]
    fn a_choice_is_there_the_next_time_and_a_damaged_file_does_not_stop_the_app() {
        let folder = Folder::new();
        let file = PreferenceFile::open(&folder.0);
        assert_eq!(file.current(), Preferences::default());
        let window = WindowPlace {
            x: -20,
            y: 40,
            width: 1280,
            height: 800,
            is_maximized: true,
        };
        for setting in [
            Setting::Theme(Theme::Dark),
            Setting::Language(Some(Language::Es)),
            Setting::Zoom(Percent(125)),
            Setting::TextSize(Percent(110)),
            Setting::Motion(false),
            Setting::Notifications(false),
            Setting::Window(window),
        ] {
            file.save(setting).unwrap();
        }
        let expected = Preferences {
            language: Some(Language::Es),
            theme: Theme::Dark,
            zoom: Percent(125),
            text_size: Percent(110),
            motion: false,
            notifications: false,
            window: Some(window),
        };
        assert_eq!(PreferenceFile::open(&folder.0).current(), expected);
        std::fs::write(folder.0.join("preferences.json"), "{\"theme\": 3").unwrap();
        let file = PreferenceFile::open(&folder.0);
        assert_eq!(file.current(), Preferences::default());
    }

    #[test]
    fn a_file_from_before_a_setting_existed_still_opens() {
        let folder = Folder::new();
        let old = r#"{ "language": "es", "theme": "dark" }"#;
        std::fs::write(folder.0.join("preferences.json"), old).unwrap();
        let expected = Preferences {
            language: Some(Language::Es),
            theme: Theme::Dark,
            ..Preferences::default()
        };
        assert_eq!(PreferenceFile::open(&folder.0).current(), expected);
    }
}
