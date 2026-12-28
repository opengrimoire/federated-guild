//! A copy of the installation, and the way back from one.

use std::path::{Path, PathBuf};

use guild_member::{Folder, VaultKey, restore, system_clock};

use crate::{App, Fault, Result, key};

/// Where a copy is unpacked before it takes the place of the data.
const DRAFT: &str = "restored";
/// The files that SQLite keeps next to a database.
const PARTS: [&str; 3] = ["", "-wal", "-shm"];

fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut name = path.to_owned().into_os_string();
    name.push(end);
    name.into()
}

/// Gives a database another name, with its parts.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    for part in PARTS {
        let source = with_end(from, part);
        if source.try_exists()? {
            std::fs::rename(source, with_end(to, part))?;
        }
    }
    Ok(())
}

/// Puts a new database in the place of another one. The old one only gets another name, because it can still be useful to somebody with its key.
fn replace(database: &Path, new: &Path) -> std::io::Result<()> {
    let aside = with_end(database, &format!(".before-{}", system_clock()()));
    if aside.try_exists()? {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    let moved = rename(database, &aside).and_then(|()| rename(new, database));
    if moved.is_err() {
        // The first error is the one to report. A part that did not move is still in its place.
        let _ = rename(&aside, database);
    }
    moved
}

/// A folder that disappears with this value.
struct Draft(Folder);

impl Draft {
    fn new(folder: &Folder) -> std::io::Result<Self> {
        let path = folder.path().join(DRAFT);
        // Only an interrupted restore leaves it, and it has nothing that the copy does not have.
        if path.try_exists()? {
            std::fs::remove_dir_all(&path)?;
        }
        Folder::open(path).map(Self)
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.path());
    }
}

impl App {
    /// Writes an encrypted copy of this installation and returns the key that opens it. The key is not stored anywhere.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be written.
    pub async fn make_copy(&self, target: &Path) -> Result<String> {
        let desk = self.desk().await?;
        let made = desk.runtime.copy(&self.options.folder, target).await;
        desk.publish().await;
        Ok(made?.to_text().to_string())
    }

