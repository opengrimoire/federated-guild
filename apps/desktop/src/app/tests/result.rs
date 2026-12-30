//! The result on the page of a study: which numbers stand where, and what stays hidden.

use std::path::PathBuf;

use gpui::MouseButton;
use guild_app::{Fault, Language, Preferences, ResultPage, ResultPart};

use super::findings::{answer, focused, inside, tree};
use super::*;
use crate::scenes::{DONE, RUNNING};
use crate::texts::{common, faults, file, result as words, study as study_words};

const EN: Language = Language::En;
const FOOD: &str = "Alimentos y bebidas, Gasto por cliente";
const CLOTHES: &str = "Ropa y accesorios, Gasto por cliente";

fn page_of(core: Example, cx: &mut TestAppContext) -> &mut VisualTestContext {
    let (shell, cx) = with_core(core, cx);
    shell.update(cx, |shell, cx| {
        shell.open(View::Study(Example::numbered(DONE)), cx);
    });
    cx.run_until_parked();
    cx
}

fn usual() -> Example {
    Example::new(Start::Usual, Preferences::default())
}

/// What a screen reader says in the result.
fn result(cx: &mut VisualTestContext) -> String {
    inside(&tree(cx), words::title(EN))
}

/// What the chart with the focus says about its period.
fn period(cx: &mut VisualTestContext) -> String {
    let tree = tree(cx);
    let focus = tree["gpui_focus"].as_str().unwrap_or_default();
    let node = &tree["nodes"][focus]["aria"];
    assert_eq!(node["role"], "Slider");
    node["value"].as_str().unwrap_or_default().to_owned()
}

/// A result with only these parts of the invented one.
fn only(keep: impl Fn(&ResultPart) -> bool) -> ResultPage {
    let mut page = usual().whole_result();
    page.parts.retain(keep);
    page.total = page.parts.len();
    page
}

fn is_own(part: &ResultPart) -> bool {
    part.lines.iter().any(|line| line.own.is_some())
}

/// Presses the button that saves, and answers the window of the system.
fn save(path: Option<&str>, cx: &mut VisualTestContext) {
    answer(common::save_table(EN), cx);
    assert!(cx.did_prompt_for_new_path());
    let path = path.map(PathBuf::from);
    cx.simulate_new_path_selection(|_| path);
    cx.run_until_parked();
}

#[gpui::test]
fn only_a_study_that_ended_shows_a_result(cx: &mut TestAppContext) {
    let (shell, cx) = with_core(usual(), cx);
    shell.update(cx, |shell, cx| {
        shell.open(View::Study(Example::numbered(RUNNING)), cx);
    });
    cx.run_until_parked();
    assert!(!spoken(cx).contains(common::save_table(EN)));
}

#[gpui::test]
fn the_numbers_of_the_person_come_first_beside_the_ones_of_the_group(cx: &mut TestAppContext) {
    let cx = page_of(usual(), cx);
    let said = result(cx);
    for text in [
        FOOD,
        words::you(EN),
        words::group(EN),
        words::difference(EN),
        &words::organizations(EN, 9),
        words::others(EN),
    ] {
        assert!(said.contains(text), "no {text} in {said}");
    }
    assert!(!said.contains(words::no_own(EN)));
}

#[gpui::test]
fn a_result_without_own_numbers_says_so(cx: &mut TestAppContext) {
    let page = only(|part| !is_own(part));
    let cx = page_of(usual().answering(vec![page]), cx);
    let said = result(cx);
    assert!(said.contains(words::no_own(EN)));
    // The rest is no rest when nothing comes before it.
    assert!(!said.contains(words::others(EN)));
    assert!(!said.contains(words::difference(EN)));
}

#[gpui::test]
fn a_hidden_number_says_only_that_there_are_too_few(cx: &mut TestAppContext) {
    let cx = page_of(usual(), cx);
    let hidden = words::hidden_parts(EN, 2);
    assert!(!result(cx).contains("Joyería"));
    answer(&hidden, cx);
    assert!(result(cx).contains("Joyería, Clientes"));
    answer(&format!("{CLOTHES}, {}", words::table(EN)), cx);
    let tree = tree(cx);
    let rows: Vec<_> = tree["nodes"].as_object().unwrap().values().collect();
    let too_few = rows.iter().filter(|node| {
        let aria = &node["aria"];
        aria["label"] == words::too_few(EN) || aria["value"] == words::too_few(EN)
    });
    assert_eq!(too_few.count(), 2);
    let months = words::too_few_in(EN, "January 2025 and February 2025");
    assert!(tree.to_string().contains(&months));
}

