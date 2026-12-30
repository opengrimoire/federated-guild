//! A core with invented answers. It keeps nothing and speaks with nobody.

mod draft;
mod file;
mod groups;
mod result;
mod sent;

use std::future::pending;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use guild_app::examples::OpenFile;
use guild_app::{
    About, Answer, Fault, FileView, GroupId, GroupView, Invited, KeyPlace, NewGroup, NumbersPage,
    NumbersWords, Overview, Preferences, ProposalId, ResultPage, ResultWords, Setting, Situation,
    StudyLine, StudyPage,
};
use guild_member::{SentSum, Stop};
use guild_protocol::Failure;
use guild_study::Study;
use tokio::sync::watch;

/// Where the data of the example would be.
const FOLDER: &str = "/home/ana/.local/share/org.opengrimoire.guild";
/// The only invitation that the example accepts.
pub const INVITATION: &str = "guild1-6f0a";
/// The only key that opens a copy in the example.
pub const COPY_KEY: &str = "4f1c2a9be07d35886a1f0c3d7e92b45514c08fd6a37be2901c5d6f7a8b9c0d1e";

#[cfg(test)]
pub use file::sales;
pub use file::{MARKET, ORDERS, PICTURE, SALES, SHOP};
pub use groups::{APPROVED, DONE, FAILED, RUNNING, STOPPED, WAITING};

/// How an example starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Start {
    /// Two groups with studies in many situations.
    #[default]
    Usual,
    /// An installation without groups.
    Empty,
    /// Groups that have no study yet.
    Quiet(Quiet),
    /// One of the servers does not answer.
    Offline,
    /// The data never opens.
    Loading,
    /// The data cannot be used.
    Fault(Fault),
    /// The first try fails, and the next one opens the data.
    FaultOnce(Fault),
}

/// Who has no study yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    /// The administrator of a group with enough organizations.
    Ready,
    /// The administrator of a new group, where only their own organization is.
    Few,
    /// A member of a group that another person administers.
    Member,
    /// An organization that no group let in yet.
    Waiting,
}

/// The example core.
pub struct Example {
    start: Start,
    /// Somebody tried to open the data already.
    is_tried: AtomicBool,
    /// A copy took the place of the data.
    is_restored: AtomicBool,
    overview: watch::Sender<Overview>,
    preferences: Mutex<Preferences>,
    /// The file that the person connects now.
    file: Mutex<Option<OpenFile>>,
    /// The last revision of a file.
    revision: AtomicU32,
    /// What every study asks for, when it is not the invented content.
    asked: Option<Study>,
    /// The pages of a result, when it is not the invented one.
    #[cfg(test)]
    results: Option<Vec<ResultPage>>,
    /// What left for a study that got numbers, when it is not the invented list.
    #[cfg(test)]
    sums: Option<Vec<SentSum>>,
    /// Why the next decision about a study does not work.
    #[cfg(test)]
    refusal: Mutex<Option<Fault>>,
}

impl Example {
    /// Groups without a problem.
    pub fn groups() -> Vec<guild_app::GroupView> {
        groups::usual().groups
    }

    /// Studies in many situations. The first one waits for a decision.
    #[cfg(test)]
    pub fn studies() -> Vec<guild_app::StudyLine> {
        groups::usual().studies
    }

    /// Changes what the core knows, as news from a server do.
    #[cfg(test)]
    pub fn change(&self, change: impl FnOnce(&mut Overview)) {
        self.overview.send_modify(change);
    }

    /// The next decision about a study fails.
    #[cfg(test)]
    pub fn refuse(&self, fault: Fault) {
        *self.refusal.lock().unwrap() = Some(fault);
    }

    /// The invented study with this number.
    pub fn numbered(number: u8) -> ProposalId {
        groups::study_id(number)
    }

    pub fn new(start: Start, preferences: Preferences) -> Self {
        let overview = match &start {
            Start::Usual | Start::FaultOnce(_) => groups::usual(),
            Start::Quiet(who) => groups::quiet(*who),
            Start::Offline => groups::offline(),
            Start::Empty | Start::Loading | Start::Fault(_) => Overview::default(),
        };
        Self {
            start,
            is_tried: AtomicBool::new(false),
            is_restored: AtomicBool::new(false),
            overview: watch::Sender::new(overview),
            preferences: Mutex::new(preferences),
            file: Mutex::new(None),
            revision: AtomicU32::new(0),
            asked: None,
            #[cfg(test)]
            results: None,
            #[cfg(test)]
            sums: None,
            #[cfg(test)]
            refusal: Mutex::new(None),
        }
    }

