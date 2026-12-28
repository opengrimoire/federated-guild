//! The dialogs of the system for files. Only this module and the core see a path. A screen gets the name of the file.

use std::path::PathBuf;

use gpui::{App, PathPromptOptions, SharedString};
use guild_app::Fault;
use zeroize::Zeroizing;

use super::Work;

/// A file that the person chose. It has no `Debug`, so no message can show where it is.
#[derive(Clone)]
pub struct Chosen {
    path: PathBuf,
    name: SharedString,
}

impl Chosen {
    fn new(path: PathBuf) -> Self {
        let name = path.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned().into();
        Self { path, name }
    }

    /// An invented file for a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn example(name: &str) -> Self {
        Self::new(name.into())
    }

    /// The name of the file, without its folder.
    pub fn name(&self) -> SharedString {
        self.name.clone()
    }
}

/// The system did not open its dialog. On Linux this happens without a portal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoDialog;

/// Asks the person for one file. The answer is nothing when the person closes the dialog.
pub fn choose_file(cx: &App) -> impl Future<Output = Result<Option<Chosen>, NoDialog>> + use<> {
    let answer = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    async move {
        // The error of the system can name a path, so it stays here.
        let paths = answer.await.map_err(|_| NoDialog)?.map_err(|_| NoDialog)?;
        let path = paths.and_then(|paths| paths.into_iter().next());
        Ok(path.map(Chosen::new))
    }
}

impl Work {
    /// Goes on from a copy, with its key.
    pub fn restore(
        &self,
        copy: &Chosen,
        key: Zeroizing<String>,
    ) -> impl Future<Output = Result<(), Fault>> + 'static {
        let path = copy.path.clone();
        self.run(move |core| async move { core.restore(&path, &key).await })
    }
}
