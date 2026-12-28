//! The work of an example. It uses no other thread, so an image and a test never wait for an answer.

use std::io;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use guild_app::Fault;
use tokio::runtime::Builder;

use super::{Core, Engine, Started, Work};
use crate::scenes::Example;

impl Work {
    /// Starts the actions of an example.
    ///
    /// # Errors
    ///
    /// Fails when the system does not give the runtime.
    pub fn example(example: Example) -> io::Result<Self> {
        // An example answers at once. Its runtime has no threads, no clock and no network, so many examples in one program take nothing from the system.
        let core = Core::Example(Box::new(example));
        Engine::on(&mut Builder::new_current_thread(), core).map(|engine| engine.work())
    }
}

/// The answer of an example, which comes at once or never.
pub fn answer<T>(action: impl Future<Output = Result<T, Fault>>) -> Started<T> {
    match pin!(action).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Started::Example(answer),
        Poll::Pending => Started::Never,
    }
}

#[cfg(test)]
impl Work {
    /// Changes what the example knows, as news from a server do.
    pub fn change(&self, change: impl FnOnce(&mut guild_app::Overview)) {
        match &*self.core {
            Core::Example(example) => example.change(change),
            Core::App(_) => panic!("only an example changes like this"),
        }
    }

    /// The next decision about a study fails.
    pub fn refuse(&self, fault: Fault) {
        match &*self.core {
            Core::Example(example) => example.refuse(fault),
            Core::App(_) => panic!("only an example refuses like this"),
        }
    }
}
