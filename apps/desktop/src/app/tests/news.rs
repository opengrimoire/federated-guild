//! The mark of the window and the notifications of the system.

use gpui::{SystemNotification, SystemNotificationResponse};
use guild_app::{Overview, ProposalId, Setting, Situation, StudyLine};

use super::*;
use crate::{APP_ID, APP_NAME};

/// A title that no other text of the app has.
const SECRET_TITLE: &str = "Sueldos de la gerencia";

/// The example with a window that is not in front, as while the person works with another program.
fn away(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, cx) = in_front(cx);
    cx.deactivate_window();
    assert!(!cx.update(|window, _| window.is_window_active()));
    (shell, cx)
}

/// The example with its window in front. The test system keeps notifications only of an app with a name.
fn in_front(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    cx.update(|cx| cx.set_app_identity(APP_ID, APP_NAME));
    let (shell, cx) = example(Start::Usual, cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert!(cx.update(|window, _| window.is_window_active()));
    (shell, cx)
}

/// A new study that waits for a decision.
fn proposed(number: u8, overview: &mut Overview) -> ProposalId {
    let id = ProposalId::from([number; 32]);
    let study = StudyLine {
        id,
        title: SECRET_TITLE.to_owned(),
        situation: Situation::Proposed,
        can_decide: true,
        ..overview.studies[0].clone()
    };
    overview.studies.push(study);
    id
}

/// The study that runs gets its result.
fn finish(overview: &mut Overview) -> ProposalId {
    let mut studies = overview.studies.iter_mut();
    let study = studies
        .find(|study| study.situation == Situation::Running)
        .unwrap();
    study.situation = Situation::Done;
    study.id
}

fn titles(shown: &[SystemNotification]) -> Vec<&str> {
    shown.iter().map(|shown| shown.title.as_ref()).collect()
}

fn answer(tag: &'static str, cx: &mut VisualTestContext) {
    cx.simulate_system_notification_response(SystemNotificationResponse {
        tag: tag.into(),
        action_id: None,
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_notification_never_names_a_study_a_group_or_an_organization(cx: &mut TestAppContext) {
    let (shell, cx) = away(cx);
    change(cx, |overview| {
        proposed(1, overview);
        finish(overview);
    });
    let shown = cx.shown_system_notifications();
    assert_eq!(
        titles(&shown),
        ["A study needs your decision", "A study has its result"]
    );
    // Somebody who sees the screen, or who reads the notifications of the system, learns no name from them.
    let overview = shell.read_with(cx, |shell, cx| {
        shell.desk.read(cx).overview().ready().cloned()
    });
    let overview = overview.unwrap();
    let groups = overview.groups.iter();
    let names = groups.flat_map(|group| {
        let people = group.members.iter().chain(&group.invited);
        people.chain([&group.name, &group.server])
    });
    let names: Vec<&String> = names
        .chain(overview.studies.iter().map(|study| &study.title))
        .collect();
    assert!(names.iter().any(|name| *name == SECRET_TITLE));
    assert!(names.len() > 20);
    for shown in &shown {
        let all = format!("{} {} {}", shown.tag, shown.title, shown.body);
        for name in &names {
            assert!(!all.contains(name.as_str()), "{all} names {name}");
        }
        assert!(shown.actions.is_empty());
    }
}

#[gpui::test]
fn what_is_there_at_the_start_is_no_news(cx: &mut TestAppContext) {
    let (_, cx) = away(cx);
    // The example starts with a study to decide and with a result.
    assert!(cx.shown_system_notifications().is_empty());
    // A change without a decision or a result is no news either.
    change(cx, |overview| overview.studies[1].approvals = Some(18));
    assert!(cx.shown_system_notifications().is_empty());
}

#[gpui::test]
fn a_window_in_front_shows_the_news_itself(cx: &mut TestAppContext) {
    let (_, cx) = in_front(cx);
    change(cx, |overview| {
        proposed(1, overview);
    });
    assert!(cx.shown_system_notifications().is_empty());
    assert!(spoken(cx).contains("2 to decide"));
}

#[gpui::test]
fn the_switch_of_the_settings_stops_the_notifications(cx: &mut TestAppContext) {
    let (_, cx) = away(cx);
    cx.update(|window, cx| {
        choices::choose(Setting::Notifications(false), window.appearance(), cx);
    });
    change(cx, |overview| {
        proposed(1, overview);
        finish(overview);
    });
    assert!(cx.shown_system_notifications().is_empty());
    cx.update(|window, cx| {
        choices::choose(Setting::Notifications(true), window.appearance(), cx);
    });
    change(cx, |overview| {
        proposed(2, overview);
    });
    assert_eq!(
        titles(&cx.shown_system_notifications()),
        ["2 studies need your decision"]
    );
}

#[gpui::test]
fn a_press_on_a_notification_opens_its_place(cx: &mut TestAppContext) {
    let (shell, cx) = away(cx);
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.open(View::Groups, cx)));
    let mut done = None;
    change(cx, |overview| done = Some(finish(overview)));
    answer("result", cx);
    assert!(cx.update(|window, _| window.is_window_active()));
    assert_eq!(view_of(&shell, cx), View::Study(done.unwrap()));
    // The window is in front, so the system takes the notification back where it can.
    assert_eq!(cx.dismissed_system_notifications(), ["result"]);
    assert!(cx.delivered_system_notifications().is_empty());

    // With more than one study, the list is the place.
    cx.deactivate_window();
    change(cx, |overview| {
        proposed(1, overview);
    });
    change(cx, |overview| {
        proposed(2, overview);
    });
    let shown = cx.shown_system_notifications();
    assert_eq!(
        titles(&shown[1..]),
        [
            "A study needs your decision",
            "2 studies need your decision"
        ]
    );
    // The second one took the place of the first one.
    assert_eq!(cx.delivered_system_notifications().len(), 1);
    answer("decision", cx);
    assert_eq!(view_of(&shell, cx), View::Studies);
    // A notification of another program, or of an older version, opens nothing.
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.open(View::Groups, cx)));
    answer("other", cx);
    assert_eq!(view_of(&shell, cx), View::Groups);
}

#[gpui::test]
fn a_study_that_is_gone_opens_the_list(cx: &mut TestAppContext) {
    let (shell, cx) = away(cx);
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.open(View::Groups, cx)));
    change(cx, |overview| {
        proposed(1, overview);
    });
    change(cx, |overview| {
        overview.studies.pop();
    });
    answer("decision", cx);
    assert_eq!(view_of(&shell, cx), View::Studies);
}
