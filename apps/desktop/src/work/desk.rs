use gpui::{Context, Task};
use guild_app::Overview;

use super::{Loaded, Work};

/// The overview of all groups and studies. Every screen observes this one entity.
pub struct Desk {
    overview: Loaded<Overview>,
    _following: Task<()>,
}

impl Desk {
    /// Opens the data and follows its changes.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            overview: Loaded::Waiting,
            _following: follow(cx),
        }
    }

    /// What is known now.
    pub fn overview(&self) -> &Loaded<Overview> {
        &self.overview
    }

    /// Opens the data again after a fault.
    pub fn try_again(&mut self, cx: &mut Context<Self>) {
        self.overview = Loaded::Waiting;
        self._following = follow(cx);
        cx.notify();
    }

    fn show(&mut self, overview: Loaded<Overview>, cx: &mut Context<Self>) {
        if self.overview != overview {
            self.overview = overview;
            cx.notify();
        }
    }
}

fn follow(cx: &mut Context<Desk>) -> Task<()> {
    let work = cx.global::<Work>().clone();
    cx.spawn(async move |desk, cx| {
        // A copy that takes the place of the data closes the old data. Then the new one is followed.
        loop {
            let mut changes = match work.run(|core| async move { core.follow().await }).await {
                Ok(changes) => changes,
                Err(fault) => {
                    // Without the entity, nobody needs the answer.
                    let _ = desk.update(cx, |desk, cx| desk.show(Loaded::Fault(fault), cx));
                    return;
                }
            };
            loop {
                let overview = changes.borrow_and_update().clone();
                let shown = desk.update(cx, |desk, cx| desk.show(Loaded::Ready(overview), cx));
                if shown.is_err() {
                    return;
                }
                if changes.changed().await.is_err() {
                    break;
                }
            }
        }
    })
}
