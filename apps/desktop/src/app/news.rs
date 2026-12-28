//! The news of the studies while the person looks at something else: the mark of the window and the notifications of the system. A notification can stay on a screen that other people see, so it never names a study or a group.

use gpui::{
    AnyWindowHandle, App, Context, SystemNotification, SystemNotificationResponse, WeakEntity,
    Window,
};
use guild_app::{News, ProposalId};

use super::Shell;
use super::choices::choices;
use super::route::View;
use crate::texts::{language, studies};

/// What a notification is about. Each kind has one notification, and a new one takes the place of the earlier one where the system can do that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Decision,
    Result,
}

impl Kind {
    const ALL: [Self; 2] = [Self::Decision, Self::Result];

    /// The name of the notification for the system. The person never sees it.
    const fn tag(self) -> &'static str {
        match self {
            Self::Decision => "decision",
            Self::Result => "result",
        }
    }
}

/// The studies with news that the person did not see in the window.
#[derive(Default)]
pub(super) struct Unseen {
    decisions: Vec<ProposalId>,
    results: Vec<ProposalId>,
    /// The person came back to the window after the last news.
    is_seen: bool,
}

impl Unseen {
    fn of(&self, kind: Kind) -> &[ProposalId] {
        match kind {
            Kind::Decision => &self.decisions,
            Kind::Result => &self.results,
        }
    }

    /// Adds news. What the person saw in the window before is not counted again.
    fn add(&mut self, news: &News) {
        if self.is_seen {
            *self = Self::default();
        }
        for (known, new) in [
            (&mut self.decisions, &news.decisions),
            (&mut self.results, &news.results),
        ] {
            for study in new {
                if !known.contains(study) {
                    known.push(*study);
                }
            }
        }
    }
}

impl Shell {
    /// Tells the person about news of the studies, if the window is not in front. In front, the page shows it.
    pub(super) fn tell(&mut self, news: &News, window: &Window, cx: &mut Context<Self>) {
        if window.is_window_active() {
            return;
        }
        window.request_attention();
        self.unseen.add(news);
        if !choices(cx).notifications {
            return;
        }
        let language = language(cx);
        for (kind, new) in [
            (Kind::Decision, &news.decisions),
            (Kind::Result, &news.results),
        ] {
            if new.is_empty() {
                continue;
            }
            let count = self.unseen.of(kind).len();
            let title = match kind {
                Kind::Decision => studies::news_decide(language, count),
                Kind::Result => studies::news_result(language, count),
            };
            cx.show_system_notification(SystemNotification {
                tag: kind.tag().into(),
                title: title.into(),
                body: "".into(),
                actions: Vec::new(),
            });
        }
    }

    /// The person looks at the window, so the notifications have nothing new.
    pub(super) fn see_news(&mut self, cx: &mut Context<Self>) {
        if self.unseen.is_seen {
            return;
        }
        self.unseen.is_seen = true;
        for kind in Kind::ALL {
            if !self.unseen.of(kind).is_empty() {
                // The system takes it back if it can, and nothing waits for that.
                cx.dismiss_system_notification(kind.tag()).detach();
            }
        }
    }

    /// Opens the place of a notification: the study, if it is about one study that is still here, or the list of the studies.
    fn open_news(&mut self, kind: Kind, cx: &mut Context<Self>) {
        let place = match self.unseen.of(kind) {
            [study] if self.desk.read(cx).study(study).is_some() => View::Study(*study),
            _ => View::Studies,
        };
        self.open(place, cx);
    }
}

/// Brings the window to the front after a press on a notification, and opens its place. On Wayland the system decides whether the window comes to the front or only gets a mark.
pub(super) fn answer_notifications(window: AnyWindowHandle, shell: WeakEntity<Shell>, cx: &App) {
    cx.on_system_notification_response(move |response: SystemNotificationResponse, cx| {
        let Some(kind) = Kind::ALL
            .into_iter()
            .find(|kind| kind.tag() == response.tag.as_ref())
        else {
            return;
        };
        // The window can be closed already, and then nothing opens.
        let _ = window.update(cx, |_, window, cx| {
            window.activate_window();
            let _ = shell.update(cx, |shell, cx| shell.open_news(kind, cx));
        });
    });
}