    /// Goes on from a copy. Data of this folder that nobody can open, or that has no group, keeps its file under another name. The next call of [`App::follow`] opens the copy.
    ///
    /// # Errors
    ///
    /// Fails when the key does not open the copy, when the file is not a copy, or when this installation already has a group. Then nothing changes.
    pub async fn restore(&self, copy: &Path, text: &str) -> Result<()> {
        let copy_key = VaultKey::from_text(text).ok_or(Fault::WrongCopyKey)?;
        let mut place = self.desk.lock().await;
        let groups = match self.opened(&mut place).await {
            Ok(desk) => desk.runtime.groups().await.map_err(Fault::from),
            Err(fault) => Err(fault),
        };
        match groups {
            Ok(groups) if groups.is_empty() => {}
            Ok(_) => return Err(Fault::HasGroups),
            // Nobody can read this data any more. After another failure, it can still be good.
            Err(Fault::KeyMissing | Fault::WrongKey | Fault::DamagedData) => {}
            Err(fault) => return Err(fault),
        }
        let folder = Folder::open(&self.options.folder).map_err(|_| Fault::Folder)?;
        let draft = Draft::new(&folder).map_err(|_| Fault::Folder)?;
        let kind = self.options.key;
        let (folder, local) = tokio::task::spawn_blocking(move || {
            let key = key::for_restore(&folder, kind);
            (folder, key)
        })
        .await
        .map_err(|_| Fault::Keyring)?;
        // The draft has no database, so this only opens the copy and writes it with the key of this computer.
        restore(&draft.0, copy, &copy_key, &local?)
            .await
            .map_err(|error| match Fault::from(error) {
                Fault::WrongKey => Fault::WrongCopyKey,
                fault => fault,
            })?;

        self.shut(&mut place).await;
        let lock = folder.lock().map_err(|_| Fault::Folder)?;
        let _lock = lock.ok_or(Fault::AlreadyOpen)?;
        replace(&folder.database(), &draft.0.database()).map_err(|_| Fault::Folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KeyPlace, Options, contract};

    fn app(place: &contract::Folder, name: &str) -> App {
        App::new(Options {
            folder: place.0.join(name),
            key: KeyPlace::File,
            certificate: None,
        })
    }

    #[tokio::test]
    async fn only_the_key_of_a_copy_opens_it() {
        let place = contract::Folder::new();
        let target = place.0.join("copy");
        let first = app(&place, "first");
        let key = first.make_copy(&target).await.unwrap();
        let other = first.make_copy(&place.0.join("other")).await.unwrap();
        let second = app(&place, "second");
        for wrong in ["", "a text", &other] {
            let refused = second.restore(&target, wrong).await;
            assert_eq!(refused, Err(Fault::WrongCopyKey));
        }
        let missing = second.restore(&place.0.join("nothing"), &key).await;
        assert_eq!(missing, Err(Fault::FileAccess));
        std::fs::write(place.0.join("text"), "a list of prices").unwrap();
        let text = second.restore(&place.0.join("text"), &key).await;
        assert_eq!(text, Err(Fault::NotACopy));
        second.restore(&target, &key).await.unwrap();
        assert!(second.follow().await.is_ok());
    }

    #[tokio::test]
    async fn a_copy_takes_the_place_of_damaged_data_only() {
        let place = contract::Folder::new();
        let target = place.0.join("copy");
        let key = app(&place, "first").make_copy(&target).await.unwrap();
        let second = app(&place, "second");
        assert!(second.follow().await.is_ok());
        second.close().await;
        let second = app(&place, "second");
        let folder = Folder::open(place.0.join("second")).unwrap();
        for part in &PARTS[1..] {
            let _ = std::fs::remove_file(with_end(&folder.database(), part));
        }
        std::fs::write(folder.database(), "not a database ".repeat(1000)).unwrap();
        assert_eq!(second.follow().await.err(), Some(Fault::DamagedData));
        second.restore(&target, &key).await.unwrap();
        assert!(second.follow().await.is_ok());
        second.close().await;

        // A folder in the place of the database is not damaged data.
        let third = app(&place, "third");
        std::fs::create_dir_all(Folder::open(place.0.join("third")).unwrap().database()).unwrap();
        assert_eq!(third.restore(&target, &key).await, Err(Fault::Storage));
    }

    #[tokio::test]
    async fn a_copy_takes_the_place_of_data_that_nobody_can_open() {
        let place = contract::Folder::new();
        let target = place.0.join("copy");
        let first = app(&place, "data");
        let key = first.make_copy(&target).await.unwrap();
        let open = first.desk.lock().await.take();
        open.unwrap().close().await;
        let folder = Folder::open(place.0.join("data")).unwrap();
        let old = Folder::open(place.0.join("old")).unwrap();
        std::fs::rename(folder.key(), old.key()).unwrap();
        let broken = app(&place, "data");
        // A key in a file is new when the file is not there, so it does not open the data.
        assert_eq!(broken.follow().await.err(), Some(Fault::WrongKey));
        broken.restore(&target, &key).await.unwrap();
        assert!(broken.follow().await.is_ok());
        // The old data is still there with another name, and its key opens it.
        let aside = std::fs::read_dir(folder.path()).unwrap().find_map(|file| {
            let path = file.unwrap().path();
            let name = path.file_name()?.to_str()?;
            let is_main = !PARTS[1..].iter().any(|part| name.ends_with(part));
            (name.contains(".before-") && is_main).then_some(path)
        });
        rename(&aside.unwrap(), &old.database()).unwrap();
        assert!(app(&place, "old").follow().await.is_ok());
        assert!(!folder.path().join(DRAFT).exists());
    }
}