#[gpui::test]
fn the_arrow_keys_read_one_period_at_a_time(cx: &mut TestAppContext) {
    let cx = page_of(usual(), cx);
    go_to(FOOD, cx);
    let last = period(cx);
    assert!(last.contains("December 2025"), "{last}");
    press_keys("right", cx);
    assert_eq!(period(cx), last);
    press_keys("left", cx);
    assert!(period(cx).contains("November 2025"));
    press_keys("home", cx);
    assert!(period(cx).contains("January 2025"));
    for _ in 0..8 {
        press_keys("right", cx);
    }
    let closed = period(cx);
    assert!(closed.contains("September 2025"), "{closed}");
    assert!(closed.contains(words::no_own_here(EN)), "{closed}");
}

#[gpui::test]
fn the_pointer_shows_the_period_below_it(cx: &mut TestAppContext) {
    let page = only(|part| is_own(part) && part.part.field == "spend");
    let cx = page_of(usual().answering(vec![page]), cx);
    frames(cx);
    assert!(cx.debug_bounds("reading").is_none());
    let plot = cx.debug_bounds("plot").unwrap();
    let mut before = None;
    for part in [0.1, 0.9] {
        let at = gpui::point(plot.left() + plot.size.width * part, plot.center().y);
        cx.simulate_mouse_move(at, None::<MouseButton>, Modifiers::default());
        frames(cx);
        let card = cx.debug_bounds("reading").unwrap();
        // The numbers stand beside the pointer and inside the chart.
        assert!(!card.contains(&at) && card.left() >= plot.left() && card.right() <= plot.right());
        assert_ne!(before.replace(card), Some(card));
    }
    let away = gpui::point(plot.left(), plot.top() - px(60.0));
    cx.simulate_mouse_move(away, None::<MouseButton>, Modifiers::default());
    frames(cx);
    assert!(cx.debug_bounds("reading").is_none());
}

#[gpui::test]
fn the_rest_of_a_long_result_comes_on_request(cx: &mut TestAppContext) {
    let mut first = usual().whole_result();
    let rest = first.parts.split_off(3);
    let mut second = first.clone();
    second.parts = rest;
    let cx = page_of(usual().answering(vec![first, second]), cx);
    assert!(!result(cx).contains(CLOTHES));
    answer(study_words::more_parts(EN), cx);
    let said = result(cx);
    assert!(said.contains(CLOTHES));
    assert!(!said.contains(study_words::more_parts(EN)));
    // The title of the parts of others came with the first page, so it does not come again.
    assert_eq!(said.matches(words::others(EN)).count(), 1);
    // The keyboard goes on from the new parts, not from the top.
    press_keys("tab", cx);
    assert_eq!(focused(cx), CLOTHES);
}

#[gpui::test]
fn a_result_that_does_not_open_can_be_asked_again(cx: &mut TestAppContext) {
    let core = usual();
    core.refuse(Fault::Busy);
    let cx = page_of(core, cx);
    assert!(result(cx).contains(&*faults::fault(EN, &Fault::Busy).in_sight()));
    answer(common::try_again(EN), cx);
    let said = result(cx);
    assert!(said.contains(FOOD) && !said.contains(common::try_again(EN)));
}

#[gpui::test]
fn the_complete_result_goes_to_a_file(cx: &mut TestAppContext) {
    let cx = page_of(usual(), cx);
    save(None, cx);
    assert!(!spoken(cx).contains(common::saved(EN)));
    save(Some("/home/ana/secret folder/result.csv"), cx);
    let said = spoken(cx);
    assert!(said.contains(common::saved(EN)));
    assert!(!said.contains("secret folder"), "the page shows a path");
    cx.update(|_, cx| cx.global::<Work>().refuse(Fault::FileAccess));
    cx.executor().advance_clock(Duration::from_secs(10));
    cx.run_until_parked();
    save(Some("/home/ana/secret folder/result.csv"), cx);
    let said = spoken(cx);
    assert!(said.contains(&*faults::fault(EN, &Fault::FileAccess).in_sight()));
    assert!(!said.contains(common::saved(EN)));
    assert!(!said.contains(&*file::no_dialog(EN)));
}
