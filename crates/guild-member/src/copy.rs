//! A copy of an installation, for the day when its computer is lost.
//!
//! The copy is one encrypted file with its own random key, which the person keeps in another place. It has the key of the organization, the groups and the history of what left the computer. It never has the rows or the state of a running sum: an old state could make a member sign two different things. So a study that this organization approved before the copy does not go on after it. Its result and what it sent are unknown there, and the runtime refuses every study about the same months.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use guild_secagg::system_random;
use rand_core::Rng;
use sqlx::{Connection, SqliteConnection, query, query_as};
use zeroize::Zeroizing;

use crate::store::Store;
use crate::vault::{Place, Vault, VaultKey};
use crate::{Error, Folder, Result, StudyState};

/// The first bytes of a copy. The number belongs to the format around the database, which has its own version.
const MARK: &[u8] = b"guild-copy-1\n";
const CONTENT: Place<'_> = Place("copy", &[]);
/// The largest copy that this program reads.
const LARGEST: u64 = 256 * 1024 * 1024;

/// A file that disappears with this value, together with the files that SQLite adds.
struct Draft(PathBuf);

impl Draft {
    fn new(folder: &Path) -> Self {
        Self(folder.join(format!("copy-{:016x}.db", system_random().next_u64())))
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        for end in ["", "-wal", "-shm"] {
            let mut name = self.0.clone().into_os_string();
            name.push(end);
            let _ = std::fs::remove_file(name);
        }
    }
}

fn file_error(error: std::io::Error) -> Error {
    Error::CopyFile(error.kind())
}

fn read_limited(path: &Path) -> Result<Vec<u8>> {
    let mut content = Vec::new();
    File::open(path)
        .map_err(file_error)?
        .take(LARGEST + 1)
        .read_to_end(&mut content)
        .map_err(file_error)?;
    if content.len() as u64 > LARGEST {
        return Err(Error::NoCopy);
    }
    Ok(content)
}

/// Writes a complete file under another name first and checks it there, so neither an interruption nor a bad disk damages an earlier copy.
fn write_whole(path: &Path, content: &[u8], check: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let mut name = path
        .file_name()
        .ok_or(Error::CopyFile(ErrorKind::InvalidInput))?
        .to_owned();
    name.push(format!(".{:08x}", system_random().next_u32()));
    let draft = path.with_file_name(name);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = options.open(&draft).and_then(|mut file| {
        file.write_all(content)?;
        file.sync_all()
    });
    let done = written
        .map_err(file_error)
        .and_then(|()| check(&draft))
        .and_then(|()| std::fs::rename(&draft, path).map_err(file_error));
    if done.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    done
}

/// Writes a copy of the store, and returns its key. `folder` is a private place for a draft.
pub(crate) async fn make(store: &Store, folder: &Path, target: &Path) -> Result<VaultKey> {
    let key = VaultKey::random(&mut system_random());
    let draft = Draft::new(folder);
    copy_to(store, &draft.0, &key).await?;
    let content = read_limited(&draft.0)?;
    drop(draft);
    let mut bytes = MARK.to_vec();
    bytes.extend(Vault::new(&key).seal(CONTENT, &content, &mut system_random()));
    write_whole(target, &bytes, |written| {
        // A copy that cannot be read is worse than none.
        if open(written, &key)? == content {
            Ok(())
        } else {
            Err(Error::NoCopy)
        }
    })?;
    Ok(key)
}

fn open(copy: &Path, key: &VaultKey) -> Result<Vec<u8>> {
    let bytes = read_limited(copy)?;
    let sealed = bytes.strip_prefix(MARK).ok_or(Error::NoCopy)?;
    let content = Vault::new(key).open(CONTENT, sealed)?;
    Ok(content.to_vec())
}

/// Puts a copy into a folder. The copy has the key `key`, and the folder gets the key `local`.
///
/// # Errors
///
/// Fails when the key does not open the copy, when the file is not a copy, or when the folder already has a group. Then the folder stays as it was.
pub async fn restore(folder: &Folder, copy: &Path, key: &VaultKey, local: &VaultKey) -> Result<()> {
    let content = open(copy, key)?;
    let source = Draft::new(folder.path());
    write_whole(&source.0, &content, |_| Ok(()))?;
    let target = Draft::new(folder.path());
    let store = Store::open(&source.0, key).await?;
    let copied = copy_to(&store, &target.0, local).await;
    store.close().await;
    copied?;

    let database = folder.database();
    if database.try_exists().map_err(file_error)? {
        let store = Store::open(&database, local).await?;
        let mut db = store.read().await?;
        let is_empty = store.groups(&mut db).await?.is_empty();
        drop(db);
        store.close().await;
        if !is_empty {
            return Err(Error::NotNow);
        }
    }
    std::fs::rename(&target.0, &database).map_err(file_error)
}

/// The tables of a copy with their columns. The rows of a study, the states of its sums and its totals of counts are not in this list, so they are never in the file.
const TABLES: [(&str, &str); 8] = [
    ("identity", "number, key"),
    (
        "groups",
        "id, server, charter, administrator_key, creation, join_request, join_sent, list, answered",
    ),
    ("invitations", "id, group_id, content, sent"),
    (
        "proposals",
        "id, group_id, document, size, sent, withdrawn, roster",
    ),
    ("connections", "number, group_id, fields, content"),
    (
        "studies",
        "number, id, group_id, proposal, list, state, approval, approved, approval_sent, roster, approvals, result, finished",
    ),
    ("sent", "number, study, sum, moment, origin, numbers"),
    ("releases", "number, study, sum, release"),
];

