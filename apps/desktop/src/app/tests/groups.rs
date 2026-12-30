//! The page of the groups and the invitations of the administrator.

use guild_app::NewGroup;

use super::*;
use crate::scenes::INVITATION;

/// The name that a screen reader says for the control with the focus.
fn focused(cx: &mut VisualTestContext) -> String {
    let tree: serde_json::Value = serde_json::from_str(&spoken(cx)).unwrap();
    let focus = tree["gpui_focus"].as_str().unwrap_or_default();
    let label = &tree["nodes"][focus]["aria"]["label"];
    label.as_str().unwrap_or_default().to_owned()
}

#[gpui::test]
fn the_text_of_an_invitation_is_there_only_on_request(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("alt-2", cx);
    assert!(!spoken(cx).contains(INVITATION));
    go_to("Name of the organization", cx);
    paste(" Papelería Luna ", cx);
    press_keys("enter", cx);
    let page = spoken(cx);
    assert!(page.contains(INVITATION), "{page}");
    assert!(page.contains("Send this text only to Papelería Luna,"));
    press("done", cx);
    let page = spoken(cx);
    assert!(!page.contains(INVITATION), "{page}");
    // The next name can follow.
    assert_eq!(focused(cx), "Name of the organization");
    let show = "Show: Invitation for Papelería Luna";
    go_to(show, cx);
    press_keys("enter", cx);
    assert!(spoken(cx).contains(INVITATION));
    press_keys("escape", cx);
    assert!(!spoken(cx).contains(INVITATION));
    assert_eq!(focused(cx), show);
}

#[gpui::test]
fn a_name_can_be_in_a_group_only_once(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("alt-2", cx);
    go_to("Name of the organization", cx);
    paste("Hotel Aurora", cx);
    press_keys("enter", cx);
    let page = spoken(cx);
    assert!(!page.contains(INVITATION), "{page}");
    let problem = crate::texts::faults::fault(guild_app::Language::En, &Fault::BadName).in_sight();
    assert!(page.contains(&*problem), "{page}");
    // The problem is about the old name.
    paste(" 2", cx);
    assert!(!spoken(cx).contains(&*problem));
}

#[gpui::test]
fn an_answer_does_not_open_over_another_page(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    press_keys("alt-2", cx);
    let group = Example::groups()[1].id;
    let page = shell.update(cx, Shell::groups_page);
    // The answer comes after the person left.
    shell.update_in(cx, |shell, window, cx| {
        let invitations = page.update(cx, |page, cx| page.invitations(group, window, cx));
        invitations.update(cx, |invitations, cx| {
            invitations.ask("Hotel Aurora".to_owned(), window, cx);
        });
        shell.open(View::History, cx);
    });
    drop(page);
    cx.run_until_parked();
    assert!(!spoken(cx).contains(INVITATION));
    press_keys("alt-1", cx);
    assert_eq!(view_of(&shell, cx), View::Studies);
}

#[gpui::test]
fn only_the_administrator_of_a_small_group_sees_its_note(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    press_keys("alt-2", cx);
    let page = spoken(cx);
    assert!(page.contains("With 6 organizations"), "{page}");
    assert!(!page.contains("With 21 organizations"), "{page}");
    press("propose", cx);
    assert!(matches!(
        view_of(&shell, cx),
        View::Propose { template: None, .. }
    ));
}

#[gpui::test]
fn a_group_without_organizations_has_nobody_to_ask(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Empty, cx);
    press_keys("alt-2", cx);
    // Without groups, the page shows the ways into one.
    assert!(cx.debug_bounds("open-create").is_some());
    let group = NewGroup {
        server: "https://norte.example/".to_owned(),
        name: "Red del norte".to_owned(),
        organization: None,
        code: None,
    };
    cx.update(|_, cx| {
        let work = cx.global::<Work>();
        let created = work.run(|core| async move { core.create_group(group).await });
        cx.spawn(async move |_| created.await.unwrap()).detach();
    });
    cx.run_until_parked();
    let page = spoken(cx);
    assert!(page.contains("Red del norte"), "{page}");
    assert!(!page.contains("can stay hidden"), "{page}");
    press("propose", cx);
    assert_eq!(view_of(&shell, cx), View::Groups);
}
