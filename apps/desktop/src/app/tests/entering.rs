//! The ways into a group: an invitation, a new group, and a copy.

use std::path::PathBuf;

use guild_app::{App as Guild, KeyPlace, Language, NewGroup, Options};
use guild_lab::town::{CODE, Town};

use super::findings::{focused, tree};
use super::*;
use crate::scenes::{COPY_KEY, INVITATION};
use crate::testing::until;
use crate::texts::faults;

/// Longer than the pause after a change.
const INVITE: &str = "Invite an organization";
const PAUSE: Duration = Duration::from_millis(300);

fn groups_of(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<String> {
    shell.read_with(cx, |shell, cx| {
        let overview = shell.desk.read(cx).overview().ready();
        let groups = overview.into_iter().flat_map(|overview| &overview.groups);
        groups.map(|group| group.name.clone()).collect()
    })
}

/// Whether the button "Join" does something now.
fn can_join(cx: &mut VisualTestContext) -> bool {
    let tree: serde_json::Value = serde_json::from_str(&spoken(cx)).unwrap();
    let nodes = tree["nodes"].as_object().unwrap();
    let join = nodes.values().find(|node| node["aria"]["label"] == "Join");
    let join = &join.expect("the way in is always in sight")["aria"];
    let actions = join["on_action"].as_array().into_iter().flatten();
    actions.into_iter().any(|action| action == "Click")
}

/// Opens the page for a new group and writes its name.
fn name_group(shell: &Entity<Shell>, name: &str, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| shell.open(View::Create, cx));
    go_to("Name of the group", cx);
    paste(name, cx);
}

#[gpui::test]
fn a_person_sees_the_group_before_joining_it(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Empty, cx);
    // The field has the focus from the start.
    paste(&format!("  {INVITATION}\n"), cx);
    assert!(!can_join(cx));
    cx.executor().advance_clock(PAUSE);
    cx.run_until_parked();
    let page = spoken(cx);
    assert!(page.contains("Hoteles de la costa"), "{page}");
    assert_eq!(groups_of(&shell, cx), Vec::<String>::new());
    press("join", cx);
    assert_eq!(groups_of(&shell, cx), ["Hoteles de la costa"]);
    // The next thing for a member is a study.
    assert_eq!(view_of(&shell, cx), View::Studies);
    shell.read_with(cx, |shell, _| assert!(shell.forms.join.is_none()));
}

/// A text of another person can have any length. The field keeps only what an invitation can need.
#[gpui::test]
fn attack_the_join_field_with_a_very_long_text(cx: &mut TestAppContext) {
    use crate::groups::JOIN_ROOM;
    let (shell, cx) = example(Start::Empty, cx);
    let form = shell.update_in(cx, Shell::join_form);
    form.update_in(cx, |form, window, cx| form.focus(window, cx));
    paste(&"a".repeat(JOIN_ROOM * 3), cx);
    form.read_with(cx, |form, cx| assert_eq!(form.kept(cx), JOIN_ROOM));
    cx.executor().advance_clock(PAUSE);
    cx.run_until_parked();
    assert!(!can_join(cx));
}

#[gpui::test]
fn another_text_takes_the_old_answer_away(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Empty, cx);
    let form = shell.update_in(cx, Shell::join_form);
    form.update_in(cx, |form, window, cx| form.focus(window, cx));
    paste(INVITATION, cx);
    cx.executor().advance_clock(PAUSE);
    cx.run_until_parked();
    assert!(can_join(cx));
    paste("x", cx);
    assert!(!can_join(cx));
    cx.executor().advance_clock(PAUSE);
    cx.run_until_parked();
    assert!(!can_join(cx));
    let page = spoken(cx);
    assert!(page.contains("The invitation is not complete"), "{page}");
}

