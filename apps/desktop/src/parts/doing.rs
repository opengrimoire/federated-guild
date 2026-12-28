//! One action that a person asked for.

use std::sync::Arc;

use gpui::{Context, Window};
use guild_app::Fault;

use crate::work::{Core, Work};

/// Whether an action works now, and why the last one failed. A view has one for each group of actions that exclude each other.
#[derive(Default)]
pub struct Doing {
    is_running: bool,
    fault: Option<Fault>,
}

impl Doing {
    /// Whether the action works now.
    pub fn is_running(&self) -> bool {
        self.is_running
    }

    /// Why the last action failed.
    pub fn fault(&self) -> Option<&Fault> {
        self.fault.as_ref()
    }

    /// The person changed something, so the fault of the last action is old.
    pub fn forget(&mut self) {
        self.fault = None;
    }

    /// The action starts. It answers `false` while another one works, because a second press must not do it twice.
    pub fn begin(&mut self) -> bool {
        if self.is_running {
            return false;
        }
        *self = Self {
            is_running: true,
            fault: None,
        };
        true
    }

    /// The action ends. It keeps the fault and gives the answer.
    pub fn end<T>(&mut self, result: Result<T, Fault>) -> Option<T> {
        self.is_running = false;
        match result {
            Ok(answer) => Some(answer),
            Err(fault) => {
                self.fault = Some(fault);
                None
            }
        }
    }

    /// Starts an action of the core, if no other one works. `of` finds this value in its view again, and `then` gets the answer. The action goes on when the view closes, but then nobody gets the answer.
    pub fn starts<V, T, F>(
        &mut self,
        of: fn(&mut V) -> &mut Self,
        action: impl FnOnce(Arc<Core>) -> F,
        then: impl FnOnce(&mut V, T, &mut Window, &mut Context<V>) + 'static,
        window: &mut Window,
        cx: &mut Context<V>,
    ) where
        V: 'static,
        T: Send + 'static,
        F: Future<Output = Result<T, Fault>> + Send + 'static,
    {
        if self.begin() {
            let answer = cx.global::<Work>().run(action);
            Self::waits(of, answer, then, window, cx);
        }
    }

    /// Waits for the answer of an action that began.
    pub fn waits<V, T>(
        of: fn(&mut V) -> &mut Self,
        answer: impl Future<Output = Result<T, Fault>> + 'static,
        then: impl FnOnce(&mut V, T, &mut Window, &mut Context<V>) + 'static,
        window: &mut Window,
        cx: &mut Context<V>,
    ) where
        V: 'static,
        T: 'static,
    {
        cx.spawn_in(window, async move |view, cx| {
            let answer = answer.await;
            // The view or the window can be closed.
            let _ = view.update_in(cx, |view, window, cx| {
                if let Some(answer) = of(view).end(answer) {
                    then(view, answer, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
