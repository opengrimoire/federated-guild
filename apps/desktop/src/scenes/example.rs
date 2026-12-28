//! A core with invented answers. It keeps nothing and speaks with nobody.

mod groups;

use std::future::pending;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use guild_app::{
    About, Fault, GroupId, GroupView, Invited, KeyPlace, NewGroup, Overview, Preferences, Setting,
};
use tokio::sync::watch;

/// Where the data of the example would be.
const FOLDER: &str = "/home/ana/.local/share/org.opengrimoire.guild";
/// The only invitation that the example accepts.
pub const INVITATION: &str = "guild1-6f0a";
/// The only key that opens a copy in the example.
pub const COPY_KEY: &str = "4f1c2a9be07d35886a1f0c3d7e92b45514c08fd6a37be2901c5d6f7a8b9c0d1e";

/// How an example starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Start {
    /// Two groups with studies in many situations.
    #[default]
    Usual,
    /// An installation without groups.
    Empty,
    /// One of the servers does not answer.
    Offline,
    /// The data never opens.
    Loading,
    /// The data cannot be used.
    Fault(Fault),
    /// The first try fails, and the next one opens the data.
    FaultOnce(Fault),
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

    pub fn new(start: Start, preferences: Preferences) -> Self {
        let overview = match &start {
            Start::Usual | Start::FaultOnce(_) => groups::usual(),
            Start::Offline => groups::offline(),
            Start::Empty | Start::Loading | Start::Fault(_) => Overview::default(),
        };
        Self {
            start,
            is_tried: AtomicBool::new(false),
            is_restored: AtomicBool::new(false),
            overview: watch::Sender::new(overview),
            preferences: Mutex::new(preferences),
        }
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
            Start::Usual | Start::Empty | Start::Offline | Start::FaultOnce(_) => {
                Ok(self.overview.subscribe())
            }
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
