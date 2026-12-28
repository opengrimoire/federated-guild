//! Something that just happened, such as a copy. The page says it for a while.

use std::time::Duration;

use gpui::{Context, Task};

/// How long the page says it.
pub const WHILE: Duration = Duration::from_secs(3);

/// Whether something just happened. When it ends, the next time is news again.
#[derive(Default)]
pub struct Recent(Option<Task<()>>);

impl Recent {
    /// Whether the page says it now.
    pub fn is_shown(&self) -> bool {
        self.0.is_some()
    }

    /// It happened now. The function finds this value in its view again, for the end.
    pub fn starts<V: 'static>(&mut self, of: fn(&mut V) -> &mut Self, cx: &mut Context<V>) {
        self.0 = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(WHILE).await;
            let _ = view.update(cx, |view, cx| {
                of(view).ends();
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The page stops saying it.
    pub fn ends(&mut self) {
        self.0 = None;
    }
}
