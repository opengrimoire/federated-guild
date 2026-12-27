use guild_member::{Folder, VaultKey};
use guild_secagg::system_random;
use keyring_core::{Entry, Error, api::CredentialStoreApi};
use serde::Serialize;
#[cfg(target_os = "windows")]
use windows_native_keyring_store::Store;
#[cfg(target_os = "linux")]
use zbus_secret_service_keyring_store::Store;
use zeroize::Zeroizing;

use crate::{Fault, Result};

/// Where the key of the local database is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPlace {
    /// In the keyring of the system.
    Keyring,
    /// In a file of the same folder, as the program without a screen does. A person has to ask for it.
    File,
}

/// Names of the key in the keyring.
const SERVICE: &str = "org.opengrimoire.guild";
const NAME: &str = "local database";

/// A place that keeps one secret text.
trait Keeper {
    /// The text, or nothing when the place does not have it.
    fn read(&self) -> Result<Option<Zeroizing<String>>>;
    fn write(&self, text: &str) -> Result<()>;
}

impl Keeper for Entry {
    fn read(&self) -> Result<Option<Zeroizing<String>>> {
        match self.get_password() {
            Ok(text) => Ok(Some(Zeroizing::new(text))),
            Err(Error::NoEntry) => Ok(None),
            Err(_) => Err(Fault::Keyring),
        }
    }

    fn write(&self, text: &str) -> Result<()> {
        self.set_password(text).map_err(|_| Fault::Keyring)
    }
}

/// The place of the key in the keyring of the system.
fn entry() -> Result<Entry> {
    let store = Store::new().map_err(|_| Fault::Keyring)?;
    store.build(SERVICE, NAME, None).map_err(|_| Fault::Keyring)
}

/// Reads the key of a folder, or makes one for a folder without a database.
pub(crate) fn read(folder: &Folder, place: KeyPlace) -> Result<VaultKey> {
    match place {
        KeyPlace::File => {
            VaultKey::from_file(&folder.key(), &mut system_random()).map_err(|_| Fault::Folder)
        }
        KeyPlace::Keyring => {
            let entry = entry()?;
            from_keeper(folder, &entry)
        }
    }
}

/// Reads the key for data that comes from a copy. It makes a new one when there is none, also next to data that nobody can open any more.
pub(crate) fn for_restore(folder: &Folder, place: KeyPlace) -> Result<VaultKey> {
    match place {
        KeyPlace::File => read(folder, place),
        KeyPlace::Keyring => {
            let entry = entry()?;
            known_or_new(&entry)
        }
    }
}

fn known_or_new(keeper: &impl Keeper) -> Result<VaultKey> {
    // A text that is not a key opens nothing, so a new key can take its place.
    match keeper.read()?.and_then(|text| VaultKey::from_text(&text)) {
        Some(key) => Ok(key),
        None => new_key(keeper),
    }
}

fn from_keeper(folder: &Folder, keeper: &impl Keeper) -> Result<VaultKey> {
    if let Some(text) = keeper.read()? {
        return VaultKey::from_text(&text).ok_or(Fault::WrongKey);
    }
    // A new key would never open the data that is already there.
    if folder.database().try_exists().map_err(|_| Fault::Folder)? {
        return Err(Fault::KeyMissing);
    }
    new_key(keeper)
}

fn new_key(keeper: &impl Keeper) -> Result<VaultKey> {
    let text = VaultKey::random(&mut system_random()).to_text();
    keeper.write(&text)?;
    // A keyring that does not give the key back would lose the data later.
    match keeper.read()? {
        Some(kept) if *kept == *text => VaultKey::from_text(&kept).ok_or(Fault::Keyring),
        _ => Err(Fault::Keyring),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::contract;

    #[derive(Default)]
    struct Memory {
        text: RefCell<Option<String>>,
        forgets: bool,
    }

    impl Keeper for Memory {
        fn read(&self) -> Result<Option<Zeroizing<String>>> {
            Ok(self.text.borrow().clone().map(Zeroizing::new))
        }

        fn write(&self, text: &str) -> Result<()> {
            if !self.forgets {
                *self.text.borrow_mut() = Some(text.to_owned());
            }
            Ok(())
        }
    }

    fn fault(folder: &Folder, keeper: &Memory) -> Option<Fault> {
        from_keeper(folder, keeper).err()
    }

    #[test]
    fn a_new_key_is_made_once_and_never_for_data_that_exists() {
        let place = contract::Folder::new();
        let folder = Folder::open(&place.0).unwrap();
        let keeper = Memory::default();
        let first = from_keeper(&folder, &keeper).unwrap().to_text();
        assert_eq!(*first, *from_keeper(&folder, &keeper).unwrap().to_text());

        std::fs::write(folder.database(), "data").unwrap();
        assert_eq!(fault(&folder, &keeper), None);
        let empty = Memory::default();
        assert_eq!(fault(&folder, &empty), Some(Fault::KeyMissing));
        assert!(empty.text.borrow().is_none());

        let restored = known_or_new(&empty).unwrap().to_text();
        assert_eq!(*restored, *from_keeper(&folder, &empty).unwrap().to_text());
        assert_eq!(*first, *known_or_new(&keeper).unwrap().to_text());
    }

    #[test]
    fn a_keyring_that_forgets_the_key_stops_the_app_before_there_is_data() {
        let place = contract::Folder::new();
        let folder = Folder::open(&place.0).unwrap();
        let keeper = Memory {
            forgets: true,
            ..Memory::default()
        };
        assert_eq!(fault(&folder, &keeper), Some(Fault::Keyring));
        assert!(!folder.key().exists());
        assert!(!folder.database().exists());
    }
}
