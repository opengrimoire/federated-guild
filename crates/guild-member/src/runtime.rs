//! What the app and the program without a screen can ask for.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::future::poll_fn;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;

use guild_compute::{FrozenStudy, Table, check_size, group_refusal, preview};
use guild_protocol::{
    Approval, Charter, GroupId, Invitation, InvitationError, JoinRequest, ListId, Member,
    MemberList, Message, Phase, Proposal, ProposalId, Roster, ServerError, StudyStatus, SumId,
    Verified, limits, server_address,
};
use guild_secagg::{Identity, Prepared, SigningKey, system_random};
use guild_study::{Problem, Study};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Serialize;
use tokio::sync::Mutex as AsyncMutex;
use url::Url;
use zeroize::Zeroizing;

use crate::client::{Client, Tokens};
use crate::copy;
use crate::disclosure::{Disclosure, disclosure};
use crate::lifecycle::{Stop, StudyState};
use crate::store::{self, Creation, Group, Mark, Proposed, Snapshot, Store, StudyResult, new_key};
use crate::sum::{Worker, expected_stop, is_definite};
use crate::transport::Transport;
use crate::vault::VaultKey;
use crate::{Error, Result};

/// Gives the current time in seconds since 1970.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The clock of the system.
pub fn system_clock() -> Clock {
    Arc::new(|| Timestamp::now().as_second())
}

/// The runtime of one installation. An installation is one organization, in any number of groups.
pub struct Runtime<T> {
    pub(crate) store: Store,
    transport: T,
    clock: Clock,
    key: SigningKey,
    tokens: Tokens,
    /// What the server said about each study. It is only for people.
    phases: Mutex<HashMap<ProposalId, Seen>>,
    /// Studies of the server that need no other look in this run.
    looked: Mutex<HashSet<(Look, ProposalId)>>,
    polling: AsyncMutex<()>,
}

/// What the server said about a study, and when.
#[derive(Clone, Copy, Debug)]
struct Seen {
    phase: Phase,
    step_end: Option<i64>,
}

impl Seen {
    /// The end of a step stays the same while the step goes on, so that a slow answer does not move it.
    fn new(phase: Phase, last: Option<Self>, now: i64) -> Self {
        let Phase::Frozen(progress) = phase else {
            return Self {
                phase,
                step_end: None,
            };
        };
        let known = last.filter(|last| {
            matches!(last.phase, Phase::Frozen(last) if (last.sum, last.exchange) == (progress.sum, progress.exchange))
        });
        let end = now.saturating_add(i64::from(progress.seconds_left));
        Self {
            phase,
            step_end: known.and_then(|last| last.step_end).or(Some(end)),
        }
    }
}

/// Why this run looked at a study of the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Look {
    /// To find an approval of this organization that is not from here.
    Member,
    /// To find a study that this administrator signed before a copy.
    Administrator,
}

/// How soon the next poll is useful.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pace {
    /// Nothing runs.
    #[default]
    Idle,
    /// A study runs, and the others wait for this member.
    Active,
}

/// Something that did not work in a poll. The next poll tries it again.
#[derive(Debug)]
pub struct Trouble {
    /// The group.
    pub group: GroupId,
    /// The study, when it is only about one.
    pub study: Option<ProposalId>,
    /// The reason.
    pub error: Error,
}

/// The result of a poll.
#[derive(Debug, Default)]
pub struct Report {
    /// How soon the next poll is useful.
    pub pace: Pace,
    /// What did not work.
    pub troubles: Vec<Trouble>,
}

/// The place of this organization in a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Membership {
    /// It only administers the group.
    Outside,
    /// It answered an invitation, and the administrator has not added it yet.
    Waiting,
    /// It can take part in the next study.
    Member,
}

/// An invitation that nobody used yet.
#[derive(Clone, Serialize)]
pub struct InvitationView {
    /// The invited organization.
    pub name: String,
    /// The text to send to it. It is a secret between the administrator and this organization.
    pub text: String,
}

/// What an invitation says, before a person answers it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Invited {
    /// The group.
    pub group: GroupId,
    /// The name of the group.
    pub name: String,
    /// The address of its server.
    pub server: String,
    /// The name that this organization gets in the group.
    pub organization: String,
    /// The place of this organization now.
    pub membership: Membership,
}

/// The last copy that a person made of this installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct LastCopy {
    /// When, in seconds since 1970.
    pub made: Option<i64>,
    /// Studies that got numbers of this organization after it. The copy does not have their record.
    pub studies_after: u32,
}

/// A group as a person sees it.
#[derive(Clone, Serialize)]
pub struct GroupView {
    /// Its identifier.
    pub id: GroupId,
    /// Its name.
    pub name: String,
    /// The address of its server.
    pub server: String,
    /// Whether this installation administers it.
    pub is_administrator: bool,
    /// The place of this organization.
    pub membership: Membership,
    /// The names of the organizations.
    pub members: Vec<String>,
    /// Open invitations. Only the administrator has them.
    pub invitations: Vec<InvitationView>,
    /// When the server last answered, in seconds since 1970.
    pub answered: Option<i64>,
}

/// A study as a person sees it.
#[derive(Clone, Debug, Serialize)]
pub struct StudyView {
    /// Its identifier.
    pub id: ProposalId,
    /// Its group.
    pub group: GroupId,
    /// Its exact content.
    pub content: Study,
    /// The end of the approval in seconds since 1970.
    pub approval_end: i64,
    /// Organizations that were in the group when the administrator proposed it.
    pub invited: u32,
    /// Their names. An administrator without an own organization does not have them.
    pub asked: Option<Vec<String>>,
    /// When this organization approved it, in seconds since 1970.
    pub approved: Option<i64>,
    /// Its state for this organization. An administrator without an own organization has none.
    pub state: Option<StudyState>,
    /// Organizations that take part, after the start.
    pub participants: Option<Vec<String>>,
    /// When the last numbers of this organization left, in seconds since 1970.
    pub sent: Option<i64>,
    /// What the server said in the last poll.
    pub phase: Option<Phase>,
    /// When the current step ends without the computers that are off, by the clock of this computer.
    pub step_end: Option<i64>,
    /// Whether this installation can start or withdraw it.
    pub is_administrator: bool,
}

impl<T: Transport> Runtime<T> {
    /// Opens the local database, and creates it with a new key for the organization when it does not exist.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be used, or when `key` does not open it.
    pub async fn open(database: &Path, key: &VaultKey, transport: T, clock: Clock) -> Result<Self> {
        let store = Store::open(database, key).await?;
        let key = store.identity().await?;
        Ok(Self {
            store,
            transport,
            clock,
            key,
            tokens: Tokens::default(),
            phases: Mutex::default(),
            looked: Mutex::default(),
            polling: AsyncMutex::default(),
        })
    }

