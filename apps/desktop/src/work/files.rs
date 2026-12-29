//! The dialogs of the system for files. Only this module and the core see a path. A screen gets the name of the file.

use std::path::PathBuf;

use gpui::{App, ExternalPaths, PathPromptOptions, SharedString};
use guild_app::{Fault, FileView, NumbersWords, ProposalId, ResultWords};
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

    /// The file that the person dropped on the window. More than one file is not an answer, so the person chooses again.
    pub fn dropped(files: &ExternalPaths) -> Option<Self> {
        match files.paths() {
            [path] => Some(Self::new(path.clone())),
            _ => None,
        }
    }

    /// The name of the file, without its folder.
    pub fn name(&self) -> SharedString {
        self.name.clone()
    }
}

/// The system did not open its dialog. On Linux this happens without a portal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoDialog;

/// Marks that a system does not accept in the name of a file.
const REFUSED: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// A name can have the title of a study, so every mark that a system does not accept becomes a space.
fn plain(name: &str) -> String {
    let is_refused = |mark: char| mark.is_control() || REFUSED.contains(&mark);
    let words: Vec<&str> = name
        .split(is_refused)
        .flat_map(str::split_whitespace)
        .collect();
    words.join(" ").trim_start_matches(['.', ' ']).to_owned()
}

/// Asks the person where to save a file, and suggests a name. The answer is nothing when the person closes the dialog.
pub fn choose_place(
    name: &str,
    cx: &App,
) -> impl Future<Output = Result<Option<Chosen>, NoDialog>> + use<> {
    // Without a folder, the system begins where it wants.
    let folder = dirs::document_dir().or_else(dirs::home_dir);
    let answer = cx.prompt_for_new_path(&folder.unwrap_or_default(), Some(&plain(name)));
    async move {
        // The error of the system can name a path, so it stays here.
        let path = answer.await.map_err(|_| NoDialog)?.map_err(|_| NoDialog)?;
        Ok(path.map(Chosen::new))
    }
}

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
    /// Writes a copy of the data and gives its key. Nothing else keeps the key.
    pub fn make_copy(
        &self,
        target: &Chosen,
    ) -> impl Future<Output = Result<Zeroizing<String>, Fault>> + 'static {
        let path = target.path.clone();
        self.run(move |core| async move { core.make_copy(&path).await.map(Zeroizing::new) })
    }

    /// Writes the complete result of a study as a table.
    pub fn export_result(
        &self,
        study: ProposalId,
        target: &Chosen,
        words: ResultWords,
    ) -> impl Future<Output = Result<(), Fault>> + 'static {
        let path = target.path.clone();
        self.run(move |core| async move { core.export_result(&study, &path, words).await })
    }

    /// Writes the numbers of a study that left this computer as a table.
    pub fn export_numbers(
        &self,
        study: ProposalId,
        target: &Chosen,
        words: NumbersWords,
    ) -> impl Future<Output = Result<(), Fault>> + 'static {
        let path = target.path.clone();
        self.run(move |core| async move { core.export_numbers(&study, &path, words).await })
    }

    /// Reads a file for a study.
    pub fn open_file(
        &self,
        study: ProposalId,
        file: &Chosen,
    ) -> impl Future<Output = Result<FileView, Fault>> + 'static {
        let path = file.path.clone();
        self.run(move |core| async move { core.open_file(&study, &path).await })
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_never_a_path() {
        assert_eq!(plain("../../etc/passwd"), "etc passwd");
        assert_eq!(
            plain("Ventas: ¿cuánto por mes?.csv"),
            "Ventas ¿cuánto por mes .csv"
        );
        assert_eq!(plain("..\\one\n<two>|"), "one two");
    }
}
