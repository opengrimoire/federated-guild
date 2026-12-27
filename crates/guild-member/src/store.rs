//! The SQLite file of a member.
//!
//! Each function takes a connection, so the caller decides what belongs to one transaction. A new state and the message that goes with it are always in the same one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use guild_compute::{
    EarlierGroup, Outcome, Refusal, Release, Row, Selection, Sources, definition_refusal,
    missing_refusal, sources_refusal,
};
use guild_protocol::{
    Approval, Charter, Document, Documents, GroupId, Invitation, InvitationId, MemberList, Message,
    Proposal, ProposalId, Roster, Sum, SumId, Verified,
};
use guild_secagg::{Basis, Identity, SigningKey, system_random};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::{Sqlite, SqliteConnection, Transaction, query, query_as, query_scalar};
use url::Url;
use zeroize::Zeroizing;

use crate::lifecycle::StudyState;
use crate::vault::{Place, Vault, VaultKey};
use crate::{Error, Result};

/// The number of `schema.sql` and of the records in it. A change of either one raises it.
const VERSION: i64 = 3;
const CONNECTIONS: u32 = 4;
const BUSY: Duration = Duration::from_secs(10);

/// The database and the key for its encrypted parts.
pub(crate) struct Store {
    pool: SqlitePool,
    vault: Vault,
}

/// Makes the file before SQLite does, so nobody else can read it.
fn create_private(path: &Path) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop)
}

fn id<T: From<[u8; 32]>>(bytes: Vec<u8>) -> Result<T> {
    <[u8; 32]>::try_from(bytes)
        .map(T::from)
        .map_err(|_| Error::Broken("a hash has another length"))
}

fn read<T: DeserializeOwned>(json: &[u8]) -> Result<T> {
    serde_json::from_slice(json).map_err(|_| Error::Broken("a record cannot be read"))
}

fn write(content: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(content).map_err(|_| Error::Broken("a record cannot be written"))
}

fn index(sum: SumId) -> i64 {
    sum.index() as i64
}

/// Opens a document that this program checked before it stored it.
fn document<T: Document>(bytes: &[u8], signer: &Identity) -> Result<Verified<T>> {
    Verified::open_from(bytes, signer).map_err(|_| Error::Broken("a signed document changed"))
}

/// A group of this installation.
pub(crate) struct Group {
    pub id: GroupId,
    pub server: Url,
    pub charter: Verified<Charter>,
    /// Only for the administrator.
    pub administrator: Option<SigningKey>,
    /// The code, while the server does not have the group.
    pub creation: Option<Creation>,
    pub join_request: Option<Vec<u8>>,
    pub join_sent: bool,
    pub list: Option<Verified<MemberList>>,
    /// When the server last answered.
    pub answered: Option<i64>,
}

/// What the server needs to create a group.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Creation {
    pub code: Option<String>,
}

/// A study that this installation proposed.
pub(crate) struct Proposed {
    pub document: Verified<Proposal>,
    /// Members of the list of the study.
    pub size: u32,
    pub sent: bool,
    pub withdrawn: bool,
    pub roster: Option<Vec<u8>>,
}

/// A study on the side of the member.
pub(crate) struct Study {
    pub id: ProposalId,
    pub group: GroupId,
    pub proposal: Verified<Proposal>,
    pub list: Verified<MemberList>,
    pub state: StudyState,
    pub approval: Option<Vec<u8>>,
    /// When this organization approved it.
    pub approved: Option<i64>,
    pub approval_sent: bool,
    pub start: Option<Start>,
    pub finished: bool,
}

/// The documents that fix who takes part.
pub(crate) struct Start {
    pub roster: Verified<Roster>,
    pub approvals: Vec<Verified<Approval>>,
}

/// The rows of this organization as they were at the approval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    /// What this organization connected to the study.
    pub sources: Sources,
    /// The rows in the terms of the study.
    pub rows: Vec<Row>,
}

/// The result of a study.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudyResult {
    /// What the group learns.
    pub group: Outcome,
    /// The same with only the rows of this organization. It never leaves the device.
    pub own: Option<Outcome>,
}

/// Where numbers that this member sent come from.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Origin {
    pub study: guild_study::Study,
    pub sources: Sources,
}

impl Origin {
    fn parts(&self) -> (&guild_study::Study, &Sources) {
        (&self.study, &self.sources)
    }
}

/// The numbers of one sum before their protection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Numbers {
    /// What the numbers of a second sum are. A first sum has none.
    pub selection: Option<Selection>,
    pub numbers: Vec<i128>,
}

/// The numbers of one sum as they left this computer.
pub(crate) struct Sent {
    pub sum: SumId,
    pub moment: i64,
    pub origin: Origin,
    pub content: Numbers,
}

/// The state of a member inside one attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Prepared,
    Shared,
    Contributed,
    Confirmed,
    Waiting,
    Refused,
}

impl Stage {
    const ALL: [Self; 6] = [
        Self::Prepared,
        Self::Shared,
        Self::Contributed,
        Self::Confirmed,
        Self::Waiting,
        Self::Refused,
    ];

    /// The message that a member sends when it arrives at this stage.
    pub fn message(self) -> Option<Message> {
        match self {
            Self::Prepared => None,
            Self::Shared => Some(Message::Shares),
            Self::Contributed => Some(Message::Contribution),
            Self::Confirmed => Some(Message::Confirmation),
            Self::Waiting => Some(Message::Reveal),
            Self::Refused => Some(Message::Refusal),
        }
    }
}