    /// Closes the database.
    pub async fn close(&self) {
        self.store.close().await;
    }

    /// The public key of this organization.
    pub fn identity(&self) -> Identity {
        Identity::from(&self.key)
    }

    #[cfg(test)]
    pub(crate) fn key_bytes(&self) -> [u8; 32] {
        self.key.to_bytes()
    }

    fn client<'a>(&'a self, group: &'a Group, key: &'a SigningKey) -> Client<'a, T> {
        Client {
            transport: &self.transport,
            tokens: &self.tokens,
            server: &group.server,
            group: group.id,
            key,
        }
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    /// The date in UTC, for the rules about recent periods.
    ///
    /// # Errors
    ///
    /// Fails when the clock of the system is not valid.
    pub fn today(&self) -> Result<Date> {
        let now = Timestamp::from_second(self.now())
            .map_err(|_| Error::Broken("the clock of the system is not valid"))?;
        Ok(TimeZone::UTC.to_datetime(now).date())
    }

    async fn group(&self, group: &GroupId) -> Result<Group> {
        self.store
            .group(&mut *self.store.read().await?, group)
            .await
    }

    // Groups.

    /// Creates a group on a server. This installation administers it. `organization` is the name of the own organization, when it takes part itself.
    ///
    /// # Errors
    ///
    /// Fails when a name or the address is not valid, or when the server does not accept the group. Then nothing stays here.
    pub async fn create_group(
        &self,
        server: &str,
        name: &str,
        code: Option<String>,
        organization: Option<&str>,
    ) -> Result<GroupId> {
        let key = new_key();
        let charter = Charter::new(name.to_owned(), &key, &mut system_random());
        let charter = Verified::sign(charter, &key)?;
        let id = charter.id();
        let list = organization
            .map(|name| {
                let empty = MemberList {
                    group: id,
                    version: 0,
                    members: Vec::new(),
                };
                let member = Member {
                    identity: self.identity(),
                    name: name.to_owned(),
                };
                Verified::sign(empty.with(member), &key)
            })
            .transpose()?;
        let group = Group {
            id,
            server: server_address(server)?,
            charter,
            administrator: Some(key),
            creation: Some(Creation { code }),
            join_request: None,
            join_sent: false,
            list,
            answered: None,
        };
        let mut db = self.store.write().await?;
        self.store.add_group(&mut db, &group).await?;
        db.commit().await?;
        let mut sent = self.send_group(&group).await;
        if sent.as_ref().is_err_and(|error| !is_definite(error)) {
            // The server can have the group although its answer was lost. It accepts the same group again.
            sent = self.send_group(&group).await;
        }
        if let Err(error) = sent {
            let mut db = self.store.write().await?;
            store::remove_group(&mut db, &id).await?;
            db.commit().await?;
            return Err(error);
        }
        Ok(id)
    }

    async fn send_group(&self, group: &Group) -> Result<()> {
        let (Some(creation), Some(key)) = (&group.creation, &group.administrator) else {
            return Ok(());
        };
        self.client(group, key)
            .create(group.charter.bytes(), creation.code.clone())
            .await?;
        let mut db = self.store.write().await?;
        store::set_created(&mut db, &group.id).await?;
        db.commit().await?;
        Ok(())
    }

    /// Makes an invitation for one organization. Its text is a secret for that organization. The app admits who answers it without another question.
    ///
    /// # Errors
    ///
    /// Fails when the name is not valid or already used in the group, or when the group has no place for another organization.
    pub async fn invite(&self, group: &GroupId, name: &str) -> Result<Zeroizing<String>> {
        let group = self.group(group).await?;
        let key = group
            .administrator
            .as_ref()
            .ok_or(Error::NotAdministrator)?;
        let invitation = Invitation::new(
            group.server.as_str(),
            group.id,
            name.to_owned(),
            &mut system_random(),
        )?;
        let mut db = self.store.write().await?;
        let waiting = self.store.invitations(&mut db, &group.id).await?;
        let members = group.list.iter().flat_map(|list| &list.members);
        let used = waiting.len() + group.list.as_ref().map_or(0, |list| list.members.len());
        if used >= limits::MEMBERS {
            return Err(Error::FullGroup);
        }
        let is_used = waiting
            .iter()
            .map(|(invitation, _)| invitation.name())
            .chain(members.map(|member| member.name.as_str()))
            .any(|used| used.to_lowercase() == name.to_lowercase());
        if is_used {
            return Err(InvitationError::Name.into());
        }
        self.store.add_invitation(&mut db, &invitation).await?;
        db.commit().await?;
        match self.send_invitation(&group, key, &invitation).await {
            Err(error) if is_definite(&error) => {
                let mut db = self.store.write().await?;
                store::remove_invitation(&mut db, &invitation.id()).await?;
                db.commit().await?;
                Err(error)
            }
            // The next poll sends it again.
            _ => Ok(invitation.to_text()),
        }
    }

    async fn send_invitation(
        &self,
        group: &Group,
        key: &SigningKey,
        invitation: &Invitation,
    ) -> Result<()> {
        self.client(group, key).invite(&invitation.id()).await?;
        let mut db = self.store.write().await?;
        store::set_invitation_sent(&mut db, &invitation.id()).await?;
        db.commit().await?;
        Ok(())
    }

    /// Reads an invitation without an answer to it. Nothing changes here or on the server.
    ///
    /// # Errors
    ///
    /// Fails when the invitation is damaged, or when the server has another group.
    pub async fn look(&self, invitation: &str) -> Result<Invited> {
        let invitation: Invitation = invitation.trim().parse()?;
        let group = match self.group(&invitation.group()).await {
            Err(Error::Unknown) => self.invited_group(&invitation).await?,
            known => known?,
        };
        Ok(Invited {
            group: group.id,
            name: group.charter.name.clone(),
            server: group.server.to_string(),
            organization: invitation.name().to_owned(),
            membership: self.membership(&group),
        })
    }

    /// Answers an invitation.
    ///
    /// # Errors
    ///
    /// Fails when the invitation is damaged or used, when the server has another group, or when this organization is already in the group.
    pub async fn join(&self, invitation: &str) -> Result<GroupId> {
        let invitation: Invitation = invitation.trim().parse()?;
        let id = invitation.group();
        let request = invitation.accept(&self.key)?;
        let known = match self.group(&id).await {
            Ok(group) => Some(group),
            Err(Error::Unknown) => None,
            Err(error) => return Err(error),
        };
        let is_new = known.is_none();
        let mut group = match known {
            Some(group) if self.is_member(&group) => return Err(Error::NotNow),
            Some(group) => group,
            None => self.invited_group(&invitation).await?,
        };
        let earlier = group.join_request.replace(request.bytes().to_vec());
        let mut db = self.store.write().await?;
        if !self.store.add_group(&mut db, &group).await? {
            store::set_join(&mut db, &id, Some(request.bytes())).await?;
        }
        db.commit().await?;
        match self.send_join(&group).await {
            Err(error) if is_definite(&error) => {
                let mut db = self.store.write().await?;
                if is_new {
                    store::remove_group(&mut db, &id).await?;
                } else {
                    // The administrator can have accepted the earlier answer already.
                    store::set_join(&mut db, &id, earlier.as_deref()).await?;
                }
                db.commit().await?;
                Err(error)
            }
            // The next poll sends it again.
            _ => Ok(id),
        }
    }

    async fn invited_group(&self, invitation: &Invitation) -> Result<Group> {
        let id = invitation.group();
        let client = Client {
            transport: &self.transport,
            tokens: &self.tokens,
            server: invitation.server(),
            group: id,
            key: &self.key,
        };
        // The invitation has the hash of the charter, so the server cannot give another administrator.
        let charter: Verified<Charter> = Verified::open(&client.charter().await?)?;
        if charter.id() != id {
            return Err(Error::Contradiction("another group"));
        }
        Ok(Group {
            id,
            server: invitation.server().clone(),
            charter,
            administrator: None,
            creation: None,
            join_request: None,
            join_sent: false,
            list: None,
            answered: None,
        })
    }

    async fn send_join(&self, group: &Group) -> Result<()> {
        let Some(request) = &group.join_request else {
            return Ok(());
        };
        self.client(group, &self.key).join(request).await?;
        let mut db = self.store.write().await?;
        store::set_join_sent(&mut db, &group.id).await?;
        db.commit().await?;
        Ok(())
    }

    fn is_member(&self, group: &Group) -> bool {
        group
            .list
            .as_ref()
            .is_some_and(|list| list.member(&self.identity()).is_some())
    }

    fn membership(&self, group: &Group) -> Membership {
        if self.is_member(group) {
            Membership::Member
        } else if group.join_request.is_some() {
            Membership::Waiting
        } else {
            Membership::Outside
        }
    }

    /// The groups of this installation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn groups(&self) -> Result<Vec<GroupView>> {
        let mut db = self.store.read().await?;
        let mut views = Vec::new();
        for group in self.store.groups(&mut db).await? {
            let invitations = self.store.invitations(&mut db, &group.id).await?;
            let members = group.list.iter().flat_map(|list| &list.members);
            views.push(GroupView {
                id: group.id,
                name: group.charter.name.clone(),
                server: group.server.to_string(),
                is_administrator: group.administrator.is_some(),
                membership: self.membership(&group),
                members: members.map(|member| member.name.clone()).collect(),
                invitations: invitations
                    .iter()
                    .map(|(invitation, _)| InvitationView {
                        name: invitation.name().to_owned(),
                        text: invitation.to_text().to_string(),
                    })
                    .collect(),
                answered: group.answered,
            });
        }
        Ok(views)
    }

    // Studies of an administrator.

    /// Whether a new study could not start after the studies that already started, when every member of the group takes part. With fewer members, the check at the start can still refuse it.
    ///
    /// # Errors
    ///
    /// Fails when this installation does not administer the group.
    pub async fn refusal(&self, group: &GroupId, study: &Study) -> Result<Option<Stop>> {
        let group = self.group(group).await?;
        if group.administrator.is_none() {
            return Err(Error::NotAdministrator);
        }
        let mut db = self.store.read().await?;
        let earlier = store::proposals(&mut db, &group).await?;
        drop(db);
        let members = group.list.iter().flat_map(|list| &list.members);
        let members = members.map(|member| member.identity).collect();
        match check_group(&group, &earlier, study, members) {
            Err(Error::UnsafeGroup(refusal)) => Ok(Some(refusal.into())),
            checked => checked.map(|()| None),
        }
    }

    /// Proposes a study to the members that the group has now.
    ///
    /// # Errors
    ///
    /// Fails when the study is not valid, too large or too recent, when the group is too small, or when the server does not accept it.
    pub async fn propose(
        &self,
        group: &GroupId,
        study: Study,
        approval_end: i64,
        exchange_seconds: u32,
    ) -> Result<ProposalId> {
        let group = self.group(group).await?;
        let key = group
            .administrator
            .as_ref()
            .ok_or(Error::NotAdministrator)?;
        let problems: Vec<Problem> = [study.problems(), study.timing_problems(self.today()?)]
            .into_iter()
            .flatten()
            .collect();
        if !problems.is_empty() {
            return Err(Error::Study(problems));
        }
        let size = |list: &Verified<MemberList>| u32::try_from(list.members.len());
        let found = group.list.as_ref().map_or(Ok(0), size).unwrap_or(u32::MAX);
        let required = study.rules.min_group;
        let Some(list) = group.list.as_ref().filter(|_| found >= required) else {
            return Err(Error::TooFew { found, required });
        };
        check_size(&study, found)?;
        let proposal = Proposal {
            group: group.id,
            members: list.id(),
            study,
            approval_end,
            exchange_seconds,
        };
        let proposal = Verified::sign(proposal, key)?;
        let id = proposal.id();
        let mut db = self.store.write().await?;
        store::add_proposal(&mut db, &proposal, found).await?;
        if self.is_member(&group) {
            store::add_study(&mut db, &proposal, list).await?;
        }
        db.commit().await?;
        match self.send_proposal(&group, key, &proposal).await {
            Err(error) if is_definite(&error) => {
                self.forget_proposal(&id).await?;
                Err(error)
            }
            // The next poll sends it again.
            _ => Ok(id),
        }
    }

    async fn forget_proposal(&self, id: &ProposalId) -> Result<()> {
        let mut db = self.store.write().await?;
        store::remove_proposal(&mut db, id).await?;
        db.commit().await?;
        Ok(())
    }

    async fn send_proposal(
        &self,
        group: &Group,
        key: &SigningKey,
        proposal: &Verified<Proposal>,
    ) -> Result<()> {
        let client = self.client(group, key);
        // The server needs the list of the proposal first.
        if let Some(list) = &group.list
            && client.status().await?.members != Some(list.id())
        {
            client.add_list(list.bytes()).await?;
        }
        client.propose(proposal.bytes()).await?;
        self.mark(&proposal.id(), Mark::Sent).await
    }

    async fn mark(&self, proposal: &ProposalId, mark: Mark) -> Result<()> {
        let mut db = self.store.write().await?;
        store::mark_proposal(&mut db, proposal, mark).await?;
        db.commit().await?;
        Ok(())
    }

    async fn proposed(&self, proposal: &ProposalId) -> Result<(Group, Proposed)> {
        let mut db = self.store.read().await?;
        let group = store::group_of_proposal(&mut db, proposal)
            .await?
            .ok_or(Error::NotAdministrator)?;
        let group = self.store.group(&mut db, &group).await?;
        let proposed = store::proposals(&mut db, &group)
            .await?
            .into_iter()
            .find(|proposed| &proposed.document.id() == proposal)
            .ok_or(Error::Unknown)?;
        Ok((group, proposed))
    }

    /// Starts a study with the organizations that approved until now. Without this call it starts when everybody approved, or at the end of the approval.
    ///
    /// # Errors
    ///
    /// Fails when too few organizations approved, or when the study is not open any more.
    pub async fn start(&self, proposal: &ProposalId) -> Result<()> {
        let (group, proposed) = self.proposed(proposal).await?;
        self.sign_start(&group, &proposed).await
    }

    async fn sign_start(&self, group: &Group, proposed: &Proposed) -> Result<()> {
        let key = group
            .administrator
            .as_ref()
            .ok_or(Error::NotAdministrator)?;
        if proposed.withdrawn {
            return Err(Error::NotNow);
        }
        let id = proposed.document.id();
        let client = self.client(group, key);
        let roster = match &proposed.roster {
            Some(roster) => roster.clone(),
            None => {
                let list = client.list(&proposed.document.members).await?;
                let list: Verified<MemberList> =
                    Verified::open_from(&list, &group.charter.administrator)?;
                if list.id() != proposed.document.members {
                    return Err(Error::Contradiction("another member list"));
                }
                let mut seen = BTreeSet::new();
                let approvals: Vec<Verified<Approval>> = client
                    .approvals(&id)
                    .await?
                    .iter()
                    .filter_map(|approval| Verified::<Approval>::open(approval).ok())
                    .filter(|approval| {
                        approval.proposal == id
                            && list.member(&approval.member).is_some()
                            && seen.insert(approval.member)
                    })
                    .collect();
                let found = u32::try_from(approvals.len()).unwrap_or(u32::MAX);
                let required = proposed.document.study.rules.min_group;
                if found < required {
                    return Err(Error::TooFew { found, required });
                }
                let roster = Roster::new(id, &approvals);
                let mut db = self.store.write().await?;
                let earlier = store::proposals(&mut db, group).await?;
                check_group(
                    group,
                    &earlier,
                    &proposed.document.study,
                    roster.identities(),
                )?;
                self.check_own_history(&mut db, group, &id, roster.identities())
                    .await?;
                let roster = Verified::sign(roster, key)?;
                // There is only one roster for a proposal, whatever happens to this program.
                let roster = store::sign_roster(&mut db, &id, &roster).await?;
                db.commit().await?;
                roster
            }
        };
        client.start(&id, &roster).await
    }

    /// Checks the group of a study against the results of the own organization, when it takes part. The other members would refuse the same group after the start.
    async fn check_own_history(
        &self,
        db: &mut sqlx::SqliteConnection,
        group: &Group,
        id: &ProposalId,
        members: BTreeSet<Identity>,
    ) -> Result<()> {
        let is_approved = store::study_state(db, id)
            .await?
            .is_some_and(|(_, state, _)| state == StudyState::Approved);
        if !is_approved || !members.contains(&self.identity()) {
            return Ok(());
        }
        let study = store::study(db, id, &group.charter.administrator).await?;
        match expected_stop(&self.store, db, &study, members).await? {
            Some(refusal) => Err(Error::UnsafeGroup(refusal)),
            None => Ok(()),
        }
    }

    /// Withdraws a study that has not started.
    ///
    /// # Errors
    ///
    /// Fails when the study started or ended.
    pub async fn withdraw(&self, proposal: &ProposalId) -> Result<()> {
        let (group, proposed) = self.proposed(proposal).await?;
        let key = group
            .administrator
            .as_ref()
            .ok_or(Error::NotAdministrator)?;
        if proposed.roster.is_some() {
            return Err(Error::NotNow);
        }
        if !proposed.sent {
            return self.forget_proposal(proposal).await;
        }
        self.client(&group, key).withdraw(proposal).await?;
        self.mark(proposal, Mark::Withdrawn).await
    }

    // Studies of a member.

    async fn study(&self, proposal: &ProposalId) -> Result<(Group, store::Study)> {
        let mut db = self.store.read().await?;
        let (group, ..) = store::study_state(&mut db, proposal)
            .await?
            .ok_or(Error::Unknown)?;
        let group = self.store.group(&mut db, &group).await?;
        let study = store::study(&mut db, proposal, &group.charter.administrator).await?;
        Ok((group, study))
    }

    /// Approves the exact content of a study with these rows. The rows stay on this computer, encrypted, until the study ends. A change in the original file does not change them.
    ///
    /// # Errors
    ///
    /// Fails when the study is not acceptable or not open, or when the rows do not fit it.
    pub async fn approve(&self, proposal: &ProposalId, snapshot: &Snapshot) -> Result<()> {
        let (group, mut study) = self.study(proposal).await?;
        if !study.state.can_become(StudyState::Approved)
            || self.now() >= study.proposal.approval_end
        {
            return Err(Error::NotNow);
        }
        let content = &study.proposal.study;
        let problems = content.timing_problems(self.today()?);
        if !problems.is_empty() {
            return Err(Error::Study(problems));
        }
        check_size(
            content,
            u32::try_from(study.list.members.len()).unwrap_or(u32::MAX),
        )?;
        if !snapshot.sources.fit(content) {
            return Err(Error::Sources);
        }
        {
            let mut db = self.store.read().await?;
            self.store
                .check_sources(&mut db, proposal, content, &snapshot.sources)
                .await?
                .map_err(Error::ChangedSources)?;
        }
        // A person can only approve numbers that the program can show, so a model ends here.
        preview(content, &Table::new(content, snapshot.rows.clone())?)?;

        let mut states = Vec::new();
        let mut keys = Vec::new();
        for sum in SumId::ALL {
            let context = sum.context(proposal);
            let (state, public) = Prepared::new(&self.key, context, &mut system_random());
            states.push((sum, state.to_bytes()));
            keys.push(public);
        }
        let approval = Approval {
            proposal: *proposal,
            member: self.identity(),
            keys,
        };
        let approval = Verified::sign(approval, &self.key)?;
        let mut db = self.store.write().await?;
        let is_first = self
            .store
            .approve(&mut db, proposal, &approval, snapshot, &states, self.now())
            .await?;
        if !is_first {
            return Err(Error::NotNow);
        }
        store::change_state(&mut db, proposal, StudyState::Approved).await?;
        db.commit().await?;

        study.state = StudyState::Approved;
        study.approval = Some(approval.bytes().to_vec());
        let client = self.client(&group, &self.key);
        // The decision is on the disk, so an error here is not an error of the approval. The next poll sends it again and reports what the server says.
        let _ = self.worker(&group, &client).send_approval(&study).await;
        Ok(())
    }

    /// Says no to a study. The server does not learn it, and the person can still approve it later.
    ///
    /// # Errors
    ///
    /// Fails when there was already a decision.
    pub async fn decline(&self, proposal: &ProposalId) -> Result<()> {
        self.decide(proposal, StudyState::Declined).await
    }

    /// Stops the help of this organization in a study that it approved. Its numbers can already be in a total when that total only waits for the last step.
    ///
    /// # Errors
    ///
    /// Fails when the organization does not take part.
    pub async fn stop(&self, proposal: &ProposalId) -> Result<()> {
        let reason = Stop::Person;
        self.decide(proposal, StudyState::Stopped { reason }).await
    }

    async fn decide(&self, proposal: &ProposalId, next: StudyState) -> Result<()> {
        let mut db = self.store.write().await?;
        store::change_state(&mut db, proposal, next).await?;
        db.commit().await?;
        Ok(())
    }

    /// The studies of all groups, from the newest one in each group.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn studies(&self) -> Result<Vec<StudyView>> {
        let mut db = self.store.read().await?;
        let mut views = Vec::new();
        let last_sent = store::last_sent(&mut db).await?;
        for group in self.store.groups(&mut db).await? {
            let is_administrator = group.administrator.is_some();
            let studies = store::studies(&mut db, &group).await?;
            let own: BTreeSet<ProposalId> = studies.iter().map(|study| study.id).collect();
            for study in studies {
                let participants = study.start.as_ref().map(|start| {
                    let identities = start.roster.identities();
                    let members = study.list.members.iter();
                    members
                        .filter(|member| identities.contains(&member.identity))
                        .map(|member| member.name.clone())
                        .collect()
                });
                let seen = self.seen(&study.id);
                views.push(StudyView {
                    id: study.id,
                    group: study.group,
                    content: study.proposal.study.clone(),
                    approval_end: study.proposal.approval_end,
                    invited: u32::try_from(study.list.members.len()).unwrap_or(u32::MAX),
                    asked: Some(names(&study.list)),
                    approved: study.approved,
                    state: Some(study.state),
                    participants,
                    sent: last_sent.get(&study.id.0[..]).copied(),
                    phase: seen.map(|seen| seen.phase),
                    step_end: seen.and_then(|seen| seen.step_end),
                    is_administrator,
                });
            }
            let proposed = store::proposals(&mut db, &group).await?;
            for proposed in proposed.into_iter().rev() {
                let id = proposed.document.id();
                if own.contains(&id) {
                    continue;
                }
                let seen = self.seen(&id);
                views.push(StudyView {
                    id,
                    group: group.id,
                    content: proposed.document.study.clone(),
                    approval_end: proposed.document.approval_end,
                    invited: proposed.size,
                    asked: None,
                    approved: None,
                    state: None,
                    participants: None,
                    sent: None,
                    phase: seen.map(|seen| seen.phase),
                    step_end: seen.and_then(|seen| seen.step_end),
                    is_administrator,
                });
            }
        }
        Ok(views)
    }

    fn seen(&self, study: &ProposalId) -> Option<Seen> {
        let phases = self.phases.lock().unwrap_or_else(PoisonError::into_inner);
        phases.get(study).copied()
    }

    /// The result of a study, when it is here.
    ///
    /// # Errors
    ///
    /// Fails when the study is not known.
    pub async fn result(&self, proposal: &ProposalId) -> Result<Option<StudyResult>> {
        let mut db = self.store.read().await?;
        self.store.result(&mut db, proposal).await
    }

    /// Everything that left this computer for a study, or nothing when no number left.
    ///
    /// # Errors
    ///
    /// Fails when the record cannot be read, or has no words yet, as for a model.
    pub async fn disclosure(&self, proposal: &ProposalId) -> Result<Option<Disclosure>> {
        let mut db = self.store.read().await?;
        let sent = self.store.sent(&mut db, proposal).await?;
        drop(db);
        disclosure(sent)
    }

    // Files of the person.

    /// Keeps how a person connected a file, to begin with it in the next study of the group.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be used.
    pub async fn keep_connection(
        &self,
        group: &GroupId,
        fields: &BTreeSet<String>,
        content: &[u8],
    ) -> Result<()> {
        let mut db = self.store.write().await?;
        self.store
            .set_connection(&mut db, group, fields, content)
            .await?;
        db.commit().await?;
        Ok(())
    }

    /// The kept connection that shares most fields with a study.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connection(
        &self,
        group: &GroupId,
        fields: &BTreeSet<String>,
    ) -> Result<Option<Zeroizing<Vec<u8>>>> {
        let mut db = self.store.read().await?;
        self.store.connection(&mut db, group, fields).await
    }

    /// Writes an encrypted copy of this installation to a file, and returns the key that opens it. `folder` is a private place for a draft. The copy has no rows, and [`crate::restore`] reads it.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be written.
    pub async fn copy(&self, folder: &Path, target: &Path) -> Result<VaultKey> {
        let now = self.now();
        let key = copy::make(&self.store, folder, target).await?;
        // Without its key, a complete copy is worth nothing. So the key comes back also when this note fails.
        let _ = self.note_copy(now).await;
        Ok(key)
    }

    async fn note_copy(&self, now: i64) -> Result<()> {
        let mut db = self.store.write().await?;
        store::set_copied(&mut db, now).await?;
        db.commit().await?;
        Ok(())
    }

    /// The last copy that a person made.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn last_copy(&self) -> Result<LastCopy> {
        let (made, studies_after) = store::copied(&mut *self.store.read().await?).await?;
        Ok(LastCopy {
            made,
            studies_after,
        })
    }

    // The work in the background.

    /// Asks each server for news, and does everything that is possible now. A problem in one study does not stop the others, and a slow server does not stop the work with another one.
    ///
    /// # Errors
    ///
    /// Fails only when the local database cannot be used.
    pub async fn poll(&self) -> Result<Report> {
        let _only = self.polling.lock().await;
        let mut db = self.store.read().await?;
        let groups = self.store.groups(&mut db).await?;
        drop(db);
        let mut servers: BTreeMap<Url, Vec<Group>> = BTreeMap::new();
        for group in groups {
            servers.entry(group.server.clone()).or_default().push(group);
        }
        let work = servers.into_values().map(|groups| self.poll_server(groups));
        let mut report = Report::default();
        for part in together(work).await {
            let part = part?;
            report.pace = report.pace.max(part.pace);
            report.troubles.extend(part.troubles);
        }
        self.store.forget_deleted().await?;
        Ok(report)
    }

    async fn poll_server(&self, groups: Vec<Group>) -> Result<Report> {
        let mut report = Report::default();
        for group in groups {
            let id = group.id;
            self.expire(&group).await?;
            if let Err(error) = self.administer(group, &mut report).await {
                report.trouble(id, None, error);
            }
            // The administrator can change the list a moment ago.
            let group = self.group(&id).await?;
            if let Err(error) = self.follow(group, &mut report).await {
                report.trouble(id, None, error);
            }
        }
        Ok(report)
    }

    /// Ends the studies whose time is over, also when their server never answers again. The end deletes the rows and the secrets.
    async fn expire(&self, group: &Group) -> Result<()> {
        let mut db = self.store.read().await?;
        let mut late = Vec::new();
        for id in store::open_studies(&mut db, &group.id).await? {
            let study = store::study(&mut db, &id, &group.charter.administrator).await?;
            if self.now() >= last_moment(&study.proposal) {
                late.push(id);
            }
        }
        drop(db);
        for id in late {
            let mut db = self.store.write().await?;
            store::change_state(&mut db, &id, StudyState::Expired).await?;
            db.commit().await?;
        }
        Ok(())
    }

    /// The part of the administrator.
    async fn administer(&self, mut group: Group, report: &mut Report) -> Result<()> {
        let Some(key) = group.administrator.clone() else {
            return Ok(());
        };
        self.send_group(&group).await?;
        let id = group.id;
        let server = group.server.clone();
        let client = Client {
            transport: &self.transport,
            tokens: &self.tokens,
            server: &server,
            group: id,
            key: &key,
        };
        let status = client.status().await?;
        self.answered(&group).await?;
        if status.members != group.list.as_ref().map(Verified::id) {
            self.agree_on_list(&client, &mut group, status.members)
                .await?;
        }
        self.find_proposals(&client, &group, &status.studies)
            .await?;
        let mut db = self.store.read().await?;
        let invitations = self.store.invitations(&mut db, &id).await?;
        let proposals = store::proposals(&mut db, &group).await?;
        drop(db);
        // An invitation or an answer that fails does not stop the studies.
        for (invitation, _) in invitations.iter().filter(|(_, sent)| !sent) {
            if let Err(error) = self.send_invitation(&group, &key, invitation).await {
                report.trouble(id, None, error);
                break;
            }
        }
        if status.waiting > 0
            && let Err(error) = self.admit(&client, &mut group, &key, &invitations).await
        {
            report.trouble(id, None, error);
        }
        for proposed in proposals {
            let study = proposed.document.id();
            let state = status
                .studies
                .iter()
                .find(|status| status.proposal == study)
                .map(|status| status.state);
            self.remember(&study, state);
            if let Err(error) = self.lead(&group, &key, &proposed, state).await {
                report.trouble(id, Some(study), error);
            }
        }
        Ok(())
    }

    async fn answered(&self, group: &Group) -> Result<()> {
        let now = self.now();
        if group
            .answered
            .is_none_or(|answered| now - answered >= MINUTE)
        {
            let mut db = self.store.write().await?;
            store::set_answered(&mut db, &group.id, now).await?;
            db.commit().await?;
        }
        Ok(())
    }

    /// Gives the server the newest member list, or takes a newer one that this administrator signed before it came back from a copy.
    async fn agree_on_list(
        &self,
        client: &Client<'_, T>,
        group: &mut Group,
        known: Option<ListId>,
    ) -> Result<()> {
        if let Some(known) = known {
            let list = self.fetch_list(client, group, &known).await?;
            let version = group.list.as_ref().map(|list| list.version);
            if version.is_none_or(|version| version < list.version) {
                let is_member = list.member(&self.identity()).is_some();
                let mut db = self.store.write().await?;
                store::set_list(&mut db, &list, is_member).await?;
                for (invitation, _) in self.store.invitations(&mut db, &group.id).await? {
                    // Its organization answered after the copy.
                    if list.members.iter().any(|one| one.name == invitation.name()) {
                        store::remove_invitation(&mut db, &invitation.id()).await?;
                    }
                }
                db.commit().await?;
                group.list = Some(list);
                return Ok(());
            }
        }
        match &group.list {
            Some(list) => client.add_list(list.bytes()).await,
            None => Ok(()),
        }
    }

    /// Finds the studies and rosters that this administrator signed before it came back from a copy. The rule about earlier groups needs them.
    async fn find_proposals(
        &self,
        client: &Client<'_, T>,
        group: &Group,
        studies: &[StudyStatus],
    ) -> Result<()> {
        let mut db = self.store.read().await?;
        let known: BTreeMap<ProposalId, bool> = store::proposals(&mut db, group)
            .await?
            .iter()
            .map(|proposed| (proposed.document.id(), proposed.roster.is_some()))
            .collect();
        drop(db);
        for status in studies {
            let id = &status.proposal;
            let is_open = matches!(status.state, Phase::Open { .. });
            let is_known = match known.get(id) {
                Some(has_roster) => *has_roster || is_open,
                None => false,
            };
            if is_known || self.looked_at(Look::Administrator, id) {
                continue;
            }
            let proposal = self.fetch_proposal(client, group, id).await?;
            let roster = match client.roster(id).await {
                Ok(roster) => Some(Verified::<Roster>::open_from(
                    &roster,
                    &group.charter.administrator,
                )?),
                Err(Error::Server(ServerError::NotFound)) => None,
                Err(error) => return Err(error),
            };
            if roster.as_ref().is_some_and(|roster| &roster.proposal != id) {
                return Err(Error::Contradiction("the start of another study"));
            }
            let list = self.fetch_list(client, group, &proposal.members).await?;
            let size = u32::try_from(list.members.len()).unwrap_or(u32::MAX);
            let mut db = self.store.write().await?;
            store::restore_proposal(&mut db, &proposal, size, roster.as_ref()).await?;
            db.commit().await?;
            if !is_open {
                self.set_looked(Look::Administrator, id);
            }
        }
        Ok(())
    }

    fn looked_at(&self, look: Look, study: &ProposalId) -> bool {
        let looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        looked.contains(&(look, *study))
    }

    fn set_looked(&self, look: Look, study: &ProposalId) {
        let mut looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        looked.insert((look, *study));
    }

    /// Adds the organizations that answered their invitation to the member list.
    async fn admit(
        &self,
        client: &Client<'_, T>,
        group: &mut Group,
        key: &SigningKey,
        invitations: &[(Invitation, bool)],
    ) -> Result<()> {
        let old = group.list.as_ref().map(|list| (**list).clone());
        let old = old.unwrap_or(MemberList {
            group: group.id,
            version: 0,
            members: Vec::new(),
        });
        let mut list = old.clone();
        let mut done = Vec::new();
        for request in client.requests().await? {
            // The proof inside shows that the answer comes from who has the text of the invitation.
            let Ok(request) = Verified::<JoinRequest>::open(&request) else {
                continue;
            };
            done.push(request.invitation);
            let member = invitations
                .iter()
                .find_map(|(invitation, _)| invitation.admit(&request));
            if let Some(member) = member
                && list.member(&member.identity).is_none()
            {
                list = list.with(member);
            }
        }
        if list != old {
            list.version = old.version.saturating_add(1);
            let list = Verified::sign(list, key)?;
            let is_member = list.member(&self.identity()).is_some();
            let mut db = self.store.write().await?;
            store::set_list(&mut db, &list, is_member).await?;
            db.commit().await?;
            client.add_list(list.bytes()).await?;
            group.list = Some(list);
        }
        // The server forgets an answer only after the list with the organization is there.
        for invitation in done {
            client.remove_invitation(&invitation).await?;
            let mut db = self.store.write().await?;
            store::remove_invitation(&mut db, &invitation).await?;
            db.commit().await?;
        }
        Ok(())
    }

    /// Moves a study of the administrator until it starts.
    async fn lead(
        &self,
        group: &Group,
        key: &SigningKey,
        proposed: &Proposed,
        state: Option<Phase>,
    ) -> Result<()> {
        let study = &proposed.document;
        let is_late = self.now() >= study.approval_end;
        if !proposed.sent {
            if is_late {
                return self.forget_proposal(&study.id()).await;
            }
            return self.send_proposal(group, key, study).await;
        }
        let Some(Phase::Open { approvals }) = state else {
            return Ok(());
        };
        let is_ready =
            approvals >= study.study.rules.min_group && (approvals >= proposed.size || is_late);
        if !proposed.withdrawn && (proposed.roster.is_some() || is_ready) {
            return self.sign_start(group, proposed).await;
        }
        Ok(())
    }

    fn remember(&self, study: &ProposalId, phase: Option<Phase>) {
        let mut phases = self.phases.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(phase) = phase {
            let last = phases.get(study).copied();
            phases.insert(*study, Seen::new(phase, last, (self.clock)()));
        }
    }

    fn worker<'a>(&'a self, group: &'a Group, client: &'a Client<'a, T>) -> Worker<'a, T> {
        Worker {
            store: &self.store,
            client,
            group,
            key: &self.key,
            now: self.now(),
        }
    }

    /// The part of the member.
    async fn follow(&self, mut group: Group, report: &mut Report) -> Result<()> {
        if group.join_request.is_none() && !self.is_member(&group) {
            return Ok(());
        }
        let joined = if group.join_sent {
            Ok(())
        } else {
            self.send_join(&group).await
        };
        // The server forgets an invitation when this organization is in the list. So a refusal only counts when the organization is not there.
        if joined.as_ref().is_err_and(|error| !is_definite(error)) {
            return joined;
        }
        let server = group.server.clone();
        let client = Client {
            transport: &self.transport,
            tokens: &self.tokens,
            server: &server,
            group: group.id,
            key: &self.key,
        };
        let status = match client.status().await {
            // The server does not have a list with this organization yet.
            Err(Error::Server(ServerError::Forbidden))
                if group.join_request.is_some() || group.administrator.is_some() =>
            {
                return joined;
            }
            status => status?,
        };
        self.answered(&group).await?;
        if let Some(newest) = status.members
            && group.administrator.is_none()
            && group.list.as_ref().map(Verified::id) != Some(newest)
        {
            let list = self.fetch_list(&client, &group, &newest).await?;
            let version = group.list.as_ref().map_or(0, |list| list.version);
            if list.version <= version {
                return Err(Error::Contradiction("an old member list"));
            }
            let is_member = list.member(&self.identity()).is_some();
            let mut db = self.store.write().await?;
            store::set_list(&mut db, &list, is_member).await?;
            db.commit().await?;
            group.list = Some(list);
        }
        for status in &status.studies {
            self.remember(&status.proposal, Some(status.state));
            match self.work(&client, &group, status).await {
                Ok(pace) => report.pace = report.pace.max(pace),
                Err(error) => {
                    if matches!(status.state, Phase::Frozen(_)) {
                        report.pace = Pace::Active;
                    }
                    report.trouble(group.id, Some(status.proposal), error);
                }
            }
        }
        Ok(())
    }

    async fn fetch_list(
        &self,
        client: &Client<'_, T>,
        group: &Group,
        id: &ListId,
    ) -> Result<Verified<MemberList>> {
        let list = client.list(id).await?;
        let list: Verified<MemberList> = Verified::open_from(&list, &group.charter.administrator)?;
        if &list.id() != id || list.group != group.id {
            return Err(Error::Contradiction("another member list"));
        }
        Ok(list)
    }

    async fn fetch_proposal(
        &self,
        client: &Client<'_, T>,
        group: &Group,
        id: &ProposalId,
    ) -> Result<Verified<Proposal>> {
        let proposal = client.proposal(id).await?;
        let proposal: Verified<Proposal> =
            Verified::open_from(&proposal, &group.charter.administrator)?;
        if &proposal.id() != id || proposal.group != group.id {
            return Err(Error::Contradiction("another study"));
        }
        Ok(proposal)
    }

    /// Works on one study of the status.
    async fn work(
        &self,
        client: &Client<'_, T>,
        group: &Group,
        status: &StudyStatus,
    ) -> Result<Pace> {
        let id = &status.proposal;
        let mut db = self.store.read().await?;
        let known = store::study_state(&mut db, id).await?;
        drop(db);
        match known {
            None => {
                if self.looked_at(Look::Member, id) || !self.discover(client, group, status).await?
                {
                    self.set_looked(Look::Member, id);
                    return Ok(Pace::Idle);
                }
            }
            Some((_, state, finished))
                if state.is_over() && (finished || state != StudyState::Done) =>
            {
                return Ok(Pace::Idle);
            }
            Some((other, ..)) if other != group.id => {
                return Err(Error::Contradiction("a study of another group"));
            }
            _ => {}
        }
        let mut db = self.store.read().await?;
        let study = store::study(&mut db, id, &group.charter.administrator).await?;
        drop(db);
        let worker = self.worker(group, client);
        let has_moved = !matches!(status.state, Phase::Open { .. });
        if !study.approval_sent
            && !study.state.is_over()
            && (has_moved || !self.looked_at(Look::Member, id))
        {
            let own = study.approval.as_deref();
            if worker.is_approved_elsewhere(id, own).await? {
                let mut db = self.store.write().await?;
                store::change_state(&mut db, id, StudyState::Elsewhere).await?;
                db.commit().await?;
                return Ok(Pace::Idle);
            }
            self.set_looked(Look::Member, id);
        }
        match worker.step(study, status).await {
            // The study moved on after the server gave its status. The next poll sees it.
            Err(Error::Server(ServerError::NotNow)) => return Ok(Pace::Active),
            result => result?,
        }
        let mut db = self.store.read().await?;
        let state = store::study_state(&mut db, id).await?;
        let is_running = matches!(status.state, Phase::Frozen(_))
            && state.is_some_and(|(_, state, _)| state.takes_part());
        Ok(if is_running { Pace::Active } else { Pace::Idle })
    }

    /// Gets a new study. It returns false when this organization has no part in it.
    async fn discover(
        &self,
        client: &Client<'_, T>,
        group: &Group,
        status: &StudyStatus,
    ) -> Result<bool> {
        let id = &status.proposal;
        let proposal = self.fetch_proposal(client, group, id).await?;
        let list = match &group.list {
            Some(list) if list.id() == proposal.members => list.clone(),
            _ => self.fetch_list(client, group, &proposal.members).await?,
        };
        if list.member(&self.identity()).is_none() {
            return Ok(false);
        }
        let worker = self.worker(group, client);
        let is_elsewhere = worker.is_approved_elsewhere(id, None).await?;
        let is_past = matches!(status.state, Phase::Done | Phase::Failed { .. });
        if is_past && !is_elsewhere {
            return Ok(false);
        }
        let mut db = self.store.write().await?;
        store::add_study(&mut db, &proposal, &list).await?;
        if is_elsewhere {
            store::change_state(&mut db, id, StudyState::Elsewhere).await?;
        }
        db.commit().await?;
        Ok(true)
    }
}

