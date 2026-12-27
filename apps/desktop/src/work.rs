//! The bridge to `guild-app`. It owns the only `tokio` runtime, so no other module uses `tokio`.

mod desk;
mod loaded;
#[cfg(test)]
mod tests;

use std::future::{Future, pending};
use std::io;
use std::panic::resume_unwind;
use std::sync::Arc;
use std::time::Duration;

use gpui::Global;
use guild_app::{App, Options};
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
    /// Starts an action and gives its answer. Who drops the answer stops only the wait and never the action, because half an approval must not exist.
    pub fn run<T, F>(&self, action: impl FnOnce(Arc<App>) -> F) -> impl Future<Output = T> + 'static
    where
        T: Send + 'static,
        F: Future<Output = T> + Send + 'static,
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
                    Err(error) if error.is_panic() => resume_unwind(error.into_panic()),
                    Err(_) => pending().await,
                },
                // The program ends, so nobody reads the answer.
                None => pending().await,
            }
        }
    }
}