/// One attempt of a sum.
pub(crate) struct AttemptState {
    pub stage: Stage,
    pub state: Zeroizing<Vec<u8>>,
    pub message: Vec<u8>,
    pub sent: bool,
}

/// The checked total of the first sum.
pub(crate) struct CountsTotal {
    pub basis: Basis,
    pub total: Vec<i128>,
}

type GroupRow = (
    Vec<u8>,
    String,
    Vec<u8>,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    bool,
    Option<Vec<u8>>,
    Option<i64>,
);

type StudyRow = (
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    String,
    Option<Vec<u8>>,
    Option<i64>,
    bool,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    bool,
);

/// Study, sum, contributors, proposal and charter.
type CountRow = (Vec<u8>, i64, Vec<u8>, Vec<u8>, Vec<u8>);

/// Stage, state, message and whether the message arrived.
type AttemptRow = (i64, Vec<u8>, Option<Vec<u8>>, bool);

macro_rules! select_groups {
    ($rest:literal) => {
        concat!(
            "SELECT id, server, charter, administrator_key, creation, join_request, join_sent, list, answered FROM groups ",
            $rest
        )
    };
}

impl Store {
    /// Opens the file, and creates it when it does not exist.
    pub async fn open(path: &Path, key: &VaultKey) -> Result<Self> {
        create_private(path).map_err(sqlx::Error::Io)?;
        let options = SqliteConnectOptions::new()
            .filename(path)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            // A message leaves only after its state is on the disk.
            .synchronous(SqliteSynchronous::Full)
            .busy_timeout(BUSY)
            .pragma("secure_delete", "ON");
        let pool = SqlitePoolOptions::new()
            .max_connections(CONNECTIONS)
            .connect_with(options)
            .await?;
        let version: i64 = query_scalar("PRAGMA user_version").fetch_one(&pool).await?;
        if version != 0 && version != VERSION {
            return Err(Error::OtherVersion);
        }
        sqlx::raw_sql(include_str!("schema.sql"))
            .execute(&pool)
            .await?;
        // SQLite takes no parameters here, and `VERSION` is a constant of this file.
        let set_version = format!("PRAGMA user_version = {VERSION}");
        sqlx::raw_sql(sqlx::AssertSqlSafe(set_version))
            .execute(&pool)
            .await?;
        Ok(Self {
            pool,
            vault: Vault::new(key),
        })
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }

    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    /// A connection that nobody else uses again.
    pub async fn detached(&self) -> Result<SqliteConnection> {
        Ok(self.pool.acquire().await?.detach())
    }