impl Report {
    fn trouble(&mut self, group: GroupId, study: Option<ProposalId>, error: Error) {
        self.troubles.push(Trouble {
            group,
            study,
            error,
        });
    }
}

/// Checks the group of a study against every group that this administrator signed before. The server says who approved, so it must not get a set of groups that isolates a few members.
fn check_group(
    group: &Group,
    earlier: &[Proposed],
    study: &Study,
    members: BTreeSet<Identity>,
) -> Result<()> {
    let mut frozen = Vec::new();
    for proposed in earlier {
        let Some(signed) = &proposed.roster else {
            continue;
        };
        let signed: Verified<Roster> = Verified::open_from(signed, &group.charter.administrator)
            .map_err(|_| Error::Broken("a roster"))?;
        frozen.push(FrozenStudy {
            study: &proposed.document.study,
            members: signed.identities(),
        });
    }
    let new = FrozenStudy { study, members };
    group_refusal(&frozen, &new).map_err(Error::UnsafeGroup)
}

fn names(list: &MemberList) -> Vec<String> {
    let members = list.members.iter();
    members.map(|member| member.name.clone()).collect()
}

const MINUTE: i64 = 60;
const DAY: i64 = 24 * 60 * 60;
/// How long a member waits for a result after the end of the approval, without the time of the exchanges. A server with the usual settings deletes its part earlier.
const WAIT_DAYS: i64 = 60;