#[gpui::test]
fn enter_creates_a_group_only_when_it_is_complete(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Empty, cx);
    name_group(&shell, "  Red del norte ", cx);
    press_keys("enter", cx);
    assert_eq!(groups_of(&shell, cx), Vec::<String>::new());
    go_to("Address of the server", cx);
    paste("no address", cx);
    press_keys("enter", cx);
    assert_eq!(groups_of(&shell, cx), Vec::<String>::new());
    assert_eq!(view_of(&shell, cx), View::Create);
    press_keys("ctrl-a", cx);
    paste("https://norte.example/", cx);
    press_keys("enter", cx);
    assert_eq!(groups_of(&shell, cx), ["Red del norte"]);
    // The next thing for an administrator is to invite.
    assert_eq!(view_of(&shell, cx), View::Groups);
    assert_eq!(focused(cx), INVITE);
}

#[gpui::test]
fn a_draft_waits_for_the_person(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    name_group(&shell, "Red del norte", cx);
    press_keys("alt-3 alt-left", cx);
    assert_eq!(view_of(&shell, cx), View::Create);
    assert!(spoken(cx).contains("Red del norte"));
}

/// Chooses the file of a copy in the window of the system.
fn choose(path: Option<&str>, cx: &mut VisualTestContext) {
    press("choose-copy", cx);
    assert!(cx.did_prompt_for_paths());
    let paths = path.map(|path| vec![PathBuf::from(path)]);
    cx.simulate_path_prompt_response(|_| paths);
    cx.run_until_parked();
}

#[gpui::test]
fn a_copy_takes_the_place_of_lost_data(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Fault(Fault::KeyMissing), cx);
    choose(None, cx);
    assert!(cx.debug_bounds("restore").is_none());
    choose(Some("/home/ana/secret folder/one.guildcopy"), cx);
    choose(None, cx);
    choose(Some("/home/ana/secret folder/one.guildcopy"), cx);
    let page = spoken(cx);
    assert!(page.contains("one.guildcopy"), "{page}");
    assert!(!page.contains("secret folder"), "the page shows a path");
    // The field of the key has the focus after the choice.
    paste("another key", cx);
    press_keys("enter", cx);
    assert!(spoken(cx).contains("does not open"), "{}", spoken(cx));
    assert_eq!(groups_of(&shell, cx), Vec::<String>::new());
    press_keys("ctrl-a", cx);
    paste(COPY_KEY, cx);
    assert!(!spoken(cx).contains(COPY_KEY), "the page says the key");
    press_keys("enter", cx);
    assert_eq!(groups_of(&shell, cx).len(), 2);
    shell.read_with(cx, |shell, _| assert!(shell.forms.restore.is_none()));
}

#[gpui::test]
fn the_key_of_a_copy_does_not_wait_for_the_person(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Empty, cx);
    press("open-restore", cx);
    assert_eq!(view_of(&shell, cx), View::Restore);
    choose(Some("/one.guildcopy"), cx);
    paste(COPY_KEY, cx);
    press_keys("alt-3", cx);
    shell.read_with(cx, |shell, _| assert!(shell.forms.restore.is_none()));
    press_keys("alt-left", cx);
    assert_eq!(view_of(&shell, cx), View::Restore);
    assert!(cx.debug_bounds("restore").is_none());
}

#[gpui::test]
fn a_person_without_an_invitation_goes_on_from_a_copy(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Empty, cx);
    press("open-restore", cx);
    choose(Some("/one.guildcopy"), cx);
    paste(COPY_KEY, cx);
    press_keys("enter", cx);
    assert_eq!(groups_of(&shell, cx).len(), 2);
    assert_eq!(view_of(&shell, cx), View::Studies);
    // Nothing leads back to a copy, which would take the place of data that works.
    press_keys("alt-left", cx);
    assert_ne!(view_of(&shell, cx), View::Restore);
    shell.update(cx, |shell, cx| shell.open(View::Restore, cx));
    cx.run_until_parked();
    assert_eq!(view_of(&shell, cx), View::Studies);
    assert!(cx.debug_bounds("choose-copy").is_none());
}

