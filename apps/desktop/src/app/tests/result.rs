//! The result on the page of a study: which numbers stand where, and what stays hidden.

use std::path::PathBuf;

use gpui::MouseButton;
use guild_app::{Fault, Language, Preferences, ResultPage, ResultPart};

use super::findings::{answer, focused, inside, tree};
use super::*;
use crate::scenes::{DONE, RUNNING};
use crate::texts::{common, faults, file, result as words, studies, study as study_words};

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
    inside(&tree(cx), &studies::done(EN, 21))
}

/// The names of what has this role.
fn names_of(role: &str, cx: &mut VisualTestContext) -> Vec<String> {
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().unwrap().values();
    let nodes = nodes.filter(|node| node["aria"]["role"] == role);
    nodes
        .filter_map(|node| Some(node["aria"]["label"].as_str()?.to_owned()))
        .collect()
}

/// What a screen reader says for the line of a part in the table of the result.
fn row(part: &str, cx: &mut VisualTestContext) -> String {
    let start = format!("{part}. ");
    let rows = names_of("Button", cx);
    let found = rows.into_iter().find(|name| name.starts_with(&start));
    found.unwrap_or_else(|| panic!("no line of {part}"))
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
    let food = row(FOOD, cx);
    for text in [
        words::you(EN),
        words::group(EN),
        words::difference(EN),
        &words::organizations(EN, 9),
    ] {
        assert!(food.contains(text), "no {text} in {food}");
    }
    let clothes = row(CLOTHES, cx);
    assert!(clothes.contains(words::group(EN)), "{clothes}");
    assert!(!clothes.contains(words::you(EN)), "{clothes}");
    let said = result(cx);
    let place = |text: &str| said.find(text).unwrap();
    assert!(place(&food) < place(words::others(EN)));
    assert!(place(words::others(EN)) < place(&clothes));
    assert!(!said.contains(words::no_own(EN)));
    // The page starts with the chart of the first part with an own number, and with no other one.
    assert_eq!(names_of("Slider", cx), [FOOD]);
}

#[gpui::test]
fn the_table_chooses_the_part_of_the_one_chart(cx: &mut TestAppContext) {
    let cx = page_of(usual(), cx);
    cx.simulate_resize(size(px(1280.0), px(700.0)));
    frames(cx);
    let bottom = |cx: &mut VisualTestContext| {
        let part = cx.debug_bounds("chosen-part").unwrap();
        part.bottom()
    };
    assert!(bottom(cx) > px(700.0));
    let clothes = row(CLOTHES, cx);
    answer(&clothes, cx);
    frames(cx);
    assert_eq!(names_of("Slider", cx), [CLOTHES]);
    // The chart that the person asked for is in sight, and the keyboard stays in the table.
    assert!(bottom(cx) <= px(700.0));
    assert_eq!(focused(cx), clothes);
    // The arrow keys go on from there, and start again after the end.
    press_keys("up", cx);
    let above = focused(cx);
    assert_ne!(above, clothes);
    let chart = names_of("Slider", cx);
    assert!(above.starts_with(&format!("{}. ", chart[0])), "{above}");
    press_keys("down down down", cx);
    let first = row(FOOD, cx);
    for _ in 0..6 {
        if focused(cx) == first {
            break;
        }
        press_keys("down", cx);
    }
    assert_eq!(focused(cx), first);
    assert_eq!(names_of("Slider", cx), [FOOD]);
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
    let too_few = |cx: &mut VisualTestContext| {
        let said = result(cx);
        said.lines()
            .filter(|line| *line == words::too_few(EN))
            .count()
    };
    // The two parts without any number are lines of the table.
    assert!(result(cx).contains("Joyería, Clientes"));
    assert_eq!(too_few(cx), 2);
    let clothes = row(CLOTHES, cx);
    answer(&clothes, cx);
    let months = words::too_few_in(EN, "January 2025 and February 2025");
    assert!(result(cx).contains(&months));
    // The same two months are in the table of the part.
    press("value-1", cx);
    cx.run_until_parked();
    assert!(names_of("Slider", cx).is_empty());
    assert_eq!(too_few(cx), 4);
    assert!(result(cx).contains(&months));
}

#[gpui::test]
fn many_hidden_parts_wait_behind_one_line(cx: &mut TestAppContext) {
    let mut page = usual().whole_result();
    page.hidden = page.hidden.iter().cycle().take(5).cloned().collect();
    let cx = page_of(usual().answering(vec![page]), cx);
    assert!(!result(cx).contains("Joyería"));
    answer(&words::hidden_parts(EN, 5), cx);
    assert!(result(cx).contains("Joyería, Clientes"));
}

#[gpui::test]
fn a_narrow_window_has_the_numbers_of_a_part_below_its_name(cx: &mut TestAppContext) {
    let cx = page_of(usual(), cx);
    let height = |cx: &mut VisualTestContext| {
        frames(cx);
        cx.debug_bounds("result-part-0").unwrap().size.height
    };
    let wide = height(cx);
    let said = row(FOOD, cx);
    cx.simulate_resize(size(px(480.0), px(800.0)));
    assert!(height(cx) > wide);
    // A screen reader says the same in every window.
    assert_eq!(row(FOOD, cx), said);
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
    // The keyboard goes on from the new parts, not from the top, and the chart is the one of the first new part.
    let chart = names_of("Slider", cx);
    let first = focused(cx);
    assert!(first.starts_with(&format!("{}. ", chart[0])), "{first}");
    assert_ne!(chart, [FOOD]);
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
    assert!(!said.contains(file::no_dialog(EN)));
}
