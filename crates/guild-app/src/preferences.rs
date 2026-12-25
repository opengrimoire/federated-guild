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

/// The choices of the person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Without a choice, the interface follows the system.
    pub language: Option<Language>,
    /// The colors.
    pub theme: Theme,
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
    /// The language.
    Language(Language),
    /// The colors.
    Theme(Theme),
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
        match setting {
            Setting::Language(language) => current.language = Some(language),
            Setting::Theme(theme) => current.theme = theme,
        }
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
        file.save(Setting::Theme(Theme::Dark)).unwrap();
        file.save(Setting::Language(Language::Es)).unwrap();
        let expected = Preferences {
            language: Some(Language::Es),
            theme: Theme::Dark,
        };
        assert_eq!(PreferenceFile::open(&folder.0).current(), expected);
        std::fs::write(folder.0.join("preferences.json"), "{\"theme\": 3").unwrap();
        let file = PreferenceFile::open(&folder.0);
        assert_eq!(file.current(), Preferences::default());
    }
}
