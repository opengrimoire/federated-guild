//! Folders that the old app wrote open in the new one.
//!
//! The code of the old app writes the folders outside of this repository, because a database is never committed. These tests need the place of the folders, so they run only when somebody asks for them.

use std::path::{Path, PathBuf};

use guild_app::{Language, Theme};

use super::path::{find, names, use_button, wait, wait_for};
use super::*;
use crate::texts::{file, result, studies, study};

/// The folders of the old app: `open`, `approved`, `done` and `again`, and the table `file.csv` of the person.
const PLACE: &str = "GUILD_OLD_DATA";
/// Where the folder goes after the new app used it, so that the old code can open it again.
const USED: &str = "GUILD_USED_DATA";
/// The old app saved this language, so the texts of the page prove that the setting arrived.
const ES: Language = Language::Es;
/// No server answers, so the app only reads its own data.
const LIMIT: Duration = Duration::from_secs(60);
/// The question of the offices, which the old code asked.
const QUESTION: &str = "How long does each procedure take?";

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn place() -> PathBuf {
    let place = std::env::var(PLACE).expect("the place of the folders of the old app");
    PathBuf::from(place)
}

/// The window of the new app on a copy of a folder of the old one, so that the test changes nothing there.
fn old<'a>(
    name: &str,
    folder: &Folder,
    cx: &'a mut TestAppContext,
) -> (Engine, &'a mut VisualTestContext) {
    copy(&place().join(name), &folder.join("data"));
    let engine = folder.engine();
    let saved = engine.work().preferences();
    assert_eq!((saved.language, saved.theme), (Some(ES), Theme::Dark));
    let (_, cx) = window(&engine, cx);
    cx.simulate_resize(size(px(1280.0), px(800.0)));
    (engine, cx)
}

/// Opens the study of the question whose line says this.
fn open_study(state: &str, cx: &mut VisualTestContext) {
    let is_it = |name: &str| name.starts_with(QUESTION) && name.contains(state);
    let name = find(Some("Button"), LIMIT, cx, state, is_it);
    use_button(&name, LIMIT, cx);
}

#[gpui::test]
#[ignore = "it needs folders that the code of the old app wrote"]
fn a_study_that_waited_for_the_decision_in_the_old_app_still_waits(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (engine, cx) = old("open", &folder, cx);
    use_button(QUESTION, LIMIT, cx);
    wait_for(file::open(ES), LIMIT, cx);
    wait_for("Municipality 19", LIMIT, cx);
    wait_for("Your municipality", LIMIT, cx);
    engine.close();
}

#[gpui::test]
#[ignore = "it needs folders that the code of the old app wrote"]
fn a_study_that_the_old_app_approved_is_still_approved(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (engine, cx) = old("approved", &folder, cx);
    use_button(QUESTION, LIMIT, cx);
    wait_for(studies::approved_unknown(ES), LIMIT, cx);
    assert!(!names(Some("Button"), cx).contains(&study::approve(ES).to_owned()));
    engine.close();
}

#[gpui::test]
#[ignore = "it needs folders that the code of the old app wrote"]
fn a_folder_of_the_old_app_opens_with_its_group_result_record_and_file_connection(
    cx: &mut TestAppContext,
) {
    let folder = Folder::new();
    let (engine, cx) = old("again", &folder, cx);
    press_keys("alt-2", cx);
    wait_for("Municipal offices", LIMIT, cx);
    wait_for("Municipality 20", LIMIT, cx);

    press_keys("alt-1", cx);
    open_study("Resultado", cx);
    wait_for(result::title(ES), LIMIT, cx);
    let part = "Business permit";
    find(Some("Slider"), LIMIT, cx, part, |name| {
        name.starts_with(part)
    });

    press_keys("alt-3", cx);
    wait_for(QUESTION, LIMIT, cx);
    wait_for("Municipal offices", LIMIT, cx);

    // The old app kept how the table fits these numbers, so the app asks nothing about the columns now. Equal rows are a question about each file.
    press_keys("alt-1", cx);
    open_study("decidir", cx);
    use_button(file::open(ES), LIMIT, cx);
    assert!(cx.did_prompt_for_paths());
    let table = folder.join("file.csv");
    std::fs::copy(place().join("file.csv"), &table).unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![table]));
    wait_for(file::next(ES), LIMIT, cx);
    let open = names(Some("Button"), cx);
    assert!(!open.contains(&file::confirm(ES).to_owned()), "{open:?}");
    use_button(file::keep(ES), LIMIT, cx);
    wait(LIMIT, cx, |cx| {
        !names(Some("Button"), cx).contains(&file::keep(ES).to_owned())
    });
    use_button(file::next(ES), LIMIT, cx);
    wait_for(study::approve(ES), LIMIT, cx);

    // The new app writes a setting that the old one does not know.
    let usual = engine.work().preferences().zoom;
    press_keys("ctrl-=", cx);
    wait(LIMIT, cx, |cx| {
        cx.update(|_, cx| cx.global::<Work>().preferences().zoom != usual)
    });
    engine.close();
    if let Ok(used) = std::env::var(USED) {
        copy(&folder.join("data"), Path::new(&used));
    }
}