    /// The invented result, so that a test can change it.
    #[cfg(test)]
    pub fn whole_result(&self) -> ResultPage {
        result::result(&self.content(""))
    }

    /// The same core, where these sums left for each study that got numbers.
    #[cfg(test)]
    pub fn having_sent(mut self, sums: Vec<SentSum>) -> Self {
        self.sums = Some(sums);
        self
    }

    /// The same core, with these pages of a result.
    #[cfg(test)]
    pub fn answering(mut self, pages: Vec<ResultPage>) -> Self {
        self.results = Some(pages);
        self
    }

    /// The same core, with studies that ask for this content.
    #[cfg(test)]
    pub fn asking(mut self, study: Study) -> Self {
        self.asked = Some(study);
        self
    }

    /// What a study with this title asks for.
    fn content(&self, title: &str) -> Study {
        let asked = self.asked.clone();
        asked.unwrap_or_else(|| file::content(title))
    }

    fn locked(&self) -> MutexGuard<'_, Preferences> {
        self.preferences
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// What this installation is.
    #[expect(clippy::unused_self, reason = "the real core knows its folder")]
    pub fn about(&self) -> About {
        About {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            folder: FOLDER.to_owned(),
            key: KeyPlace::Keyring,
        }
    }

    pub fn preferences(&self) -> Preferences {
        self.locked().clone()
    }

    #[expect(clippy::unnecessary_wraps, reason = "the real core can fail")]
    pub fn save_setting(&self, setting: Setting) -> Result<(), Fault> {
        self.locked().choose(setting);
        Ok(())
    }

    pub async fn follow(&self) -> Result<watch::Receiver<Overview>, Fault> {
        let is_tried = self.is_tried.swap(true, Ordering::Relaxed);
        if self.is_restored.load(Ordering::Relaxed) {
            return Ok(self.overview.subscribe());
        }
        match &self.start {
            Start::FaultOnce(fault) if !is_tried => Err(fault.clone()),
            Start::Usual
            | Start::Empty
            | Start::Quiet(_)
            | Start::Offline
            | Start::FaultOnce(_) => Ok(self.overview.subscribe()),
            Start::Loading => pending().await,
            Start::Fault(fault) => Err(fault.clone()),
        }
    }

    #[expect(clippy::unused_async, reason = "the real core wakes its loop")]
    pub async fn look(&self) {}

    #[expect(clippy::unused_async, reason = "the real core asks the server")]
    pub async fn read_invitation(&self, text: &str) -> Result<Invited, Fault> {
        if text == INVITATION {
            Ok(groups::invited())
        } else {
            Err(Fault::DamagedInvitation)
        }
    }

    pub async fn join(&self, text: &str) -> Result<GroupId, Fault> {
        self.read_invitation(text).await?;
        Ok(self.enter(groups::joined()))
    }

    #[expect(clippy::unused_async, reason = "the real core asks the server")]
    pub async fn create_group(&self, group: NewGroup) -> Result<GroupId, Fault> {
        if !group.server.starts_with("https://") {
            return Err(Fault::BadAddress);
        }
        Ok(self.enter(groups::created(group)))
    }

    /// Adds a group.
    fn enter(&self, group: GroupView) -> GroupId {
        let id = group.id;
        self.overview
            .send_modify(|overview| overview.groups.push(group));
        id
    }

    #[expect(clippy::unused_async, reason = "the real core asks the server")]
    pub async fn invite(&self, group: &GroupId, organization: &str) -> Result<String, Fault> {
        let mut answer = Err(Fault::Unknown);
        self.overview.send_modify(|overview| {
            let group = overview.groups.iter_mut().find(|known| known.id == *group);
            let Some(group) = group else {
                return;
            };
            let mut names = group.members.iter().chain(&group.invited);
            answer = if names.any(|name| name == organization) {
                Err(Fault::BadName)
            } else {
                group.invited.push(organization.to_owned());
                Ok(INVITATION.to_owned())
            };
        });
        answer
    }

    #[expect(clippy::unused_async, reason = "the real core reads its database")]
    pub async fn invitation(&self, group: &GroupId, organization: &str) -> Result<String, Fault> {
        let overview = self.overview.borrow();
        let group = overview.groups.iter().find(|known| known.id == *group);
        group
            .filter(|group| group.invited.iter().any(|name| name == organization))
            .map(|_| INVITATION.to_owned())
            .ok_or(Fault::Unknown)
    }

