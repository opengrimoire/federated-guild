//! Every SQL command. Each function works on one connection, so the caller decides what is one transaction.

use std::path::Path;
use std::time::Duration;

use guild_protocol::{GroupId, InvitationId, ListId, Message, Opened, ProposalId, SumId};
use guild_secagg::{Identity, Members};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{SqliteConnection, SqlitePool, query, query_as, query_scalar};

use crate::lifecycle::{Arrived, State};
use crate::{Error, Result};

/// Changes when the tables change. There is no conversion while the project has no users.
const VERSION: i64 = 1;
const CONNECTIONS: u32 = 4;
const BUSY: Duration = Duration::from_secs(10);

/// Creates the file so that only its owner can read it. SQLite uses the same rights for the files next to it.
fn create_private(path: &Path) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop)
}

/// Opens the database, and creates it when it does not exist.
///
/// # Errors
///
/// Fails when the file cannot be used, or another version of the program made it.
pub async fn open(path: &Path) -> Result<SqlitePool> {
    create_private(path).map_err(sqlx::Error::Io)?;
    let options = SqliteConnectOptions::new()
        .filename(path)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        // Members delete their secrets after the server says that it has a message, so it must be on the disk.
        .synchronous(SqliteSynchronous::Full)
        .busy_timeout(BUSY)
        .pragma("secure_delete", "ON");
    let pool = SqlitePoolOptions::new()
        .max_connections(CONNECTIONS)
        .connect_with(options)
        .await?;
    let version: i64 = query_scalar("PRAGMA user_version").fetch_one(&pool).await?;
    if version != 0 && version != VERSION {
        return Err(Error::Broken("another version of the program made it"));
    }
    sqlx::raw_sql(include_str!("schema.sql"))
        .execute(&pool)
        .await?;
    sqlx::raw_sql("PRAGMA user_version = 1")
        .execute(&pool)
        .await?;
    Ok(pool)
}

/// Empties the write-ahead log, so that deleted content leaves the disk. Returns whether it worked, because a reader can stop it.
pub async fn forget_deleted(pool: &SqlitePool) -> Result<bool> {
    let (busy, _, _): (i64, i64, i64) = query_as("PRAGMA wal_checkpoint(TRUNCATE)")
        .fetch_one(pool)
        .await?;
    Ok(busy == 0)
}

fn id<T: From<[u8; 32]>>(bytes: Vec<u8>) -> Result<T> {
    <[u8; 32]>::try_from(bytes)
        .map(T::from)
        .map_err(|_| Error::Broken("a hash has another length"))
}

fn count(number: i64) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

fn index(position: usize) -> i64 {
    i64::try_from(position).unwrap_or(i64::MAX)
}

fn position(index: i64) -> Result<usize> {
    usize::try_from(index)
        .ok()
        .filter(|position| *position < guild_secagg::MAX_GROUP)
        .ok_or(Error::Broken("a position is outside the group"))
}

fn sum_index(sum: SumId) -> i64 {
    index(sum.index())
}

fn kind_index(kind: Message) -> i64 {
    match kind {
        Message::Shares => 0,
        Message::Contribution => 1,
        Message::Confirmation => 2,
        Message::Reveal => 3,
        Message::Refusal => 4,
    }
}

/// How many groups exist.
pub async fn count_groups(db: &mut SqliteConnection) -> Result<u32> {
    let number = query_scalar("SELECT count(*) FROM groups")
        .fetch_one(db)
        .await?;
    Ok(count(number))
}

/// The charter of a group.
pub async fn charter(db: &mut SqliteConnection, group: &GroupId) -> Result<Option<Vec<u8>>> {
    Ok(query_scalar("SELECT charter FROM groups WHERE id = ?")
        .bind(&group.0[..])
        .fetch_optional(db)
        .await?)
}

/// Adds a group.
pub async fn add_group(db: &mut SqliteConnection, group: &GroupId, charter: &[u8]) -> Result<()> {
    query("INSERT INTO groups (id, charter) VALUES (?, ?)")
        .bind(&group.0[..])
        .bind(charter)
        .execute(db)
        .await?;
    Ok(())
}

/// The newest member list of a group: its hash and its version.
pub async fn newest_list(
    db: &mut SqliteConnection,
    group: &GroupId,
) -> Result<Option<(ListId, u32)>> {
    let row: Option<(Vec<u8>, i64)> =
        query_as("SELECT id, version FROM lists WHERE group_id = ? ORDER BY version DESC LIMIT 1")
            .bind(&group.0[..])
            .fetch_optional(db)
            .await?;
    row.map(|(list, version)| Ok((id(list)?, count(version))))
        .transpose()
}

