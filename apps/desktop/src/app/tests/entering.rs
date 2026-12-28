//! The ways into a group: an invitation, a new group, and a copy.

use std::path::PathBuf;

use gpui::ClipboardItem;
use guild_app::{App as Guild, KeyPlace, NewGroup, Options};
use guild_lab::town::{CODE, Town};

use super::*;
use crate::scenes::{COPY_KEY, INVITATION};
use crate::testing::until;

/// Longer than the pause after a change.
const PAUSE: Duration = Duration::from_millis(300);

/// Puts a text in the control with the focus, as a person does with a message.
fn paste(text: &str, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    press_keys("ctrl-v", cx);
}

fn press(button: &'static str, cx: &mut VisualTestContext) {
    let place = cx.debug_bounds(button);
    let place = place.unwrap_or_else(|| panic!("no button {button}"));
    cx.simulate_click(place.center(), Modifiers::default());
}

/// Everything that a screen reader gets now, and with it all texts of the controls.
fn spoken(cx: &mut VisualTestContext) -> String {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap()
}

fn groups_of(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<String> {
    shell.read_with(cx, |shell, cx| {
        let overview = shell.desk.read(cx).overview().ready();
        let groups = overview.into_iter().flat_map(|overview| &overview.groups);
        groups.map(|group| group.name.clone()).collect()
    })
}

/// Goes to a control with the keyboard, by the name that a screen reader says.
fn go_to(name: &str, cx: &mut VisualTestContext) {
    for _ in 0..40 {
        press_keys("tab", cx);
        let tree: serde_json::Value = serde_json::from_str(&spoken(cx)).unwrap();
        let focus = tree["gpui_focus"].as_str().unwrap_or_default();
        if tree["nodes"][focus]["aria"]["label"] == name {
            return;
        }
    }
    panic!("no way to {name}: {}", spoken(cx));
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
    let form = shell.update_in(cx, Shell::join_form);
    form.update_in(cx, |form, window, cx| form.focus(window, cx));
    paste(&format!("  {INVITATION}\n"), cx);
    assert!(cx.debug_bounds("join").is_none());
    cx.executor().advance_clock(PAUSE);
    cx.run_until_parked();
    let page = spoken(cx);
    assert!(page.contains("Hoteles de la costa"), "{page}");
    assert_eq!(groups_of(&shell, cx), Vec::<String>::new());
    press("join", cx);
    assert_eq!(groups_of(&shell, cx), ["Hoteles de la costa"]);
    assert_eq!(view_of(&shell, cx), View::Groups);
    shell.read_with(cx, |shell, _| assert!(shell.forms.join.is_none()));
}

#[gpui::test]
fn another_text_takes_the_old_answer_away(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Empty, cx);
    let form = shell.update_in(cx, Shell::join_form);
    form.update_in(cx, |form, window, cx| form.focus(window, cx));
    paste(INVITATION, cx);
    cx.executor().advance_clock(PAUSE);
    cx.run_until_parked();
    assert!(cx.debug_bounds("join").is_some());
    paste("x", cx);
    assert!(cx.debug_bounds("join").is_none());
    cx.executor().advance_clock(PAUSE);
    cx.run_until_parked();
    assert!(cx.debug_bounds("join").is_none());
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
    assert_eq!(view_of(&shell, cx), View::Groups);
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
    choose(Some("/one.guildcopy"), cx);
    paste(COPY_KEY, cx);
    press_keys("alt-3", cx);
    shell.read_with(cx, |shell, _| assert!(shell.forms.restore.is_none()));
    press_keys("alt-1", cx);
    assert!(cx.debug_bounds("restore").is_none());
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
        shell.read_with(cx, |shell, _| shell.route.view() == View::Groups)
    });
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
