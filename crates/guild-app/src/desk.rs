use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use guild_member::{Folder, Lock, Network, Pace, Report, Runtime, Trouble, system_clock};
use tokio::sync::{Mutex as AsyncMutex, Notify, watch};
use tokio::task::JoinHandle;

use crate::connection::FileDraft;
use crate::preferences::PreferenceFile;
use crate::view::StudyLine;
use crate::{About, Fault, GroupView, Options, Overview, Preferences, Result, Setting, key};

/// Time between two looks at the servers when nothing runs.
const IDLE: Duration = Duration::from_secs(30);
/// Time between two looks when a study runs.
const ACTIVE: Duration = Duration::from_secs(3);

/// The app without a window.
pub struct App {
    pub(crate) options: Options,
    preferences: PreferenceFile,
    /// The program ends. An action that is late does not open the data again.
    is_closed: AtomicBool,
    pub(crate) desk: AsyncMutex<Option<Open>>,
    /// What the interface shows. The window can read it while another task holds the desk.
    shown: Mutex<Option<watch::Receiver<Overview>>>,
    /// The file that a person connects now.
    pub(crate) file: AsyncMutex<Option<FileDraft>>,
    /// The last revision of any file. A number never comes back for another file.
    pub(crate) revision: AtomicU32,
}

/// The open data and the task that works with the servers.
pub(crate) struct Open {
    pub(crate) desk: Arc<Desk>,
    task: JoinHandle<()>,
}

impl Open {
    /// Stops the work and closes the database.
    pub(crate) async fn close(self) {
        self.task.abort();
        // The only error is the one of the line above.
        let _ = self.task.await;
        self.desk.runtime.close().await;
    }
}

/// The open data, and the work with the servers.
pub(crate) struct Desk {
    pub(crate) runtime: Runtime<Network>,
    overview: watch::Sender<Overview>,
    /// What did not work in the last look at the servers.
    looked: Mutex<Result<Vec<Trouble>>>,
    /// One reading at a time, so an older one never replaces a newer one.
    publishing: AsyncMutex<()>,
    wake: Notify,
    _lock: Lock,
}

impl App {
    /// Prepares the app. Only the choices of the person are read now.
    pub fn new(options: Options) -> Self {
        let preferences = PreferenceFile::open(&options.folder);
        Self {
            options,
            preferences,
            is_closed: AtomicBool::default(),
            desk: AsyncMutex::default(),
            shown: Mutex::default(),
            file: AsyncMutex::default(),
            revision: AtomicU32::default(),
        }
    }

    /// The choices of the person.
    pub fn preferences(&self) -> Preferences {
        self.preferences.current()
    }

    /// What this installation is.
    pub fn about(&self) -> About {
        About {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            folder: self.options.folder.display().to_string(),
            key: self.options.key,
        }
    }

    /// Keeps one choice.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be written.
    pub fn save_setting(&self, setting: Setting) -> Result<()> {
        std::fs::create_dir_all(&self.options.folder)
            .and_then(|()| self.preferences.save(setting))
            .map_err(|_| Fault::Folder)
    }

    /// Opens the data when it is not open, and gives every change of the overview from now on. The work with the servers starts with the first call.
    ///
    /// # Errors
    ///
    /// Fails when the data cannot be opened or read. A person can try it again.
    pub async fn follow(&self) -> Result<watch::Receiver<Overview>> {
        Ok(self.desk().await?.overview.subscribe())
    }

    /// The open data. The first call opens it.
    pub(crate) async fn desk(&self) -> Result<Arc<Desk>> {
        self.opened(&mut *self.desk.lock().await).await
    }

    pub(crate) async fn opened(&self, place: &mut Option<Open>) -> Result<Arc<Desk>> {
        if let Some(open) = &*place {
            return Ok(Arc::clone(&open.desk));
        }
        if self.is_closed.load(Ordering::Relaxed) {
            return Err(Fault::Storage);
        }
        let desk = Arc::new(Desk::open(&self.options).await?);
        desk.overview.send_replace(desk.read().await?);
        self.show(Some(desk.overview.subscribe()));
        let task = tokio::spawn(work(Arc::clone(&desk)));
        *place = Some(Open {
            desk: Arc::clone(&desk),
            task,
        });
        Ok(desk)
    }

    fn show(&self, overview: Option<watch::Receiver<Overview>>) {
        *self.shown.lock().unwrap_or_else(PoisonError::into_inner) = overview;
    }

    /// Whether a study needs that the app stays open. It never waits. Before the data is open for the first time, the answer is no.
    pub fn needs_computer(&self) -> bool {
        let shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown
            .as_ref()
            .is_some_and(|overview| overview.borrow().needs_computer())
    }

    /// Closes the open data, when there is any.
    pub(crate) async fn shut(&self, place: &mut Option<Open>) {
        if let Some(open) = place.take() {
            self.show(None);
            open.close().await;
        }
    }

    /// Stops the work and closes the data for good, so that another program can open it.
    pub async fn close(&self) {
        let mut place = self.desk.lock().await;
        self.is_closed.store(true, Ordering::Relaxed);
        self.shut(&mut place).await;
    }

