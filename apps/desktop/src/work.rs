//! The bridge to the core. It owns the only `tokio` runtime, so no other module uses `tokio`.

mod core;
mod desk;
#[cfg(any(test, feature = "scenes"))]
mod example;
mod files;
mod loaded;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::future::{Future, pending};
use std::io;
use std::mem;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gpui::Global;
use guild_app::{About, App, Fault, Options, Preferences, Setting};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::RwLock;
use tokio::task::JoinHandle;

pub use core::Core;
pub use desk::Desk;
pub use files::{Chosen, NoDialog, choose_file, choose_place};
pub use loaded::Loaded;

/// Threads for the network, the database and the timers. The interface has its own.
const THREADS: usize = 2;
/// How long the end of the program waits for an action that did not finish, and then for the database.
const LONGEST_END: Duration = Duration::from_secs(5);

/// The runtime. It lives as long as the program.
pub struct Engine {
    runtime: Runtime,
    work: Work,
}

/// Starts the actions of the core.
#[derive(Clone)]
pub struct Work {
    handle: Handle,
    core: Arc<Core>,
    /// Each action holds it for reading, so the end of the program can wait for all of them.
    busy: Arc<RwLock<()>>,
    unsaved: Arc<Unsaved>,
}

/// Settings that are not in the file yet.
#[derive(Default)]
struct Unsaved {
    settings: Mutex<VecDeque<Setting>>,
    /// Who holds it writes the file.
    turn: Mutex<()>,
}

impl Global for Work {}

impl Engine {
    /// Starts the runtime. The data opens later, with the first action that needs it.
    ///
    /// # Errors
    ///
    /// Fails when the system does not give the threads.
    pub fn new(options: Options) -> io::Result<Self> {
        Self::with(Core::App(Box::new(App::new(options))))
    }

    /// Starts the runtime with a core.
    ///
    /// # Errors
    ///
    /// Fails when the system does not give the threads.
    pub fn with(core: Core) -> io::Result<Self> {
        let mut threads = Builder::new_multi_thread();
        threads.worker_threads(THREADS).enable_all();
        Self::on(&mut threads, core)
    }

    /// Starts a core on the runtime that this makes.
    fn on(runtime: &mut Builder, core: Core) -> io::Result<Self> {
        let runtime = runtime.build()?;
        let work = Work {
            handle: runtime.handle().clone(),
            core: Arc::new(core),
            busy: Arc::default(),
            unsaved: Arc::default(),
        };
        Ok(Self { runtime, work })
    }

    /// What the screens use.
    pub fn work(&self) -> Work {
        self.work.clone()
    }

    /// Lets the running actions finish and closes the database. An action that takes too long ends without its result, as in a computer that loses its power.
    pub fn close(self) {
        let Self { runtime, work } = self;
        runtime.block_on(async {
            let finished = tokio::time::timeout(LONGEST_END, work.busy.write()).await;
            // No action starts while this is held. After the limit nothing holds it, and the core itself refuses what comes after its end.
            let _end = finished.ok();
            let _ = tokio::time::timeout(LONGEST_END, work.core.close()).await;
        });
        runtime.shutdown_background();
    }
}

impl Work {
    /// The choices of the person, as the file has them.
    pub fn preferences(&self) -> Preferences {
        self.core.preferences()
    }

    /// What this installation is.
    pub fn about(&self) -> About {
        self.core.about()
    }

    /// Saves one choice. An older choice never replaces a newer one, and the end of the program waits for all of them.
    pub fn save(&self, setting: Setting) -> impl Future<Output = Result<(), Fault>> + 'static {
        let first = |settings: &Mutex<VecDeque<Setting>>| {
            let mut settings = settings.lock().unwrap_or_else(PoisonError::into_inner);
            settings.pop_front()
        };
        let unsaved = Arc::clone(&self.unsaved);
        let mut settings = unsaved
            .settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // Quick changes, as with a zoom key that stays down, need only the last one. A slow disk would not finish all of them before the end.
        settings.retain(|older| mem::discriminant(older) != mem::discriminant(&setting));
        settings.push_back(setting);
        drop(settings);
        self.run(move |core| async move {
            // A slow disk must not hold up the other actions of this thread.
            tokio::task::block_in_place(|| {
                // Each action saves the oldest one, whatever action the system starts first. Nothing is left for an action when a newer choice took its place.
                let _turn = unsaved.turn.lock().unwrap_or_else(PoisonError::into_inner);
                first(&unsaved.settings).map_or(Ok(()), |setting| core.save_setting(setting))
            })
        })
    }

    /// Starts an action and gives its answer. Who drops the answer stops only the wait and never the action, because half an approval must not exist. An action with a fault of its own answers [`Fault::Broken`], so the window stays and the data can close.
    pub fn run<T, F>(
        &self,
        action: impl FnOnce(Arc<Core>) -> F,
    ) -> impl Future<Output = Result<T, Fault>> + 'static
    where
        T: Send + 'static,
        F: Future<Output = Result<T, Fault>> + Send + 'static,
    {
        let action = action(Arc::clone(&self.core));
        let started = match &*self.core {
            Core::App(_) => self.start(action),
            #[cfg(any(test, feature = "scenes"))]
            Core::Example(_) => example::answer(action),
        };
        async move {
            match started {
                Started::Thread(action) => match action.await {
                    Ok(answer) => answer,
                    Err(error) if error.is_panic() => Err(Fault::Broken),
                    Err(_) => pending().await,
                },
                // The program ends, so nobody reads the answer.
                Started::Never => pending().await,
                #[cfg(any(test, feature = "scenes"))]
                Started::Example(answer) => answer,
            }
        }
    }

    /// Starts an action on the threads of the runtime.
    fn start<T: Send + 'static>(
        &self,
        action: impl Future<Output = Result<T, Fault>> + Send + 'static,
    ) -> Started<T> {
        let Ok(busy) = Arc::clone(&self.busy).try_read_owned() else {
            return Started::Never;
        };
        Started::Thread(self.handle.spawn(async move {
            let _busy = busy;
            action.await
        }))
    }
}

/// An action that began.
enum Started<T> {
    Thread(JoinHandle<Result<T, Fault>>),
    /// The program ends, so the action does not start.
    Never,
    #[cfg(any(test, feature = "scenes"))]
    Example(Result<T, Fault>),
}
