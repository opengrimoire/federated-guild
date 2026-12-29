use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{Context, EventEmitter, Task};
use guild_app::{GroupId, GroupView, News, Overview, ProposalId, Situation, StudyLine};

use super::{Loaded, Work};

/// Time between two looks at the clock.
const TICK: Duration = Duration::from_secs(30);
/// How long the data opens before a person asks what the app waits for.
const PATIENCE: Duration = Duration::from_secs(4);

/// The overview of all groups and studies. Every screen observes this one entity.
pub struct Desk {
    overview: Loaded<Overview>,
    opening: Option<Opening>,
    /// Seconds since 1970.
    now: i64,
    _following: Task<()>,
    _clock: Task<()>,
}

/// The data is on its way.
struct Opening {
    is_slow: bool,
    _patience: Task<()>,
}

impl Desk {
    /// Opens the data and follows its changes.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            overview: Loaded::Waiting,
            opening: Some(Opening::new(cx)),
            now: now(),
            _following: follow(cx),
            _clock: watch_the_clock(cx),
        }
    }

    /// What is known now. While the data opens again, it is still the fault of the last try.
    pub fn overview(&self) -> &Loaded<Overview> {
        &self.overview
    }

    /// Whether the data is on its way.
    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// Whether it takes so long that the system probably waits for the person.
    pub fn is_slow(&self) -> bool {
        self.opening.as_ref().is_some_and(|opening| opening.is_slow)
    }

    /// The time that all sentences use, in seconds since 1970.
    pub fn now(&self) -> i64 {
        self.now
    }

    /// The group with this identifier.
    pub fn group(&self, id: &GroupId) -> Option<&GroupView> {
        let overview = self.overview.ready()?;
        overview.groups.iter().find(|group| group.id == *id)
    }

    /// The study with this identifier.
    pub fn study(&self, id: &ProposalId) -> Option<&StudyLine> {
        let overview = self.overview.ready()?;
        overview.studies.iter().find(|study| study.id == *id)
    }

    /// How many studies wait for a decision of the person.
    pub fn undecided(&self) -> usize {
        let studies = self.overview.ready().map(|overview| &overview.studies);
        let studies = studies.into_iter().flatten();
        studies
            .filter(|study| study.situation == Situation::Proposed)
            .count()
    }

    /// Opens the data again after a fault.
    pub fn try_again(&mut self, cx: &mut Context<Self>) {
        if self.opening.is_none() {
            self.opening = Some(Opening::new(cx));
            self._following = follow(cx);
            cx.notify();
        }
    }

    /// Asks the servers now, for example when the person comes back to the window.
    pub fn look(&self, cx: &Context<Self>) {
        if self.overview.ready().is_some() {
            // The news come with the overview, so nobody waits for this answer.
            drop(cx.global::<Work>().run(|core| async move {
                core.look().await;
                Ok(())
            }));
        }
    }

    /// Shows what the core knows now. What a person finds at the start is not news.
    fn show(&mut self, mut overview: Loaded<Overview>, is_start: bool, cx: &mut Context<Self>) {
        self.now = now();
        if let Loaded::Ready(overview) = &mut overview {
            end_decisions(&mut overview.studies, self.now);
        }
        if let (false, Loaded::Ready(before), Loaded::Ready(next)) =
            (is_start, &self.overview, &overview)
        {
            let news = next.news_since(before);
            if !news.is_empty() {
                cx.emit(news);
            }
        }
        let was_opening = self.opening.take().is_some();
        if was_opening || self.overview != overview {
            self.overview = overview;
            cx.notify();
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        self.now = now();
        if let Loaded::Ready(overview) = &mut self.overview {
            end_decisions(&mut overview.studies, self.now);
        }
        cx.notify();
    }
}

/// A study has something new for the person.
impl EventEmitter<News> for Desk {}

impl Opening {
    fn new(cx: &mut Context<Desk>) -> Self {
        let patience = cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(PATIENCE).await;
            // The app can end before.
            let _ = desk.update(cx, |desk, cx| {
                if let Some(opening) = &mut desk.opening {
                    opening.is_slow = true;
                    cx.notify();
                }
            });
        });
        Self {
            is_slow: false,
            _patience: patience,
        }
    }
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    })
}

/// The time to decide can end between two messages of the core.
fn end_decisions(studies: &mut [StudyLine], now: i64) {
    for study in studies {
        if now < study.deadline {
            continue;
        }
        study.can_decide = false;
        if study.situation == Situation::Proposed {
            study.situation = Situation::Missed;
        }
    }
}

fn watch_the_clock(cx: &mut Context<Desk>) -> Task<()> {
    cx.spawn(async move |desk, cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            if desk.update(cx, Desk::tick).is_err() {
                return;
            }
        }
    })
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
                    let _ = desk.update(cx, |desk, cx| desk.show(Loaded::Fault(fault), true, cx));
                    return;
                }
            };
            let mut is_start = true;
            loop {
                let overview = changes.borrow_and_update().clone();
                let shown = desk.update(cx, |desk, cx| {
                    desk.show(Loaded::Ready(overview), is_start, cx);
                });
                if shown.is_err() {
                    return;
                }
                is_start = false;
                if changes.changed().await.is_err() {
                    break;
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use crate::scenes::Example;

    use super::*;

    #[test]
    fn the_time_to_decide_ends_without_a_message() {
        let mut studies = Example::studies();
        let proposed = |studies: &[StudyLine]| {
            let open = studies.iter().filter(|study| study.can_decide);
            open.count()
        };
        let deadline = studies[0].deadline;
        end_decisions(&mut studies, deadline - 1);
        assert_eq!(proposed(&studies), 1);
        let others = studies[1..].to_vec();
        end_decisions(&mut studies, deadline);
        assert_eq!(proposed(&studies), 0);
        assert_eq!(studies[0].situation, Situation::Missed);
        assert_eq!(studies[1..], others);
        // A person who said no can decide again only until then.
        (studies[0].situation, studies[0].can_decide) = (Situation::Declined, true);
        end_decisions(&mut studies, deadline);
        assert_eq!(studies[0].situation, Situation::Declined);
        assert_eq!(proposed(&studies), 0);
    }
}
