//! A core with invented answers. It keeps nothing and speaks with nobody.

mod groups;

use std::future::pending;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use guild_app::{Fault, GroupId, NewGroup, Overview, Preferences, Setting};
use tokio::sync::watch;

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
    overview: watch::Sender<Overview>,
    preferences: Mutex<Preferences>,
}

impl Example {
    /// Groups without a problem.
    #[cfg(test)]
    pub fn groups() -> Vec<guild_app::GroupView> {
        groups::usual().groups
    }

    /// Studies in many situations. The first one waits for a decision.
    #[cfg(test)]
    pub fn studies() -> Vec<guild_app::StudyLine> {
        groups::usual().studies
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
            overview: watch::Sender::new(overview),
            preferences: Mutex::new(preferences),
        }
    }

    fn locked(&self) -> MutexGuard<'_, Preferences> {
        self.preferences
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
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
    pub async fn create_group(&self, _: NewGroup) -> Result<GroupId, Fault> {
        Ok(groups::new())
    }

    #[expect(clippy::unused_async, reason = "the real core waits for its database")]
    pub async fn close(&self) {}
}