    pub async fn read(&self) -> Result<Transaction<'static, Sqlite>> {
        Ok(self.pool.begin().await?)
    }

    pub async fn write(&self) -> Result<Transaction<'static, Sqlite>> {
        Ok(self.pool.begin_with("BEGIN IMMEDIATE").await?)
    }

    /// Empties the write-ahead log, so that deleted secrets leave the disk. A reader can delay it until the next time.
    pub async fn forget_deleted(&self) -> Result<()> {
        query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    fn seal(&self, place: Place<'_>, content: &[u8]) -> Vec<u8> {
        self.vault.seal(place, content, &mut system_random())
    }

    /// The stage is part of the place, so an old state does not open as a newer one.
    fn seal_state(&self, study: &ProposalId, sum: SumId, stage: Stage, state: &[u8]) -> Vec<u8> {
        let place: &[&[u8]] = &[&study.0, &[sum.index() as u8, stage as u8]];
        self.seal(Place("state", place), state)
    }

    fn open_state(
        &self,
        study: &ProposalId,
        sum: SumId,
        stage: Stage,
        sealed: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>> {
        let place: &[&[u8]] = &[&study.0, &[sum.index() as u8, stage as u8]];
        self.vault.open(Place("state", place), sealed)
    }

    fn open_key(&self, place: Place<'_>, sealed: &[u8]) -> Result<SigningKey> {
        let bytes = self.vault.open(place, sealed)?;
        let key: &[u8; 32] = bytes
            .as_slice()
            .try_into()
            .map_err(|_| Error::Broken("a key has another length"))?;
        Ok(SigningKey::from_bytes(key))
    }

    // The organization.

    /// The key of the organization. The first call makes it.
    pub async fn identity(&self) -> Result<SigningKey> {
        const PLACE: Place<'_> = Place("identity", &[]);
        let mut db = self.write().await?;
        let sealed: Option<Vec<u8>> = query_scalar("SELECT key FROM identity")
            .fetch_optional(&mut *db)
            .await?;
        if let Some(sealed) = sealed {
            return self.open_key(PLACE, &sealed);
        }
        let key = new_key();
        query("INSERT INTO identity (number, key) VALUES (1, ?)")
            .bind(self.seal(PLACE, key.as_bytes()))
            .execute(&mut *db)
            .await?;
        db.commit().await?;
        Ok(key)
    }

    // Groups.

    /// Adds a group, when it is not here yet.
    pub async fn add_group(&self, db: &mut SqliteConnection, group: &Group) -> Result<bool> {
        let key = group.administrator.as_ref().map(|key| {
            self.seal(
                Place("administrator", &[&group.id.0]),
                key.as_bytes().as_slice(),
            )
        });
        let creation = group.creation.as_ref().map(write).transpose()?;
        let creation =
            creation.map(|creation| self.seal(Place("creation", &[&group.id.0]), &creation));
        let added = query(
            "INSERT INTO groups (id, server, charter, administrator_key, creation, join_request, list)
             VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
        )
        .bind(&group.id.0[..])
        .bind(group.server.as_str())
        .bind(group.charter.bytes())
        .bind(key)
        .bind(creation)
        .bind(&group.join_request)
        .bind(group.list.as_ref().map(Verified::bytes))
        .execute(db)
        .await?;
        Ok(added.rows_affected() == 1)
    }

    fn read_group(&self, row: GroupRow) -> Result<Group> {
        let (group, server, charter, key, creation, join_request, join_sent, list, answered) = row;
        let group: GroupId = id(group)?;
        let charter = Verified::<Charter>::open(&charter)
            .map_err(|_| Error::Broken("a signed document changed"))?;
        let key = key
            .map(|key| self.open_key(Place("administrator", &[&group.0]), &key))
            .transpose()?;
        let creation = creation
            .map(|sealed| read(&self.vault.open(Place("creation", &[&group.0]), &sealed)?))
            .transpose()?;
        let list = list
            .map(|list| document(&list, &charter.administrator))
            .transpose()?;
        Ok(Group {
            id: group,
            server: Url::from_str(&server)
                .map_err(|_| Error::Broken("the address of a server is not valid"))?,
            charter,
            administrator: key,
            creation,
            join_request,
            join_sent,
            list,
            answered,
        })
    }

    pub async fn group(&self, db: &mut SqliteConnection, group: &GroupId) -> Result<Group> {
        let row: Option<GroupRow> = query_as(select_groups!("WHERE id = ?"))
            .bind(&group.0[..])
            .fetch_optional(db)
            .await?;
        self.read_group(row.ok_or(Error::Unknown)?)
    }

    pub async fn groups(&self, db: &mut SqliteConnection) -> Result<Vec<Group>> {
        let rows: Vec<GroupRow> = query_as(select_groups!("ORDER BY rowid"))
            .fetch_all(db)
            .await?;
        rows.into_iter().map(|row| self.read_group(row)).collect()
    }

    // Invitations.

    pub async fn add_invitation(
        &self,
        db: &mut SqliteConnection,
        invitation: &Invitation,
    ) -> Result<()> {
        let id = invitation.id();
        query("INSERT INTO invitations (id, group_id, content) VALUES (?, ?, ?)")
            .bind(&id.0[..])
            .bind(&invitation.group().0[..])
            .bind(self.seal(
                Place("invitation", &[&id.0]),
                invitation.to_text().as_bytes(),
            ))
            .execute(db)
            .await?;
        Ok(())
    }

    /// The invitations that wait, and whether the server knows each one.
    pub async fn invitations(
        &self,
        db: &mut SqliteConnection,
        group: &GroupId,
    ) -> Result<Vec<(Invitation, bool)>> {
        let rows: Vec<(Vec<u8>, Vec<u8>, bool)> =
            query_as("SELECT id, content, sent FROM invitations WHERE group_id = ? ORDER BY rowid")
                .bind(&group.0[..])
                .fetch_all(db)
                .await?;
        rows.into_iter()
            .map(|(id, content, sent)| {
                let text = self.vault.open(Place("invitation", &[&id]), &content)?;
                let invitation = std::str::from_utf8(&text)
                    .ok()
                    .and_then(|text| text.parse().ok())
                    .ok_or(Error::Broken("an invitation cannot be read"))?;
                Ok((invitation, sent))
            })
            .collect()
    }

    // Connections of files.

    /// Keeps how a person connected a file to these fields. A newer connection of the same fields replaces it.
    pub async fn set_connection(
        &self,
        db: &mut SqliteConnection,
        group: &GroupId,
        fields: &BTreeSet<String>,
        content: &[u8],
    ) -> Result<()> {
        let fields = write(fields)?;
        let place: &[&[u8]] = &[&group.0, &fields];
        let content = self.seal(Place("connection", place), content);
        // The new number makes it the newest one.
        query(
            "INSERT OR REPLACE INTO connections (group_id, fields, content) VALUES (?, CAST(? AS TEXT), ?)",
        )
        .bind(&group.0[..])
        .bind(&fields)
        .bind(content)
        .execute(db)
        .await?;
        Ok(())
    }

    /// The connection that shares most fields with a study, and the newest one of these.
    pub async fn connection(
        &self,
        db: &mut SqliteConnection,
        group: &GroupId,
        fields: &BTreeSet<String>,
    ) -> Result<Option<Zeroizing<Vec<u8>>>> {
        let rows: Vec<(Vec<u8>, Vec<u8>)> = query_as(
            "SELECT CAST(fields AS BLOB), content FROM connections
             WHERE group_id = ? ORDER BY number",
        )
        .bind(&group.0[..])
        .fetch_all(db)
        .await?;
        let mut best = (0, None);
        for (known, content) in rows {
            let shared = read::<BTreeSet<String>>(&known)?
                .intersection(fields)
                .count();
            if shared > 0 && shared >= best.0 {
                best = (shared, Some((known, content)));
            }
        }
        best.1
            .map(|(known, content)| {
                let place: &[&[u8]] = &[&group.0, &known];
                self.vault.open(Place("connection", place), &content)
            })
            .transpose()
    }

    // Studies.

    /// Stores everything that an approval needs. It returns false when another approval exists.
    pub async fn approve(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
        approval: &Verified<Approval>,
        snapshot: &Snapshot,
        states: &[(SumId, Zeroizing<Vec<u8>>)],
        now: i64,
    ) -> Result<bool> {
        let content = Zeroizing::new(write(snapshot)?);
        let changed = query(
            "UPDATE studies SET approval = ?, snapshot = ?, approved = ? WHERE id = ? AND approval IS NULL",
        )
        .bind(approval.bytes())
        .bind(self.seal(Place("snapshot", &[&study.0]), &content))
        .bind(now)
        .bind(&study.0[..])
        .execute(&mut *db)
        .await?;
        if changed.rows_affected() == 0 {
            return Ok(false);
        }
        for (sum, state) in states {
            query("INSERT INTO attempts (study, sum, stage, state) VALUES (?, ?, 0, ?)")
                .bind(&study.0[..])
                .bind(index(*sum))
                .bind(self.seal_state(study, *sum, Stage::Prepared, state))
                .execute(&mut *db)
                .await?;
        }
        Ok(true)
    }

    pub async fn snapshot(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
    ) -> Result<Snapshot> {
        let sealed: Option<Option<Vec<u8>>> =
            query_scalar("SELECT snapshot FROM studies WHERE id = ?")
                .bind(&study.0[..])
                .fetch_optional(db)
                .await?;
        let sealed = sealed.flatten().ok_or(Error::NotNow)?;
        read(&self.vault.open(Place("snapshot", &[&study.0]), &sealed)?)
    }

    pub async fn set_result(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
        result: &StudyResult,
    ) -> Result<()> {
        query("UPDATE studies SET result = ? WHERE id = ?")
            .bind(self.seal(Place("result", &[&study.0]), &write(result)?))
            .bind(&study.0[..])
            .execute(db)
            .await?;
        Ok(())
    }

    pub async fn result(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
    ) -> Result<Option<StudyResult>> {
        let sealed: Option<Option<Vec<u8>>> =
            query_scalar("SELECT result FROM studies WHERE id = ?")
                .bind(&study.0[..])
                .fetch_optional(db)
                .await?;
        sealed
            .ok_or(Error::Unknown)?
            .map(|sealed| read(&self.vault.open(Place("result", &[&study.0]), &sealed)?))
            .transpose()
    }

    // Attempts.

    pub async fn attempt(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
        sum: SumId,
    ) -> Result<Option<AttemptState>> {
        let row: Option<AttemptRow> = query_as(
            "SELECT stage, state, message, sent FROM attempts WHERE study = ? AND sum = ?",
        )
        .bind(&study.0[..])
        .bind(index(sum))
        .fetch_optional(db)
        .await?;
        row.map(|(number, state, message, sent)| {
            let stage = usize::try_from(number)
                .ok()
                .and_then(|number| Stage::ALL.get(number).copied())
                .ok_or(Error::Broken("an attempt has an impossible stage"))?;
            let state = self.open_state(study, sum, stage, &state)?;
            Ok(AttemptState {
                stage,
                state,
                message: message.unwrap_or_default(),
                sent,
            })
        })
        .transpose()
    }

    /// Replaces the state of an attempt and stores the message of the new one. It returns false when the attempt is not in the stage `from` any more, for example because another process moved it.
    pub async fn advance(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
        sum: SumId,
        (from, to): (Stage, Stage),
        state: &[u8],
        message: &[u8],
    ) -> Result<bool> {
        let changed = query(
            "UPDATE attempts SET stage = ?, state = ?, message = ?, sent = 0
             WHERE study = ? AND sum = ? AND stage = ?",
        )
        .bind(to as i64)
        .bind(self.seal_state(study, sum, to, state))
        .bind(message)
        .bind(&study.0[..])
        .bind(index(sum))
        .bind(from as i64)
        .execute(db)
        .await?;
        Ok(changed.rows_affected() == 1)
    }

    // The disclosure history.

    /// Checks the sources of a study against the numbers that this member sent before and the results that it saw.
    ///
    /// For the counts of a study that ended without a second sum, only the definition of the numbers matters. Otherwise nobody could repair a wrong connection after such a study.
    pub async fn check_sources(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
        content: &guild_study::Study,
        sources: &Sources,
    ) -> Result<std::result::Result<(), Refusal>> {
        if let Err(refusal) = check_missing(db, study, content).await? {
            return Ok(Err(refusal));
        }
        let releases = self.releases(db).await?;
        let rows: Vec<(Vec<u8>, i64, Vec<u8>, String)> = query_as(
            "SELECT sent.study, sent.sum, sent.origin, studies.state
             FROM sent JOIN studies ON studies.id = sent.study
             WHERE sent.study <> ? ORDER BY sent.number",
        )
        .bind(&study.0[..])
        .fetch_all(db)
        .await?;
        let (mut origins, mut only_counts): (Vec<Origin>, Vec<Origin>) = Default::default();
        for (study, number, sealed, state) in rows {
            let sum = sum_at(number)?;
            let origin = self.open_origin(&study, sum, &sealed)?;
            if sum.sum == Sum::Counts && read::<StudyState>(state.as_bytes())?.is_over() {
                only_counts.push(origin);
            } else {
                origins.push(origin);
            }
        }
        if let Err(refusal) =
            definition_refusal(only_counts.iter().map(Origin::parts), content, sources)
        {
            return Ok(Err(refusal));
        }
        let sent = origins.iter().map(Origin::parts);
        let earlier = releases.iter().map(Release::origin).chain(sent);
        Ok(sources_refusal(earlier, content, sources))
    }

    fn open_origin(&self, study: &[u8], sum: SumId, sealed: &[u8]) -> Result<Origin> {
        let place = Place("origin", &[study, &[sum.index() as u8]]);
        read(&self.vault.open(place, sealed)?)
    }

    /// The members inside every total of counts that this member signed or saw, except the one of this sum.
    pub async fn count_groups(
        &self,
        db: &mut SqliteConnection,
        except: Option<(&ProposalId, SumId)>,
    ) -> Result<Vec<CountGroup>> {
        let rows: Vec<CountRow> = query_as(
            "SELECT count_lists.study, count_lists.sum, count_lists.contributors, studies.proposal, groups.charter
             FROM count_lists
             JOIN studies ON studies.id = count_lists.study
             JOIN groups ON groups.id = studies.group_id",
        )
        .fetch_all(&mut *db)
        .await?;
        let mut groups = Vec::new();
        for (study, number, contributors, proposal, charter) in rows {
            let sum = sum_at(number)?;
            if except.is_some_and(|(id, it)| id.0[..] == study[..] && it == sum) {
                continue;
            }
            // Every sum of one study has the same sources.
            let sent: Option<(i64, Vec<u8>)> =
                query_as("SELECT sum, origin FROM sent WHERE study = ? ORDER BY sum LIMIT 1")
                    .bind(&study)
                    .fetch_optional(&mut *db)
                    .await?;
            let origin = sent
                .map(|(number, sealed)| self.open_origin(&study, sum_at(number)?, &sealed))
                .transpose()?;
            groups.push(CountGroup {
                study: open_proposal(&proposal, &charter)?.study.clone(),
                sources: origin.map(|origin| origin.sources),
                contributors: read(&contributors)?,
            });
        }
        Ok(groups)
    }

    /// Adds the numbers of one sum to the history, before they leave.
    pub async fn add_sent(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
        sum: SumId,
        moment: i64,
        origin: &Origin,
        numbers: &Numbers,
    ) -> Result<()> {
        let place: &[&[u8]] = &[&study.0, &[sum.index() as u8]];
        query("INSERT INTO sent (study, sum, moment, origin, numbers) VALUES (?, ?, ?, ?, ?)")
            .bind(&study.0[..])
            .bind(index(sum))
            .bind(moment)
            .bind(self.seal(Place("origin", place), &write(origin)?))
            .bind(self.seal(Place("numbers", place), &write(numbers)?))
            .execute(db)
            .await?;
        Ok(())
    }

    /// The numbers that left this computer for a study, in the order of the sums.
    pub async fn sent(&self, db: &mut SqliteConnection, study: &ProposalId) -> Result<Vec<Sent>> {
        let rows: Vec<(i64, i64, Vec<u8>, Vec<u8>)> =
            query_as("SELECT sum, moment, origin, numbers FROM sent WHERE study = ? ORDER BY sum")
                .bind(&study.0[..])
                .fetch_all(db)
                .await?;
        rows.into_iter()
            .map(|(number, moment, origin, numbers)| {
                let sum = sum_at(number)?;
                let place: &[&[u8]] = &[&study.0, &[sum.index() as u8]];
                Ok(Sent {
                    sum,
                    moment,
                    origin: read(&self.vault.open(Place("origin", place), &origin)?)?,
                    content: read(&self.vault.open(Place("numbers", place), &numbers)?)?,
                })
            })
            .collect()
    }

    pub async fn releases(&self, db: &mut SqliteConnection) -> Result<Vec<Release>> {
        let rows: Vec<(Vec<u8>, i64, Vec<u8>)> =
            query_as("SELECT study, sum, release FROM releases ORDER BY number")
                .fetch_all(db)
                .await?;
        rows.into_iter()
            .map(|(study, number, sealed)| {
                let place = Place("release", &[&study, &[number as u8]]);
                read(&self.vault.open(place, &sealed)?)
            })
            .collect()
    }

    /// Adds a total to the history. A total that is already there stays as it is.
    pub async fn add_release(
        &self,
        db: &mut SqliteConnection,
        study: &ProposalId,
        sum: SumId,
        release: &Release,
    ) -> Result<()> {
        let place = Place("release", &[&study.0, &[sum.index() as u8]]);
        query("INSERT INTO releases (study, sum, release) VALUES (?, ?, ?) ON CONFLICT DO NOTHING")
            .bind(&study.0[..])
            .bind(index(sum))
            .bind(self.seal(place, &write(release)?))
            .execute(db)
            .await?;
        Ok(())
    }
}

fn sum_at(number: i64) -> Result<SumId> {
    usize::try_from(number)
        .ok()
        .and_then(|number| SumId::ALL.get(number).copied())
        .ok_or(Error::Broken("sent numbers have an impossible sum"))
}

/// The members inside a total of counts, with the study that asked for it.
pub(crate) struct CountGroup {
    study: guild_study::Study,
    /// Nothing when this member sent no numbers.
    sources: Option<Sources>,
    pub contributors: BTreeSet<String>,
}

impl CountGroup {
    pub fn known(&self) -> EarlierGroup<'_> {
        EarlierGroup {
            study: &self.study,
            sources: self.sources.as_ref(),
            contributors: &self.contributors,
        }
    }
}