/// An encrypted column.
struct Sealed {
    /// The name of its place.
    place: &'static str,
    /// Gives the number of the row, the content, and the parts of its place: a blob, the number of a sum and another blob.
    read: &'static str,
    write: &'static str,
}

const SEALED: [Sealed; 9] = [
    Sealed {
        place: "identity",
        read: "SELECT rowid, key, NULL, NULL, NULL FROM identity",
        write: "UPDATE identity SET key = ? WHERE rowid = ?",
    },
    Sealed {
        place: "administrator",
        read: "SELECT rowid, administrator_key, id, NULL, NULL FROM groups WHERE administrator_key IS NOT NULL",
        write: "UPDATE groups SET administrator_key = ? WHERE rowid = ?",
    },
    Sealed {
        place: "creation",
        read: "SELECT rowid, creation, id, NULL, NULL FROM groups WHERE creation IS NOT NULL",
        write: "UPDATE groups SET creation = ? WHERE rowid = ?",
    },
    Sealed {
        place: "invitation",
        read: "SELECT rowid, content, id, NULL, NULL FROM invitations",
        write: "UPDATE invitations SET content = ? WHERE rowid = ?",
    },
    Sealed {
        place: "connection",
        read: "SELECT rowid, content, group_id, NULL, CAST(fields AS BLOB) FROM connections",
        write: "UPDATE connections SET content = ? WHERE rowid = ?",
    },
    Sealed {
        place: "result",
        read: "SELECT rowid, result, id, NULL, NULL FROM studies WHERE result IS NOT NULL",
        write: "UPDATE studies SET result = ? WHERE rowid = ?",
    },
    Sealed {
        place: "origin",
        read: "SELECT rowid, origin, study, sum, NULL FROM sent",
        write: "UPDATE sent SET origin = ? WHERE rowid = ?",
    },
    Sealed {
        place: "numbers",
        read: "SELECT rowid, numbers, study, sum, NULL FROM sent",
        write: "UPDATE sent SET numbers = ? WHERE rowid = ?",
    },
    Sealed {
        place: "release",
        read: "SELECT rowid, release, study, sum, NULL FROM releases",
        write: "UPDATE releases SET release = ? WHERE rowid = ?",
    },
];

type SealedRow = (i64, Vec<u8>, Option<Vec<u8>>, Option<i64>, Option<Vec<u8>>);

/// Writes the lasting parts of a store to a new database with another key.
async fn copy_to(store: &Store, target: &Path, key: &VaultKey) -> Result<()> {
    Store::open(target, key).await?.close().await;
    let mut db = store.detached().await?;
    let name = target
        .to_str()
        .ok_or(Error::CopyFile(ErrorKind::InvalidFilename))?;
    query("ATTACH ? AS copy")
        .bind(name)
        .execute(&mut db)
        .await?;
    let mut work = db.begin().await?;
    for (table, columns) in TABLES {
        // Both names are constants of this file.
        let command =
            format!("INSERT INTO copy.{table} ({columns}) SELECT {columns} FROM main.{table}");
        query(sqlx::AssertSqlSafe(command))
            .execute(&mut *work)
            .await?;
    }
    work.commit().await?;
    query("DETACH copy").execute(&mut db).await?;
    db.close().await?;

    let copy = Store::open(target, key).await?;
    let result = finish_copy(store, &copy).await;
    copy.close().await;
    result
}

/// Encrypts the parts of a copy with its own key, and ends the studies that cannot go on.
async fn finish_copy(store: &Store, copy: &Store) -> Result<()> {
    let mut db = copy.write().await?;
    for column in SEALED {
        reseal(store.vault(), copy.vault(), &mut db, &column).await?;
    }
    let studies: Vec<(i64, String)> = query_as("SELECT number, state FROM studies")
        .fetch_all(&mut *db)
        .await?;
    for (number, state) in studies {
        let state: StudyState =
            serde_json::from_str(&state).map_err(|_| Error::Broken("a record cannot be read"))?;
        if state.takes_part() {
            let state = serde_json::to_string(&StudyState::Elsewhere)
                .map_err(|_| Error::Broken("a state cannot be written"))?;
            query("UPDATE studies SET state = ? WHERE number = ?")
                .bind(state)
                .bind(number)
                .execute(&mut *db)
                .await?;
        }
    }
    db.commit().await?;
    copy.forget_deleted().await
}

async fn reseal(
    from: &Vault,
    to: &Vault,
    db: &mut SqliteConnection,
    column: &Sealed,
) -> Result<()> {
    let rows: Vec<SealedRow> = query_as(column.read).fetch_all(&mut *db).await?;
    for (row, content, first, sum, last) in rows {
        let sum = sum.map(|sum| [sum as u8]);
        let parts: Vec<&[u8]> = [
            first.as_deref(),
            sum.as_ref().map(<[u8; 1]>::as_slice),
            last.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect();
        let place = Place(column.place, &parts);
        let content: Zeroizing<Vec<u8>> = from.open(place, &content)?;
        query(column.write)
            .bind(to.seal(place, &content, &mut system_random()))
            .bind(row)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}