    #[expect(clippy::unused_async, reason = "the real core writes the copy")]
    pub async fn make_copy(&self, _: &Path) -> Result<String, Fault> {
        self.overview
            .send_modify(|overview| overview.copy = groups::copied());
        Ok(COPY_KEY.to_owned())
    }

    #[expect(clippy::unused_async, reason = "the real core reads the copy")]
    pub async fn restore(&self, _: &Path, key: &str) -> Result<(), Fault> {
        if key != COPY_KEY {
            return Err(Fault::WrongCopyKey);
        }
        self.overview.send_replace(groups::usual());
        self.is_restored.store(true, Ordering::Relaxed);
        Ok(())
    }

    #[expect(clippy::unused_async, reason = "the real core waits for its database")]
    pub async fn close(&self) {}
}

/// The connection of a file.
impl Example {
    fn open(&self) -> MutexGuard<'_, Option<OpenFile>> {
        self.file.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next_revision(&self) -> u32 {
        self.revision.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn line(&self, id: &ProposalId) -> Result<StudyLine, Fault> {
        let overview = self.overview.borrow();
        let study = overview.studies.iter().find(|study| study.id == *id);
        study.cloned().ok_or(Fault::Unknown)
    }

    #[expect(clippy::unused_async, reason = "the real core reads its database")]
    pub async fn study(&self, id: &ProposalId) -> Result<StudyPage, Fault> {
        let line = self.line(id)?;
        let overview = self.overview.borrow();
        let group = overview.groups.iter().find(|group| group.id == line.group);
        let content = self.content(&line.title);
        let sent = self.sums(&line);
        Ok(file::page(
            line,
            group.ok_or(Fault::Unknown)?,
            content,
            sent,
        ))
    }

    /// What left this computer for a study.
    fn sums(&self, line: &StudyLine) -> Vec<SentSum> {
        #[cfg(test)]
        if let Some(sums) = self.sums.as_ref().filter(|_| line.sent.is_some()) {
            return sums.clone();
        }
        sent::sums(line)
    }

    #[expect(clippy::unused_async, reason = "the real core reads its database")]
    pub async fn sent_numbers(
        &self,
        study: &ProposalId,
        page: usize,
    ) -> Result<NumbersPage, Fault> {
        let line = self.line(study)?;
        sent::numbers(study, self.content(&line.title), &self.sums(&line), page)
    }

    #[expect(clippy::unused_async, reason = "the real core writes the file")]
    pub async fn export_numbers(
        &self,
        study: &ProposalId,
        _: &Path,
        _: NumbersWords,
    ) -> Result<(), Fault> {
        self.refused()?;
        self.line(study).map(|_| ())
    }

    /// Reads an invented file by its name, and every other file from the disk.
    #[expect(clippy::unused_async, reason = "the real core reads on another thread")]
    pub async fn open_file(&self, study: &ProposalId, path: &Path) -> Result<FileView, Fault> {
        let line = self.line(study)?;
        if !matches!(line.situation, Situation::Proposed | Situation::Declined) {
            return Err(Fault::Changed);
        }
        let content = self.content(&line.title);
        let revision = self.next_revision();
        let file = match file::invented(path) {
            Some((name, bytes)) => OpenFile::open(*study, content, name, bytes, revision),
            None => OpenFile::read(*study, content, path, revision),
        }?;
        let view = file.view();
        *self.open() = Some(file);
        Ok(view)
    }

    /// The result of the study that ended.
    #[expect(clippy::unused_async, reason = "the real core reads its database")]
    pub async fn result(&self, study: &ProposalId, page: usize) -> Result<ResultPage, Fault> {
        self.refused()?;
        let line = self.line(study)?;
        if line.situation != Situation::Done {
            return Err(Fault::Unknown);
        }
        #[cfg(test)]
        if let Some(pages) = &self.results {
            return pages.get(page).cloned().ok_or(Fault::Unknown);
        }
        let whole = result::result(&self.content(&line.title));
        (page == 0).then_some(whole).ok_or(Fault::Unknown)
    }

    #[expect(clippy::unused_async, reason = "the real core writes the table")]
    pub async fn export_result(
        &self,
        study: &ProposalId,
        _: &Path,
        _: ResultWords,
    ) -> Result<(), Fault> {
        self.refused()?;
        self.line(study).map(|_| ())
    }

    #[expect(clippy::unused_async, reason = "the real core waits for its file")]
    pub async fn file(&self, study: &ProposalId) -> Option<FileView> {
        let file = self.open();
        let file = file.as_ref().filter(|file| file.is_for(study));
        file.map(OpenFile::view)
    }

    #[expect(clippy::unused_async, reason = "the real core reads on another thread")]
    pub async fn answer(
        &self,
        study: &ProposalId,
        revision: u32,
        answer: Answer,
    ) -> Result<FileView, Fault> {
        let mut file = self.open();
        let file = file.as_mut().filter(|file| file.is_for(study));
        let file = file.ok_or(Fault::Changed)?;
        file.answer(revision, answer, self.next_revision())
    }
}

/// The decisions about a study.
impl Example {
    #[expect(clippy::unused_async, reason = "the real core waits for its file")]
    pub async fn planned_numbers(
        &self,
        study: &ProposalId,
        revision: u32,
        page: usize,
    ) -> Result<NumbersPage, Fault> {
        self.refused()?;
        let file = self.open();
        let file = file.as_ref().ok_or(Fault::Changed)?;
        file.planned_numbers(study, revision, page)
    }