/// Opens a proposal with the key of the administrator that its group has.
fn open_proposal(proposal: &[u8], charter: &[u8]) -> Result<Verified<Proposal>> {
    let charter = Verified::<Charter>::open(charter)
        .map_err(|_| Error::Broken("a signed document changed"))?;
    document(proposal, &charter.administrator)
}

/// Checks a study against the ones that this organization took part in without a record here.
pub(crate) async fn check_missing(
    db: &mut SqliteConnection,
    study: &ProposalId,
    content: &guild_study::Study,
) -> Result<std::result::Result<(), Refusal>> {
    let rows: Vec<(Vec<u8>, Vec<u8>)> = query_as(
        "SELECT studies.proposal, groups.charter
         FROM studies JOIN groups ON groups.id = studies.group_id
         WHERE studies.state = ? AND studies.id <> ?",
    )
    .bind(state_text(StudyState::Elsewhere)?)
    .bind(&study.0[..])
    .fetch_all(db)
    .await?;
    let mut missing = Vec::new();
    for (proposal, charter) in rows {
        missing.push(open_proposal(&proposal, &charter)?);
    }
    let missing = missing.iter().map(|proposal| &proposal.study);
    Ok(missing_refusal(missing, content))
}

/// Makes a signing key.
pub(crate) fn new_key() -> SigningKey {
    use rand_core::Rng;
    let mut seed = Zeroizing::new([0; 32]);
    system_random().fill_bytes(seed.as_mut());
    SigningKey::from_bytes(&seed)
}

