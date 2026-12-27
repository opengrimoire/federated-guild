//! The folder of one installation. The app and the program without a screen use the same one.

use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

/// A folder with the database, and with the key when no keyring has it.
#[derive(Clone, Debug)]
pub struct Folder(PathBuf);

/// Shows that this program is the only one that does the work of a folder. The system ends it together with the program.
#[derive(Debug)]
pub struct Lock(#[expect(dead_code, reason = "the open file is the lock")] File);

impl Folder {
    /// Uses a folder, and makes it when it does not exist.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be made.
    pub fn open(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    /// The folder itself.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The file of the database.
    pub fn database(&self) -> PathBuf {
        self.0.join("member.db")
    }

    /// The file of the key, for an installation without a keyring.
    pub fn key(&self) -> PathBuf {
        self.0.join("member.key")
    }

    /// Takes the work of this folder. It returns nothing when another program has it.
    ///
    /// # Errors
    ///
    /// Fails when the file of the lock cannot be used.
    pub fn lock(&self) -> io::Result<Option<Lock>> {
        let file = File::create(self.0.join("run.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Lock(file))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_program_works_in_a_folder() {
        let place = crate::tests::Folder::new();
        let folder = Folder::open(&place.0).unwrap();
        let lock = folder.lock().unwrap();
        assert!(lock.is_some());
        assert!(folder.lock().unwrap().is_none());
        drop(lock);
        assert!(folder.lock().unwrap().is_some());
    }
}