#[gpui::test]
fn only_lost_data_offers_a_copy(cx: &mut TestAppContext) {
    let offers = [
        (Fault::DamagedData, true),
        (Fault::WrongKey, true),
        (Fault::AlreadyOpen, false),
        (Fault::OtherVersion, false),
        (Fault::Keyring, false),
    ];
    for (fault, is_offered) in offers {
        let mut cx = cx.new_app();
        let (_, cx) = example(Start::Fault(fault.clone()), &mut cx);
        let offer = cx.debug_bounds("choose-copy");
        assert_eq!(offer.is_some(), is_offered, "{fault:?}");
    }
}

#[gpui::test]
fn a_real_server_gives_a_group_and_accepts_an_invitation(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let town = runtime.block_on(Town::start(&folder.join(""))).unwrap();
    let invitation = runtime.block_on(async {
        let administrator = Guild::new(Options {
            folder: folder.join("administrator"),
            key: KeyPlace::File,
            certificate: None,
        });
        let group = NewGroup {
            server: town.address.clone(),
            name: "Hoteles de la costa".to_owned(),
            organization: None,
            code: Some(CODE.to_owned()),
        };
        let group = administrator.create_group(group).await.unwrap();
        let invitation = administrator.invite(&group, "Hotel Aurora").await.unwrap();
        administrator.close().await;
        invitation
    });
    let (engine, shell, cx) = open(&folder, cx);
    until(cx, |cx| {
        shell.read_with(cx, |shell, _| shell.forms.join.is_some())
    });
    let form = shell.update_in(cx, Shell::join_form);
    form.update(cx, |form, cx| form.write(&invitation, cx));
    until(cx, |cx| {
        form.read_with(cx, |form, _| form.name() == Some("Hoteles de la costa"))
    });
    assert_eq!(groups_of(&shell, cx), Vec::<String>::new());
    press("join", cx);
    until(cx, |cx| {
        shell.read_with(cx, |shell, _| shell.forms.join.is_none())
    });
    assert_eq!(view_of(&shell, cx), View::Studies);
    name_group(&shell, "Red del norte", cx);
    go_to("Address of the server", cx);
    paste(&town.address, cx);
    go_to("Code", cx);
    paste(CODE, cx);
    press_keys("enter", cx);
    until(cx, |cx| {
        shell.read_with(cx, |shell, cx| {
            let overview = shell.desk.read(cx).overview().ready();
            overview.is_some_and(|overview| overview.groups.len() == 2)
        })
    });
    engine.close();
}

#[gpui::test]
fn each_fault_of_the_start_has_one_layout(cx: &mut TestAppContext) {
    let faults = [
        Fault::Broken,
        Fault::AlreadyOpen,
        Fault::Folder,
        Fault::Keyring,
        Fault::KeyMissing,
        Fault::WrongKey,
        Fault::Storage,
        Fault::DamagedData,
        Fault::OtherVersion,
        Fault::Setup,
    ];
    for fault in faults {
        let mut cx = cx.new_app();
        let (_, cx) = example(Start::Fault(fault.clone()), &mut cx);
        let said = faults::fault(Language::En, &fault);
        let page = spoken(cx);
        let title = faults::title(Language::En, &fault);
        assert!(page.contains(title), "{fault:?}: {page}");
        let to_do = said.to_do.expect("each fault of the start says what to do");
        assert!(page.contains(&*to_do), "{fault:?}: {page}");
        assert!(cx.debug_bounds("try-again").is_some(), "{fault:?}");
        let Some(cause) = said.cause else { continue };
        // The row says its cause before it is open, and opens it for the eyes.
        assert!(page.contains(cause.words()), "{fault:?}: {page}");
        for is_open in [false, true] {
            let tree = tree(cx);
            let mut nodes = tree["nodes"].as_object().unwrap().values();
            let row = nodes
                .find(|node| node["aria"]["label"] == "Why" && node["aria"]["role"] == "Button");
            assert_eq!(row.unwrap()["aria"]["expanded"], is_open, "{fault:?}");
            press("cause", cx);
        }
    }
}