/// The moment when a member gives up a study.
fn last_moment(proposal: &Proposal) -> i64 {
    let exchanges = SumId::ALL.len() * Message::ALL.len();
    let exchanges = i64::try_from(exchanges).unwrap_or(i64::MAX);
    proposal
        .approval_end
        .saturating_add(WAIT_DAYS * DAY)
        .saturating_add(exchanges.saturating_mul(i64::from(proposal.exchange_seconds)))
}

/// Runs some work at the same time, in one task.
async fn together<F: Future>(work: impl IntoIterator<Item = F>) -> Vec<F::Output> {
    let mut work: Vec<_> = work.into_iter().map(Box::pin).collect();
    let mut results: Vec<Option<F::Output>> = work.iter().map(|_| None).collect();
    poll_fn(|context| {
        let mut is_ready = true;
        for (work, result) in work.iter_mut().zip(&mut results) {
            if result.is_none() {
                match work.as_mut().poll(context) {
                    Poll::Ready(value) => *result = Some(value),
                    Poll::Pending => is_ready = false,
                }
            }
        }
        if is_ready {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    results.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use guild_protocol::{Attempt, Exchange, Progress, Sum};

    use super::*;

    fn step(exchange: Exchange, seconds_left: u32) -> Phase {
        Phase::Frozen(Progress {
            sum: SumId::new(Sum::Counts, Attempt::First),
            assumed_lost: 0,
            exchange,
            seconds_left,
        })
    }

    #[test]
    fn the_end_of_a_step_moves_only_with_a_new_step() {
        let first = Seen::new(step(Exchange::Share, 100), None, 1000);
        assert_eq!(first.step_end, Some(1100));
        // A slow answer says more time than there is.
        let same = Seen::new(step(Exchange::Share, 95), Some(first), 1010);
        assert_eq!(same.step_end, Some(1100));
        let next = Seen::new(step(Exchange::Contribute, 100), Some(same), 1020);
        assert_eq!(next.step_end, Some(1120));
        assert_eq!(Seen::new(Phase::Done, Some(next), 1030).step_end, None);
    }
}