    /// Looks at the servers now.
    pub async fn look(&self) {
        if let Some(open) = &*self.desk.lock().await {
            open.desk.wake.notify_one();
        }
    }
}

/// Looks at the servers again and again, until the program ends.
async fn work(desk: Arc<Desk>) {
    loop {
        let pause = desk.poll().await;
        tokio::select! {
            () = tokio::time::sleep(pause) => {}
            () = desk.wake.notified() => {}
        }
    }
}

impl Desk {
    async fn open(options: &Options) -> Result<Self> {
        let folder = Folder::open(&options.folder).map_err(|_| Fault::Folder)?;
        let lock = folder.lock().map_err(|_| Fault::Folder)?;
        let lock = lock.ok_or(Fault::AlreadyOpen)?;
        let place = options.key;
        // A keyring can ask the person for a password, so it can take long.
        let (folder, key) = tokio::task::spawn_blocking(move || {
            let key = key::read(&folder, place);
            (folder, key)
        })
        .await
        .map_err(|_| Fault::Keyring)?;
        let network = Network::new(options.certificate.as_deref())?;
        let runtime = Runtime::open(&folder.database(), &key?, network, system_clock()).await?;
        Ok(Self {
            runtime,
            overview: watch::Sender::default(),
            looked: Mutex::new(Ok(Vec::new())),
            publishing: AsyncMutex::default(),
            wake: Notify::new(),
            _lock: lock,
        })
    }

    /// Does everything that is possible now, and returns the time until the next look.
    async fn poll(&self) -> Duration {
        let (pace, looked) = match self.runtime.poll().await {
            Ok(Report { pace, troubles }) => (pace, Ok(troubles)),
            Err(error) => (Pace::Idle, Err(error.into())),
        };
        *self.looked.lock().unwrap_or_else(PoisonError::into_inner) = looked;
        self.publish().await;
        match pace {
            Pace::Active => ACTIVE,
            Pace::Idle => IDLE,
        }
    }

    /// Shows what a person did now, and tells it to the servers without a pause.
    pub(crate) async fn changed(&self) {
        self.publish().await;
        self.wake.notify_one();
    }

    /// Tells the interface what is new.
    pub(crate) async fn publish(&self) {
        let _turn = self.publishing.lock().await;
        let overview = self.read().await.unwrap_or_else(|fault| Overview {
            fault: Some(fault),
            ..self.overview.borrow().clone()
        });
        self.overview.send_if_modified(|current| {
            let is_new = *current != overview;
            *current = overview;
            is_new
        });
    }

    async fn read(&self) -> Result<Overview> {
        let groups = self.runtime.groups().await?;
        let studies = self.runtime.studies().await?;
        let copy = self.runtime.last_copy().await?;
        let now = system_clock()();
        let looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        let (troubles, broken) = match &*looked {
            Ok(troubles) => (troubles.as_slice(), None),
            Err(fault) => (&[][..], Some(fault.clone())),
        };
        let fault = |group, study| {
            troubles
                .iter()
                .find(|trouble| trouble.group == group && trouble.study == study)
                .map(|trouble| Fault::from(&trouble.error))
        };
        Ok(Overview {
            groups: groups
                .into_iter()
                .map(|group| {
                    let fault = fault(group.id, None);
                    GroupView::new(group, fault)
                })
                .collect(),
            studies: studies
                .iter()
                .map(|study| StudyLine::new(study, now, fault(study.group, Some(study.id))))
                .collect(),
            copy: copy.into(),
            fault: broken,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KeyPlace, contract};

    #[tokio::test]
    async fn the_app_opens_its_data_once_and_a_second_app_waits_outside() {
        let place = contract::Folder::new();
        let app = || App::new(options(&place));
        let first = app();
        let overview = first.follow().await.unwrap();
        assert!(first.follow().await.is_ok());
        assert_eq!(app().follow().await.err(), Some(Fault::AlreadyOpen));
        assert_eq!(*overview.borrow(), Overview::default());
        first.close().await;
        assert_eq!(first.follow().await.err(), Some(Fault::Storage));
        assert!(app().follow().await.is_ok());
    }

    #[tokio::test]
    async fn the_window_never_waits_for_the_data() {
        let place = contract::Folder::new();
        let app = App::new(options(&place));
        assert!(!app.needs_computer());
        let desk = app.desk().await.unwrap();
        let mut running = Overview::default();
        running.studies.push(contract::running_line());
        desk.overview.send_replace(running);
        let _held = app.desk.lock().await;
        assert!(app.needs_computer());
    }

    #[tokio::test]
    async fn a_look_that_fails_on_this_computer_is_not_silent() {
        let place = contract::Folder::new();
        let desk = Desk::open(&options(&place)).await.unwrap();
        *desk.looked.lock().unwrap() = Err(Fault::Storage);
        desk.publish().await;
        assert_eq!(desk.overview.borrow().fault, Some(Fault::Storage));
        desk.poll().await;
        assert_eq!(desk.overview.borrow().fault, None);
    }

    fn options(place: &contract::Folder) -> Options {
        Options {
            folder: place.0.join("data"),
            key: KeyPlace::File,
            certificate: None,
        }
    }
}