/// A member list of a group.
pub async fn list(
    db: &mut SqliteConnection,
    group: &GroupId,
    list: &ListId,
) -> Result<Option<Vec<u8>>> {
    Ok(
        query_scalar("SELECT document FROM lists WHERE group_id = ? AND id = ?")
            .bind(&group.0[..])
            .bind(&list.0[..])
            .fetch_optional(db)
            .await?,
    )
}

/// Adds a version of the member list.
pub async fn add_list(
    db: &mut SqliteConnection,
    group: &GroupId,
    list: &ListId,
    version: u32,
    document: &[u8],
    members: impl Iterator<Item = Identity>,
) -> Result<()> {
    query("INSERT INTO lists (id, group_id, version, document) VALUES (?, ?, ?, ?)")
        .bind(&list.0[..])
        .bind(&group.0[..])
        .bind(i64::from(version))
        .bind(document)
        .execute(&mut *db)
        .await?;
    for member in members {
        query("INSERT INTO list_members (list_id, identity) VALUES (?, ?)")
            .bind(&list.0[..])
            .bind(&member.0[..])
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

/// Whether an organization is in a list.
pub async fn is_member(
    db: &mut SqliteConnection,
    list: &ListId,
    identity: &Identity,
) -> Result<bool> {
    let found: i64 =
        query_scalar("SELECT count(*) FROM list_members WHERE list_id = ? AND identity = ?")
            .bind(&list.0[..])
            .bind(&identity.0[..])
            .fetch_one(db)
            .await?;
    Ok(found > 0)
}

/// How many invitations a group has, and how many have an answer.
pub async fn count_invitations(db: &mut SqliteConnection, group: &GroupId) -> Result<(u32, u32)> {
    let (all, answered): (i64, i64) =
        query_as("SELECT count(*), count(request) FROM invitations WHERE group_id = ?")
            .bind(&group.0[..])
            .fetch_one(db)
            .await?;
    Ok((count(all), count(answered)))
}

/// The answer to an invitation. The outer option says whether the invitation exists.
pub async fn invitation(
    db: &mut SqliteConnection,
    group: &GroupId,
    invitation: &InvitationId,
) -> Result<Option<Option<Vec<u8>>>> {
    Ok(
        query_scalar("SELECT request FROM invitations WHERE group_id = ? AND id = ?")
            .bind(&group.0[..])
            .bind(&invitation.0[..])
            .fetch_optional(db)
            .await?,
    )
}

/// Adds an invitation without an answer.
pub async fn add_invitation(
    db: &mut SqliteConnection,
    group: &GroupId,
    invitation: &InvitationId,
) -> Result<()> {
    query("INSERT INTO invitations (id, group_id) VALUES (?, ?)")
        .bind(&invitation.0[..])
        .bind(&group.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Stores the answer to an invitation.
pub async fn answer_invitation(
    db: &mut SqliteConnection,
    invitation: &InvitationId,
    request: &[u8],
) -> Result<()> {
    query("UPDATE invitations SET request = ? WHERE id = ?")
        .bind(request)
        .bind(&invitation.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Removes an invitation and its answer.
pub async fn remove_invitation(
    db: &mut SqliteConnection,
    group: &GroupId,
    invitation: &InvitationId,
) -> Result<()> {
    query("DELETE FROM invitations WHERE group_id = ? AND id = ?")
        .bind(&group.0[..])
        .bind(&invitation.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// The answers of a group that wait for the administrator.
pub async fn requests(db: &mut SqliteConnection, group: &GroupId) -> Result<Vec<Vec<u8>>> {
    Ok(query_scalar(
        "SELECT request FROM invitations WHERE group_id = ? AND request IS NOT NULL ORDER BY id",
    )
    .bind(&group.0[..])
    .fetch_all(db)
    .await?)
}

/// A study without its large documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Study {
    /// The hash of the proposal.
    pub id: ProposalId,
    /// Its group.
    pub group: GroupId,
    /// The member list that can take part.
    pub list: ListId,
    /// Its state.
    pub state: State,
}

type StudyRow = (Vec<u8>, Vec<u8>, Vec<u8>, String);

fn read_study((proposal, group, list, state): StudyRow) -> Result<Study> {
    Ok(Study {
        id: id(proposal)?,
        group: id(group)?,
        list: id(list)?,
        state: serde_json::from_str(&state).map_err(|_| Error::Broken("a state is unknown"))?,
    })
}

/// Finds a study.
pub async fn study(db: &mut SqliteConnection, proposal: &ProposalId) -> Result<Option<Study>> {
    query_as("SELECT id, group_id, list_id, state FROM studies WHERE id = ?")
        .bind(&proposal.0[..])
        .fetch_optional(db)
        .await?
        .map(read_study)
        .transpose()
}

/// The studies that somebody can see: first the ones that are not over, then the newest ones. An administrator gives no identity and sees all.
pub async fn visible_studies(
    db: &mut SqliteConnection,
    group: &GroupId,
    identity: Option<&Identity>,
    limit: u32,
) -> Result<Vec<Study>> {
    let rows: Vec<StudyRow> = query_as(
        "SELECT id, group_id, list_id, state FROM studies
         WHERE group_id = ?1 AND (?2 IS NULL OR EXISTS (
             SELECT 1 FROM list_members WHERE list_members.list_id = studies.list_id AND identity = ?2))
         ORDER BY is_over, number DESC LIMIT ?3",
    )
    .bind(&group.0[..])
    .bind(identity.map(|identity| identity.0.to_vec()))
    .bind(i64::from(limit))
    .fetch_all(db)
    .await?;
    rows.into_iter().map(read_study).collect()
}

/// How many studies a group has, and how many are not over.
pub async fn count_studies(db: &mut SqliteConnection, group: &GroupId) -> Result<(u32, u32)> {
    let (all, over): (i64, i64) =
        query_as("SELECT count(*), coalesce(sum(is_over), 0) FROM studies WHERE group_id = ?")
            .bind(&group.0[..])
            .fetch_one(db)
            .await?;
    Ok((count(all), count(all - over)))
}

/// Adds a study that is open for approval.
pub async fn add_study(
    db: &mut SqliteConnection,
    study: &Study,
    proposal: &[u8],
    due: i64,
) -> Result<()> {
    query(
        "INSERT INTO studies (id, group_id, list_id, proposal, state, due) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&study.id.0[..])
    .bind(&study.group.0[..])
    .bind(&study.list.0[..])
    .bind(proposal)
    .bind(write_state(&study.state)?)
    .bind(due)
    .execute(db)
    .await?;
    Ok(())
}

fn write_state(state: &State) -> Result<String> {
    serde_json::to_string(state).map_err(|_| Error::Broken("a state has no text"))
}

/// Changes the state of a study.
pub async fn set_state(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    state: &State,
    due: Option<i64>,
) -> Result<()> {
    query("UPDATE studies SET state = ?, is_over = ?, due = ? WHERE id = ?")
        .bind(write_state(state)?)
        .bind(i64::from(state.is_over()))
        .bind(due)
        .bind(&proposal.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// Studies that need a look at a time.
pub async fn due_studies(db: &mut SqliteConnection, now: i64) -> Result<Vec<ProposalId>> {
    query_scalar("SELECT id FROM studies WHERE due IS NOT NULL AND due <= ? ORDER BY due")
        .bind(now)
        .fetch_all(db)
        .await?
        .into_iter()
        .map(id)
        .collect()
}

/// Studies that can continue after a restart.
pub async fn running_studies(db: &mut SqliteConnection) -> Result<Vec<ProposalId>> {
    query_scalar("SELECT id FROM studies WHERE is_over = 0")
        .fetch_all(db)
        .await?
        .into_iter()
        .map(id)
        .collect()
}

/// The signed proposal of a study.
pub async fn proposal(db: &mut SqliteConnection, proposal: &ProposalId) -> Result<Option<Vec<u8>>> {
    Ok(query_scalar("SELECT proposal FROM studies WHERE id = ?")
        .bind(&proposal.0[..])
        .fetch_optional(db)
        .await?)
}

/// The signed roster of a study.
pub async fn roster(db: &mut SqliteConnection, proposal: &ProposalId) -> Result<Option<Vec<u8>>> {
    let roster: Option<Option<Vec<u8>>> = query_scalar("SELECT roster FROM studies WHERE id = ?")
        .bind(&proposal.0[..])
        .fetch_optional(db)
        .await?;
    Ok(roster.flatten())
}

/// Stores the roster of a study.
pub async fn set_roster(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    roster: &[u8],
) -> Result<()> {
    query("UPDATE studies SET roster = ? WHERE id = ?")
        .bind(roster)
        .bind(&proposal.0[..])
        .execute(db)
        .await?;
    Ok(())
}

/// The approvals of a study.
pub async fn approvals(db: &mut SqliteConnection, proposal: &ProposalId) -> Result<Vec<Vec<u8>>> {
    Ok(
        query_scalar("SELECT document FROM approvals WHERE study = ? ORDER BY identity")
            .bind(&proposal.0[..])
            .fetch_all(db)
            .await?,
    )
}

/// How many organizations approved a study.
pub async fn count_approvals(db: &mut SqliteConnection, proposal: &ProposalId) -> Result<u32> {
    let number = query_scalar("SELECT count(*) FROM approvals WHERE study = ?")
        .bind(&proposal.0[..])
        .fetch_one(db)
        .await?;
    Ok(count(number))
}

/// The approval of one organization.
pub async fn approval(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    identity: &Identity,
) -> Result<Option<Vec<u8>>> {
    Ok(
        query_scalar("SELECT document FROM approvals WHERE study = ? AND identity = ?")
            .bind(&proposal.0[..])
            .bind(&identity.0[..])
            .fetch_optional(db)
            .await?,
    )
}

/// Adds an approval.
pub async fn add_approval(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    identity: &Identity,
    document: &[u8],
) -> Result<()> {
    query("INSERT INTO approvals (study, identity, document) VALUES (?, ?, ?)")
        .bind(&proposal.0[..])
        .bind(&identity.0[..])
        .bind(document)
        .execute(db)
        .await?;
    Ok(())
}

/// Who sent what in an attempt.
pub async fn arrived(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    sum: SumId,
) -> Result<Arrived> {
    let rows: Vec<(i64, i64)> =
        query_as("SELECT kind, position FROM messages WHERE study = ? AND sum = ?")
            .bind(&proposal.0[..])
            .bind(sum_index(sum))
            .fetch_all(db)
            .await?;
    let sent = |kind: Message| -> Result<Members> {
        rows.iter()
            .filter(|(row, _)| *row == kind_index(kind))
            .map(|(_, sender)| position(*sender))
            .collect()
    };
    Ok(Arrived {
        shares: sent(Message::Shares)?,
        contributions: sent(Message::Contribution)?,
        confirmations: sent(Message::Confirmation)?,
        reveals: sent(Message::Reveal)?,
        refusals: sent(Message::Refusal)?,
    })
}

/// One message.
pub async fn message(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    sum: SumId,
    kind: Message,
    sender: usize,
) -> Result<Option<Vec<u8>>> {
    Ok(query_scalar(
        "SELECT body FROM messages WHERE study = ? AND sum = ? AND kind = ? AND position = ?",
    )
    .bind(&proposal.0[..])
    .bind(sum_index(sum))
    .bind(kind_index(kind))
    .bind(index(sender))
    .fetch_optional(db)
    .await?)
}

/// All messages of one kind, in the order of the positions.
pub async fn messages(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    sum: SumId,
    kind: Message,
) -> Result<Vec<(usize, Vec<u8>)>> {
    let rows: Vec<(i64, Vec<u8>)> = query_as(
        "SELECT position, body FROM messages WHERE study = ? AND sum = ? AND kind = ? ORDER BY position",
    )
    .bind(&proposal.0[..])
    .bind(sum_index(sum))
    .bind(kind_index(kind))
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|(sender, body)| Ok((position(sender)?, body)))
        .collect()
}

/// Adds a message.
pub async fn add_message(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    sum: SumId,
    kind: Message,
    sender: usize,
    body: &[u8],
) -> Result<()> {
    query("INSERT INTO messages (study, sum, kind, position, body) VALUES (?, ?, ?, ?, ?)")
        .bind(&proposal.0[..])
        .bind(sum_index(sum))
        .bind(kind_index(kind))
        .bind(index(sender))
        .bind(body)
        .execute(db)
        .await?;
    Ok(())
}

/// Removes the messages of an attempt that failed.
pub async fn remove_attempt(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    sum: SumId,
) -> Result<()> {
    query("DELETE FROM messages WHERE study = ? AND sum = ?")
        .bind(&proposal.0[..])
        .bind(sum_index(sum))
        .execute(db)
        .await?;
    Ok(())
}

/// Removes what nobody needs after a total is open. The members check the total with the contributions.
pub async fn keep_contributions(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    sum: SumId,
) -> Result<()> {
    query("DELETE FROM messages WHERE study = ? AND sum = ? AND kind <> ?")
        .bind(&proposal.0[..])
        .bind(sum_index(sum))
        .bind(kind_index(Message::Contribution))
        .execute(db)
        .await?;
    Ok(())
}

/// Removes every message and total of a study.
pub async fn purge(db: &mut SqliteConnection, proposal: &ProposalId) -> Result<()> {
    for command in [
        "DELETE FROM messages WHERE study = ?",
        "DELETE FROM totals WHERE study = ?",
        "UPDATE studies SET due = NULL WHERE id = ?",
    ] {
        query(command)
            .bind(&proposal.0[..])
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

/// What the server keeps of an open total.
#[derive(Clone, Debug)]
pub struct Total {
    /// The sum and the loss that its selection assumed.
    pub opened: Opened,
    /// The opening, for the members.
    pub opening: Vec<u8>,
    /// The basis of the next sum.
    pub basis: Vec<u8>,
    /// The counts, when it is the first sum.
    pub counts: Option<Vec<i128>>,
}

const NUMBER: usize = size_of::<i128>();

/// Adds an open total.
pub async fn add_total(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    total: &Total,
) -> Result<()> {
    let counts = total.counts.as_ref().map(|counts| {
        counts
            .iter()
            .flat_map(|number| number.to_le_bytes())
            .collect::<Vec<_>>()
    });
    query(
        "INSERT INTO totals (study, sum, assumed_lost, opening, basis, counts) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&proposal.0[..])
    .bind(sum_index(total.opened.sum))
    .bind(i64::from(total.opened.assumed_lost))
    .bind(total.opening.as_slice())
    .bind(total.basis.as_slice())
    .bind(counts)
    .execute(db)
    .await?;
    Ok(())
}

/// The totals of a study that are open, from the first one.
pub async fn opened(db: &mut SqliteConnection, proposal: &ProposalId) -> Result<Vec<Opened>> {
    let rows: Vec<(i64, i64)> =
        query_as("SELECT sum, assumed_lost FROM totals WHERE study = ? ORDER BY sum")
            .bind(&proposal.0[..])
            .fetch_all(db)
            .await?;
    rows.into_iter()
        .map(|(sum, lost)| {
            let sum = SumId::ALL
                .into_iter()
                .find(|id| sum_index(*id) == sum)
                .ok_or(Error::Broken("a sum is unknown"))?;
            Ok(Opened {
                sum,
                assumed_lost: count(lost),
            })
        })
        .collect()
}

/// The opening of a total.
pub async fn opening(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    sum: SumId,
) -> Result<Option<Vec<u8>>> {
    Ok(
        query_scalar("SELECT opening FROM totals WHERE study = ? AND sum = ?")
            .bind(&proposal.0[..])
            .bind(sum_index(sum))
            .fetch_optional(db)
            .await?,
    )
}

/// The basis and the counts of a study, when its first sum is open.
pub async fn counts(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
) -> Result<Option<(Vec<u8>, Vec<i128>)>> {
    let row: Option<(Vec<u8>, Vec<u8>)> =
        query_as("SELECT basis, counts FROM totals WHERE study = ? AND counts IS NOT NULL")
            .bind(&proposal.0[..])
            .fetch_optional(db)
            .await?;
    row.map(|(basis, bytes)| {
        let (numbers, rest) = bytes.as_chunks::<NUMBER>();
        if rest.is_empty() {
            let counts = numbers.iter().copied().map(i128::from_le_bytes).collect();
            Ok((basis, counts))
        } else {
            Err(Error::Broken("a total has another length"))
        }
    })
    .transpose()
}

/// Notes that an organization needs nothing more, and returns how many said so.
pub async fn finish(
    db: &mut SqliteConnection,
    proposal: &ProposalId,
    identity: &Identity,
) -> Result<u32> {
    query("INSERT OR IGNORE INTO finished (study, identity) VALUES (?, ?)")
        .bind(&proposal.0[..])
        .bind(&identity.0[..])
        .execute(&mut *db)
        .await?;
    let number = query_scalar("SELECT count(*) FROM finished WHERE study = ?")
        .bind(&proposal.0[..])
        .fetch_one(db)
        .await?;
    Ok(count(number))
}
