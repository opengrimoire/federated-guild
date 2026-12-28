//! The bridge to `guild-app`. It owns the only `tokio` runtime, so no other module uses `tokio`.

mod desk;
mod loaded;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::future::{Future, pending};
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gpui::Global;
use guild_app::{App, Fault, Options, Preferences, Setting};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::RwLock;

pub use desk::Desk;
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

/// Starts the actions of `guild-app`.
#[derive(Clone)]
pub struct Work {
    handle: Handle,
    app: Arc<App>,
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
        let runtime = Builder::new_multi_thread()
            .worker_threads(THREADS)
            .enable_all()
            .build()?;
        let work = Work {
            handle: runtime.handle().clone(),
            app: Arc::new(App::new(options)),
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
            // No action starts while this is held.
            let _end = finished.ok();
            let _ = tokio::time::timeout(LONGEST_END, work.app.close()).await;
        });
        runtime.shutdown_background();
    }
}

impl Work {
    /// The choices of the person, as the file has them.
    pub fn preferences(&self) -> Preferences {
        self.app.preferences()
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
        settings.push_back(setting);
        drop(settings);
        self.run(move |app| async move {
            // Each action saves the oldest one, whatever action the system starts first.
            let _turn = unsaved.turn.lock().unwrap_or_else(PoisonError::into_inner);
            first(&unsaved.settings).map_or(Ok(()), |setting| app.save_setting(setting))
        })
    }

    /// Starts an action and gives its answer. Who drops the answer stops only the wait and never the action, because half an approval must not exist. An action with a fault of its own answers [`Fault::Broken`], so the window stays and the data can close.
    pub fn run<T, F>(
        &self,
        action: impl FnOnce(Arc<App>) -> F,
    ) -> impl Future<Output = Result<T, Fault>> + 'static
    where
        T: Send + 'static,
        F: Future<Output = Result<T, Fault>> + Send + 'static,
    {
        let started = Arc::clone(&self.busy).try_read_owned().ok().map(|busy| {
            let action = action(Arc::clone(&self.app));
            self.handle.spawn(async move {
                let _busy = busy;
                action.await
            })
        });
        async move {
            match started {
                Some(action) => match action.await {
                    Ok(answer) => answer,
                    Err(error) if error.is_panic() => Err(Fault::Broken),
                    Err(_) => pending().await,
                },
                // The program ends, so nobody reads the answer.
                None => pending().await,
            }
        }
    }
}
