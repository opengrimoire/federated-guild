//! The page of the groups and the invitations of the administrator.

use guild_app::NewGroup;

use super::findings::focused;
use super::*;
use crate::scenes::INVITATION;

const INVITE: &str = "Invite an organization";

/// Opens the group that the person administers.
fn open_own(cx: &mut VisualTestContext) {
    press_keys("alt-2", cx);
    press("group-1", cx);
}

#[gpui::test]
fn the_text_of_an_invitation_is_there_only_on_request(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    open_own(cx);
    assert!(!spoken(cx).contains(INVITATION));
    go_to(INVITE, cx);
    paste(" Papelería Luna ", cx);
    press_keys("enter", cx);
    let page = spoken(cx);
    assert!(page.contains(INVITATION), "{page}");
    assert!(page.contains("Send this text only to Papelería Luna,"));
    press("done", cx);
    let page = spoken(cx);
    assert!(!page.contains(INVITATION), "{page}");
    // The next name can follow.
    assert_eq!(focused(cx), INVITE);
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
    open_own(cx);
    go_to(INVITE, cx);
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
fn an_answer_does_not_open_in_a_closed_group(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    open_own(cx);
    let group = Example::groups()[1].id;
    let page = shell.update(cx, Shell::groups_page);
    // The answer comes after the person opened another group.
    let first = Example::groups()[0].id;
    page.update_in(cx, |page, window, cx| {
        let invitations = page.invitations(group, window, cx);
        invitations.update(cx, |invitations, cx| {
            invitations.ask("Hotel Aurora".to_owned(), window, cx);
        });
        page.open(first, cx);
    });
    cx.run_until_parked();
    assert!(!spoken(cx).contains(INVITATION));
    press("group-1", cx);
    let page = spoken(cx);
    assert!(page.contains(INVITE), "{page}");
    assert!(!page.contains(INVITATION), "{page}");
}

#[gpui::test]
fn only_the_administrator_of_a_small_group_sees_its_note(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    press_keys("alt-2", cx);
    // The first group is small too, and another person administers it.
    change(cx, |overview| overview.groups[0].members.truncate(6));
    press("group-0", cx);
    let page = spoken(cx);
    assert!(page.contains("Artesanías Xóchitl"), "{page}");
    assert!(!page.contains("can stay hidden"), "{page}");
    press("group-1", cx);
    let page = spoken(cx);
    let note = "With 6 organizations, many parts of the result can stay hidden.";
    assert!(page.contains(note), "{page}");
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
    assert!(page.contains("No organizations yet"), "{page}");
    // The only group is open. Nothing in a result can stay hidden without organizations.
    assert!(
        page.contains("A study needs at least 5 organizations."),
        "{page}"
    );
    assert!(!page.contains("can stay hidden"), "{page}");
    assert!(cx.debug_bounds("propose").is_none());
    assert_eq!(view_of(&shell, cx), View::Groups);
}

#[gpui::test]
fn a_row_says_the_size_and_the_place_of_a_group_and_one_is_open(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("alt-2", cx);
    let page = spoken(cx);
    let own = "Red de oficinas de turismo, 6 organizations, You administer it";
    for row in ["Comercios del centro histórico, 21 organizations", own] {
        assert!(page.contains(row), "no {row} in {page}");
    }
    assert!(!page.contains("Artesanías Xóchitl"), "{page}");
    press("group-0", cx);
    assert!(cx.debug_bounds("group-0-detail").is_some());
    press("group-1", cx);
    assert!(cx.debug_bounds("group-0-detail").is_none());
    assert!(cx.debug_bounds("group-1-detail").is_some());
}

#[gpui::test]
fn an_organization_that_waits_sees_it_before_it_opens_the_group(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("alt-2", cx);
    change(cx, |overview| {
        let group = &mut overview.groups[0];
        group.membership = guild_member::Membership::Waiting;
        group.members.clear();
    });
    let page = spoken(cx);
    let row = "Comercios del centro histórico, No organizations yet, Waiting to get in";
    assert!(page.contains(row), "{page}");
}