pub(crate) async fn set_created(db: &mut SqliteConnection, group: &GroupId) -> Result<()> {
    query("UPDATE groups SET creation = NULL WHERE id = ?")
        .bind(&group.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Removes a group that the server never accepted, before anything else belongs to it.
pub(crate) async fn remove_group(db: &mut SqliteConnection, group: &GroupId) -> Result<()> {
    query("DELETE FROM groups WHERE id = ?")
        .bind(&group.0[..])
        .execute(db)
        .await?;
    Ok(())
}

pub(crate) async fn set_join_sent(db: &mut SqliteConnection, group: &GroupId) -> Result<()> {
    query("UPDATE groups SET join_sent = 1 WHERE id = ?")
        .bind(&group.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Notes that a person has a new copy of this file.
pub(crate) async fn set_copied(db: &mut SqliteConnection, now: i64) -> Result<()> {
    query("UPDATE identity SET copied = ?")
        .bind(now)
        .execute(db)
        .await?;
    Ok(())
}

/// When the last numbers of this organization left for each study, in seconds since 1970.
pub(crate) async fn last_sent(db: &mut SqliteConnection) -> Result<BTreeMap<Vec<u8>, i64>> {
    let rows: Vec<(Vec<u8>, i64)> = query_as("SELECT study, max(moment) FROM sent GROUP BY study")
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().collect())
}

/// When a person last made a copy, and how many studies got numbers of this organization after it.
pub(crate) async fn copied(db: &mut SqliteConnection) -> Result<(Option<i64>, u32)> {
    let copied: Option<i64> = query_scalar("SELECT copied FROM identity")
        .fetch_one(&mut *db)
        .await?;
    let later: i64 =
        query_scalar("SELECT count(DISTINCT study) FROM sent WHERE ?1 IS NULL OR moment >= ?1")
            .bind(copied)
            .fetch_one(db)
            .await?;
    Ok((copied, u32::try_from(later).unwrap_or(u32::MAX)))
}

/// Adds a study that the administrator proposed before this installation came back from a copy, or its roster.
pub(crate) async fn restore_proposal(
    db: &mut SqliteConnection,
    proposal: &Verified<Proposal>,
    size: u32,
    roster: Option<&Verified<Roster>>,
) -> Result<()> {
    query(
        "INSERT INTO proposals (id, group_id, document, size) VALUES (?, ?, ?, ?)
         ON CONFLICT DO NOTHING",
    )
    .bind(&proposal.id().0[..])
    .bind(&proposal.group.0[..])
    .bind(proposal.bytes())
    .bind(i64::from(size))
    .execute(&mut *db)
    .await?;
    mark_proposal(db, &proposal.id(), Mark::Sent).await?;
    if let Some(roster) = roster {
        sign_roster(db, &proposal.id(), roster).await?;
    }
    Ok(())
}

/// Notes that the server of a group answered.
pub(crate) async fn set_answered(
    db: &mut SqliteConnection,
    group: &GroupId,
    now: i64,
) -> Result<()> {
    query("UPDATE groups SET answered = ? WHERE id = ?")
        .bind(now)
        .bind(&group.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Stores the newest member list. `joined` says that this organization is in it, so the invitation is over.
pub(crate) async fn set_list(
    db: &mut SqliteConnection,
    list: &Verified<MemberList>,
    joined: bool,
) -> Result<()> {
    query(
        "UPDATE groups SET list = ?1, join_request = CASE WHEN ?2 THEN NULL ELSE join_request END
         WHERE id = ?3",
    )
    .bind(list.bytes())
    .bind(joined)
    .bind(&list.group.0[..])
    .execute(db)
    .await?;
    Ok(())
}

pub(crate) async fn set_invitation_sent(
    db: &mut SqliteConnection,
    invitation: &InvitationId,
) -> Result<()> {
    query("UPDATE invitations SET sent = 1 WHERE id = ?")
        .bind(&invitation.0[..])
        .execute(db)
        .await?;
    Ok(())
}

pub(crate) async fn remove_invitation(
    db: &mut SqliteConnection,
    invitation: &InvitationId,
) -> Result<()> {
    query("DELETE FROM invitations WHERE id = ?")
        .bind(&invitation.0[..])
        .execute(db)
        .await?;
    Ok(())
}

pub(crate) async fn add_proposal(
    db: &mut SqliteConnection,
    proposal: &Verified<Proposal>,
    size: u32,
) -> Result<()> {
    query("INSERT INTO proposals (id, group_id, document, size) VALUES (?, ?, ?, ?)")
        .bind(&proposal.id().0[..])
        .bind(&proposal.group.0[..])
        .bind(proposal.bytes())
        .bind(i64::from(size))
        .execute(db)
        .await?;
    Ok(())
}

type ProposalRow = (Vec<u8>, i64, bool, bool, Option<Vec<u8>>);

pub(crate) async fn proposals(db: &mut SqliteConnection, group: &Group) -> Result<Vec<Proposed>> {
    let rows: Vec<ProposalRow> = query_as(
        "SELECT document, size, sent, withdrawn, roster FROM proposals
         WHERE group_id = ? ORDER BY rowid",
    )
    .bind(&group.id.0[..])
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|(bytes, size, sent, withdrawn, roster)| {
            Ok(Proposed {
                document: document(&bytes, &group.charter.administrator)?,
                size: u32::try_from(size).unwrap_or(u32::MAX),
                sent,
                withdrawn,
                roster,
            })
        })
        .collect()
}

/// The group of a study that this installation proposed.
pub(crate) async fn group_of_proposal(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
) -> Result<Option<GroupId>> {
    let group: Option<Vec<u8>> = query_scalar("SELECT group_id FROM proposals WHERE id = ?")
        .bind(&proposal.0[..])
        .fetch_optional(db)
        .await?;
    group.map(id).transpose()
}

/// What the administrator did with a proposal.
#[derive(Clone, Copy)]
pub(crate) enum Mark {
    Sent,
    Withdrawn,
}

pub(crate) async fn mark_proposal(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    mark: Mark,
) -> Result<()> {
    let command = match mark {
        Mark::Sent => "UPDATE proposals SET sent = 1 WHERE id = ?",
        Mark::Withdrawn => "UPDATE proposals SET withdrawn = 1 WHERE id = ?",
    };
    query(command).bind(&proposal.0[..]).execute(db).await?;
    Ok(())
}

/// Removes a proposal that the server never accepted, also from the studies of this organization.
pub(crate) async fn remove_proposal(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
) -> Result<()> {
    query("DELETE FROM studies WHERE id = ?")
        .bind(&proposal.0[..])
        .execute(&mut *db)
        .await?;
    query("DELETE FROM proposals WHERE id = ?")
        .bind(&proposal.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Stores the only roster of a proposal, and returns the one that is stored.
pub(crate) async fn sign_roster(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    roster: &Verified<Roster>,
) -> Result<Vec<u8>> {
    query("UPDATE proposals SET roster = ? WHERE id = ? AND roster IS NULL")
        .bind(roster.bytes())
        .bind(&proposal.0[..])
        .execute(&mut *db)
        .await?;
    Ok(query_scalar("SELECT roster FROM proposals WHERE id = ?")
        .bind(&proposal.0[..])
        .fetch_one(db)
        .await?)
}

/// Adds a study that the administrator proposes.
pub(crate) async fn add_study(
    db: &mut SqliteConnection,
    proposal: &Verified<Proposal>,
    list: &Verified<MemberList>,
) -> Result<()> {
    query(
        "INSERT INTO studies (id, group_id, proposal, list, state) VALUES (?, ?, ?, ?, ?)
         ON CONFLICT DO NOTHING",
    )
    .bind(&proposal.id().0[..])
    .bind(&proposal.group.0[..])
    .bind(proposal.bytes())
    .bind(list.bytes())
    .bind(state_text(StudyState::Proposed)?)
    .execute(db)
    .await?;
    Ok(())
}

fn state_text(state: StudyState) -> Result<String> {
    serde_json::to_string(&state).map_err(|_| Error::Broken("a state cannot be written"))
}

fn read_study(row: StudyRow, administrator: &Identity) -> Result<Study> {
    let (
        study,
        group,
        proposal,
        list,
        state,
        approval,
        approved,
        approval_sent,
        roster,
        approvals,
        finished,
    ) = row;
    let start = roster
        .zip(approvals)
        .map(|(roster, approvals)| {
            let approvals: Documents = read(&approvals)?;
            Ok::<_, Error>(Start {
                roster: document(&roster, administrator)?,
                approvals: approvals
                    .documents
                    .iter()
                    .map(|approval| Verified::open(approval))
                    .collect::<Result<_, _>>()?,
            })
        })
        .transpose()?;
    Ok(Study {
        id: id(study)?,
        group: id(group)?,
        proposal: document(&proposal, administrator)?,
        list: document(&list, administrator)?,
        state: read(state.as_bytes())?,
        approval,
        approved,
        approval_sent,
        start,
        finished,
    })
}

macro_rules! select_studies {
    ($rest:literal) => {
        concat!(
            "SELECT id, group_id, proposal, list, state, approval, approved, approval_sent, roster, approvals, finished FROM studies ",
            $rest
        )
    };
}

pub(crate) async fn study(
    db: &mut SqliteConnection,
    study: &ProposalId,
    administrator: &Identity,
) -> Result<Study> {
    let row: Option<StudyRow> = query_as(select_studies!("WHERE id = ?"))
        .bind(&study.0[..])
        .fetch_optional(db)
        .await?;
    read_study(row.ok_or(Error::Unknown)?, administrator)
}

/// The studies of a group, from the newest one.
pub(crate) async fn studies(db: &mut SqliteConnection, group: &Group) -> Result<Vec<Study>> {
    let rows: Vec<StudyRow> = query_as(select_studies!("WHERE group_id = ? ORDER BY number DESC"))
        .bind(&group.id.0[..])
        .fetch_all(db)
        .await?;
    rows.into_iter()
        .map(|row| read_study(row, &group.charter.administrator))
        .collect()
}

/// The studies of a group that are not over.
pub(crate) async fn open_studies(
    db: &mut SqliteConnection,
    group: &GroupId,
) -> Result<Vec<ProposalId>> {
    let rows: Vec<(Vec<u8>, String)> = query_as("SELECT id, state FROM studies WHERE group_id = ?")
        .bind(&group.0[..])
        .fetch_all(db)
        .await?;
    let mut open = Vec::new();
    for (study, state) in rows {
        if !read::<StudyState>(state.as_bytes())?.is_over() {
            open.push(id(study)?);
        }
    }
    Ok(open)
}

/// The group and the state of a study, and whether the server knows that this member finished it.
pub(crate) async fn study_state(
    db: &mut SqliteConnection,
    study: &ProposalId,
) -> Result<Option<(GroupId, StudyState, bool)>> {
    let row: Option<(Vec<u8>, String, bool)> =
        query_as("SELECT group_id, state, finished FROM studies WHERE id = ?")
            .bind(&study.0[..])
            .fetch_optional(db)
            .await?;
    row.map(|(group, state, finished)| Ok((id(group)?, read(state.as_bytes())?, finished)))
        .transpose()
}

/// Moves a study to another state. It fails when the lifecycle does not allow it.
///
/// An end deletes every secret of the study and its rows.
pub(crate) async fn change_state(
    db: &mut SqliteConnection,
    study: &ProposalId,
    next: StudyState,
) -> Result<()> {
    let (_, state, _) = study_state(db, study).await?.ok_or(Error::Unknown)?;
    if !state.can_become(next) {
        return Err(Error::NotNow);
    }
    query("UPDATE studies SET state = ? WHERE id = ?")
        .bind(state_text(next)?)
        .bind(&study.0[..])
        .execute(&mut *db)
        .await?;
    if next.is_over() {
        query("UPDATE studies SET snapshot = NULL WHERE id = ?")
            .bind(&study.0[..])
            .execute(&mut *db)
            .await?;
        query("DELETE FROM attempts WHERE study = ?")
            .bind(&study.0[..])
            .execute(db)
            .await?;
    }
    Ok(())
}

pub(crate) async fn set_approval_sent(db: &mut SqliteConnection, study: &ProposalId) -> Result<()> {
    query("UPDATE studies SET approval_sent = 1 WHERE id = ?")
        .bind(&study.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Stores the documents of the start, when there are none yet.
pub(crate) async fn set_start(
    db: &mut SqliteConnection,
    study: &ProposalId,
    start: &Start,
) -> Result<bool> {
    let approvals = Documents {
        documents: start
            .approvals
            .iter()
            .map(|approval| approval.bytes().to_vec())
            .collect(),
    };
    let changed =
        query("UPDATE studies SET roster = ?, approvals = ? WHERE id = ? AND roster IS NULL")
            .bind(start.roster.bytes())
            .bind(write(&approvals)?)
            .bind(&study.0[..])
            .execute(db)
            .await?;
    Ok(changed.rows_affected() == 1)
}

pub(crate) async fn set_finished(db: &mut SqliteConnection, study: &ProposalId) -> Result<()> {
    query("UPDATE studies SET finished = 1 WHERE id = ?")
        .bind(&study.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Stores the answer to an invitation in a group that is already here.
pub(crate) async fn set_join(
    db: &mut SqliteConnection,
    group: &GroupId,
    request: Option<&[u8]>,
) -> Result<()> {
    query("UPDATE groups SET join_request = ?, join_sent = 0 WHERE id = ?")
        .bind(request)
        .bind(&group.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Notes that the server has the message of an attempt.
pub(crate) async fn set_message_sent(
    db: &mut SqliteConnection,
    study: &ProposalId,
    sum: SumId,
    stage: Stage,
) -> Result<()> {
    query("UPDATE attempts SET sent = 1 WHERE study = ? AND sum = ? AND stage = ?")
        .bind(&study.0[..])
        .bind(index(sum))
        .bind(stage as i64)
        .execute(db)
        .await?;
    Ok(())
}

/// Deletes the secrets of the attempts before this one. A server cannot go back to them.
pub(crate) async fn forget_before(
    db: &mut SqliteConnection,
    study: &ProposalId,
    sum: SumId,
) -> Result<()> {
    query("DELETE FROM attempts WHERE study = ? AND sum < ?")
        .bind(&study.0[..])
        .bind(index(sum))
        .execute(db)
        .await?;
    Ok(())
}

pub(crate) async fn add_count_list(
    db: &mut SqliteConnection,
    study: &ProposalId,
    sum: SumId,
    contributors: &BTreeSet<String>,
) -> Result<()> {
    query(
        "INSERT INTO count_lists (study, sum, contributors) VALUES (?, ?, ?) ON CONFLICT DO NOTHING",
    )
    .bind(&study.0[..])
    .bind(index(sum))
    .bind(write(contributors)?)
    .execute(db)
    .await?;
    Ok(())
}

pub(crate) async fn counts(
    db: &mut SqliteConnection,
    study: &ProposalId,
) -> Result<Option<CountsTotal>> {
    let row: Option<(Vec<u8>, Vec<u8>)> =
        query_as("SELECT basis, total FROM counts WHERE study = ?")
            .bind(&study.0[..])
            .fetch_optional(db)
            .await?;
    row.map(|(basis, total)| {
        Ok(CountsTotal {
            basis: Basis::from_bytes(&basis)
                .map_err(|_| Error::Broken("the contributors of a total cannot be read"))?,
            total: read(&total)?,
        })
    })
    .transpose()
}

/// Stores the total of the counts. The first one stays.
pub(crate) async fn add_counts(
    db: &mut SqliteConnection,
    study: &ProposalId,
    counts: &CountsTotal,
) -> Result<()> {
    query("INSERT INTO counts (study, basis, total) VALUES (?, ?, ?) ON CONFLICT DO NOTHING")
        .bind(&study.0[..])
        .bind(counts.basis.to_bytes())
        .bind(write(&counts.total)?)
        .execute(db)
        .await?;
    Ok(())
}
