//! Making a copy, its key, and going on from it.

use std::path::PathBuf;

use guild_app::{App as Guild, KeyPlace, NewGroup, Options};
use guild_lab::town::{CODE, Town};

use super::*;
use crate::scenes::COPY_KEY;
use crate::testing::until;

const OFFER: &str = "does not have your newest studies";
const NOT_COPIED: &str = "You did not copy the key";

/// Whether the key is on the window.
fn has_key(cx: &mut VisualTestContext) -> bool {
    spoken(cx).contains("Nobody can open the copy without this key")
}

/// Presses the button and answers the window of the system.
fn save(path: Option<&str>, cx: &mut VisualTestContext) {
    press("make-copy", cx);
    assert!(cx.did_prompt_for_new_path());
    let path = path.map(PathBuf::from);
    cx.simulate_new_path_selection(|_| path);
    cx.run_until_parked();
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| cx.read_from_clipboard())?.text()
}

#[gpui::test]
fn the_key_closes_only_after_a_warning_or_a_copy(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    assert!(spoken(cx).contains(OFFER));
    save(None, cx);
    assert!(!has_key(cx));
    save(Some("/home/ana/secret folder/one.guildcopy"), cx);
    assert!(has_key(cx));
    let page = spoken(cx);
    assert!(!page.contains(COPY_KEY), "a screen reader says the key");
    assert!(!page.contains("secret folder"), "the page shows a path");
    // Nobody can see this key again, so these do nothing.
    press_keys("escape", cx);
    cx.simulate_click(point(px(5.0), px(400.0)), Modifiers::default());
    assert!(has_key(cx));
    assert!(!spoken(cx).contains(NOT_COPIED));
    press("keep-key", cx);
    assert!(has_key(cx));
    assert!(spoken(cx).contains(NOT_COPIED));
    press("keep-key", cx);
    assert!(!has_key(cx));
    assert!(!spoken(cx).contains(OFFER));
    // The button is not there any more, and the keys of the app still work.
    press_keys("alt-3", cx);
    assert!(!spoken(cx).contains("Make a copy"));
}

#[gpui::test]
fn a_copied_key_needs_no_warning(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    save(Some("/one.guildcopy"), cx);
    press("copy", cx);
    assert_eq!(clipboard(cx).as_deref(), Some(COPY_KEY));
    press("keep-key", cx);
    assert!(!has_key(cx));
    // The keyboard counts too.
    cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
    let copies = shell.read_with(cx, |shell, _| shell.copies.clone());
    copies.update_in(cx, |copies, window, cx| copies.show(COPY_KEY, window, cx));
    go_to("Key of the copy", cx);
    press_keys("ctrl-a ctrl-c", cx);
    assert_eq!(clipboard(cx).as_deref(), Some(COPY_KEY));
    press("keep-key", cx);
    assert!(!has_key(cx));
}

#[gpui::test]
fn the_key_waits_on_every_page(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    save(Some("/one.guildcopy"), cx);
    shell.update(cx, |shell, cx| shell.open(View::History, cx));
    cx.run_until_parked();
    assert!(has_key(cx));
}

/// The same words on two pages would be one more thing to read on each visit.
#[gpui::test]
fn the_groups_offer_a_copy_only_while_there_are_no_studies(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("alt-2", cx);
    assert!(!spoken(cx).contains(OFFER));
    assert!(cx.debug_bounds("make-copy").is_none());
    change(cx, |overview| overview.studies.clear());
    assert!(spoken(cx).contains(OFFER));
    save(Some("/one.guildcopy"), cx);
    assert!(has_key(cx));
}

#[gpui::test]
fn only_an_installation_with_groups_offers_a_copy(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Empty, cx);
    press_keys("alt-2", cx);
    assert!(cx.debug_bounds("make-copy").is_none());
}

#[gpui::test]
fn a_real_copy_opens_only_with_its_key(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let town = runtime.block_on(Town::start(&folder.join(""))).unwrap();
    let copy = folder.join("one.guildcopy");
    let key = runtime.block_on(async {
        let first = Guild::new(Options {
            folder: folder.join("first"),
            key: KeyPlace::File,
            certificate: None,
        });
        let group = NewGroup {
            server: town.address.clone(),
            name: "Hoteles de la costa".to_owned(),
            organization: None,
            code: Some(CODE.to_owned()),
        };
        first.create_group(group).await.unwrap();
        let key = first.make_copy(&copy).await.unwrap();
        first.close().await;
        key
    });
    let other = folder.join("other.guildcopy");
    std::fs::write(&other, "This is a letter.").unwrap();
    let (engine, shell, cx) = open(&folder, cx);
    until(cx, |cx| {
        shell.read_with(cx, |shell, _| shell.forms.join.is_some())
    });
    press("open-restore", cx);
    let mut attempt = |path: &PathBuf, key: &str| {
        press("choose-copy", cx);
        cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
        cx.run_until_parked();
        press_keys("ctrl-a", cx);
        paste(key, cx);
        press_keys("enter", cx);
        let restore = shell.read_with(cx, |shell, _| shell.forms.restore.clone());
        until(cx, |cx| {
            let is_running = |form: &Entity<crate::copies::RestoreForm>| {
                form.read_with(cx, |form, _| form.is_running())
            };
            !restore.as_ref().is_some_and(is_running)
        });
        drop(restore);
        spoken(cx)
    };
    let page = attempt(&copy, &"0".repeat(64));
    assert!(page.contains("This key does not open the copy"), "{page}");
    let page = attempt(&copy, "a word");
    assert!(page.contains("This key does not open the copy"), "{page}");
    let page = attempt(&other, &key);
    let not_a_copy =
        crate::texts::faults::fault(guild_app::Language::En, &Fault::NotACopy).in_sight();
    assert!(page.contains(&*not_a_copy), "{page}");
    attempt(&copy, &key);
    until(cx, |cx| {
        shell.read_with(cx, |shell, cx| {
            let overview = shell.desk.read(cx).overview().ready();
            overview.is_some_and(|overview| overview.groups.len() == 1)
        })
    });
    engine.close();
}

#[gpui::test]
fn the_window_does_not_close_over_a_key_that_nobody_copied(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    change(cx, |overview| overview.studies.clear());
    press_keys("alt-2", cx);
    save(Some("/one.guildcopy"), cx);
    // No study needs this computer, so only the key keeps the window.
    assert!(!cx.simulate_close());
    frames(cx);
    assert!(has_key(cx));
    assert!(spoken(cx).contains(NOT_COPIED));
    // The second try is an answer to the warning, as the second press of the button is.
    cx.simulate_keystrokes("ctrl-w");
    assert!(cx.windows().is_empty());
}

#[gpui::test]
fn a_copied_key_lets_the_window_close(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    save(Some("/one.guildcopy"), cx);
    press("copy", cx);
    // A study needs this computer, so the window asks its usual question and not about the key.
    assert!(!cx.simulate_close());
    frames(cx);
    assert!(!spoken(cx).contains(NOT_COPIED));
    assert!(cx.debug_bounds("yes").is_some());
}

#[gpui::test]
fn the_answer_to_the_closing_question_does_not_lose_a_key(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    assert!(!cx.simulate_close());
    frames(cx);
    // The copy becomes ready while the question is open.
    let copies = shell.read_with(cx, |shell, _| shell.copies.clone());
    copies.update_in(cx, |copies, window, cx| copies.show(COPY_KEY, window, cx));
    cx.run_until_parked();
    frames(cx);
    press("no", cx);
    assert!(!cx.windows().is_empty());
    assert!(has_key(cx));
    assert!(spoken(cx).contains(NOT_COPIED));
}