    /// Changes the line of a study, when its state permits it.
    /// The fault that a test planted for the next action.
    #[cfg_attr(
        not(test),
        expect(
            clippy::unused_self,
            clippy::unnecessary_wraps,
            reason = "only a test plants one"
        )
    )]
    fn refused(&self) -> Result<(), Fault> {
        #[cfg(test)]
        if let Some(fault) = self.refusal.lock().unwrap().take() {
            return Err(fault);
        }
        Ok(())
    }

    fn decide(
        &self,
        id: &ProposalId,
        can: fn(&StudyLine) -> bool,
        change: fn(&mut StudyLine),
    ) -> Result<(), Fault> {
        self.refused()?;
        let mut answer = Err(Fault::Changed);
        self.overview.send_if_modified(|overview| {
            let line = overview.studies.iter_mut().find(|study| study.id == *id);
            let Some(line) = line.filter(|line| can(line)) else {
                return false;
            };
            change(line);
            answer = Ok(());
            true
        });
        answer
    }

    /// Forgets the open file, when it is for this study.
    fn forget_file(&self, study: &ProposalId) {
        self.open().take_if(|file| file.is_for(study));
    }

    pub async fn approve(&self, study: &ProposalId, revision: u32) -> Result<(), Fault> {
        self.planned_numbers(study, revision, 0).await?;
        self.decide(
            study,
            |line| line.can_decide,
            |line| {
                line.situation = Situation::Approved;
                line.approvals = line.approvals.map(|approvals| approvals + 1);
                (line.can_decide, line.can_stop) = (false, true);
            },
        )?;
        self.forget_file(study);
        Ok(())
    }

    #[expect(clippy::unused_async, reason = "the real core writes its database")]
    pub async fn decline(&self, study: &ProposalId) -> Result<(), Fault> {
        self.decide(
            study,
            |line| line.can_decide,
            |line| line.situation = Situation::Declined,
        )?;
        self.forget_file(study);
        Ok(())
    }

    #[expect(clippy::unused_async, reason = "the real core tells the server")]
    pub async fn stop(&self, study: &ProposalId) -> Result<(), Fault> {
        self.decide(
            study,
            |line| line.can_stop,
            |line| {
                line.situation = Situation::Stopped {
                    reason: Stop::Person,
                };
                (line.can_stop, line.work) = (false, None);
            },
        )
    }

    #[expect(clippy::unused_async, reason = "the real core tells the server")]
    pub async fn start(&self, study: &ProposalId) -> Result<(), Fault> {
        self.decide(
            study,
            |line| line.can_start,
            |line| {
                line.situation = Situation::Running;
                line.participants = line.approvals;
                (line.can_start, line.can_withdraw, line.can_decide) = (false, false, false);
            },
        )
    }

    #[expect(clippy::unused_async, reason = "the real core tells the server")]
    pub async fn withdraw(&self, study: &ProposalId) -> Result<(), Fault> {
        self.decide(
            study,
            |line| line.can_withdraw,
            |line| {
                line.situation = Situation::Failed {
                    reason: Failure::Withdrawn,
                };
                (line.can_start, line.can_withdraw, line.can_decide) = (false, false, false);
            },
        )
    }
}
