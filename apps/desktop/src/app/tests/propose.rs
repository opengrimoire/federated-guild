//! A study that the administrator writes and proposes.

use std::time::Duration;

use guild_app::{Fault, GroupId, Language, Situation, Template};
use guild_study::PeriodUnit;
use serde_json::Value;

use super::findings::{answer, focused, inside, tree};
use super::*;
use crate::propose::ProposePage;
use crate::texts::propose as texts;

const PROPOSE: &str = "Propose to the group";
const EMPTY: &str = "Write something here.";
/// More than the pause before the core looks at the study.
const SOON: Duration = Duration::from_millis(400);

fn administered() -> GroupId {
    let mut groups = Example::groups().into_iter();
    groups.find(|group| group.is_administrator).unwrap().id
}

/// The window with the form of a template.
fn form(
    template: Template,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, Entity<ProposePage>, &mut VisualTestContext) {
    let (shell, cx) = example(Start::Usual, cx);
    let page = open(template, &shell, cx);
    (shell, page, cx)
}

fn open(
    template: Template,
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> Entity<ProposePage> {
    let group = administered();
    shell.update(cx, |shell, cx| {
        let template = Some(template);
        shell.open(View::Propose { group, template }, cx);
    });
    cx.run_until_parked();
    let page = shell.read_with(cx, |shell, cx| shell.proposal(group, template, cx));
    page.expect("the page has the form")
}

/// Waits until the core looked at the last change.
fn wait(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(SOON);
    cx.run_until_parked();
}

/// What a control says about its problem.
fn description(name: &str, cx: &mut VisualTestContext) -> String {
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().unwrap();
    let is_control =
        |node: &&Value| node["aria"]["label"] == name && node["aria"]["role"] != "Label";
    let mut controls = nodes.values().filter(is_control);
    let said = controls.find_map(|node| node["aria"]["description"].as_str());
    said.unwrap_or_default().to_owned()
}

/// Writes the options, which no template has.
fn write_options(text: &str, cx: &mut VisualTestContext) {
    go_to("Options", cx);
    press_keys("ctrl-a", cx);
    paste(text, cx);
    wait(cx);
}

#[gpui::test]
fn a_template_opens_the_form_with_its_texts(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    let group = administered();
    shell.update(cx, |shell, cx| {
        let template = None;
        shell.open(View::Propose { group, template }, cx);
    });
    let start = texts::start(Language::En, Template::Income).unwrap();
    let line = format!("Income of each day\n{}", start.title);
    answer(&line, cx);
    cx.run_until_parked();
    let template = Some(Template::Income);
    assert_eq!(view_of(&shell, cx), View::Propose { group, template });
    let page = spoken(cx);
    for text in [start.title, start.purpose, start.label, start.category] {
        assert!(page.contains(text), "no {text}");
    }
    // Back leads to the list again.
    press_keys("alt-left", cx);
    let template = None;
    assert_eq!(view_of(&shell, cx), View::Propose { group, template });
}

#[gpui::test]
fn the_page_says_what_leaves_and_what_everybody_gets(cx: &mut TestAppContext) {
    let (_, _, cx) = form(Template::Income, cx);
    write_options("Food\nClothes", cx);
    let said = inside(&tree(cx), "What leaves and what comes back");
    for text in [
        "Each organization sends, protected",
        "If it has enough data",
        "How many days it has",
        "Its average, and the square of that average",
        "Everybody gets",
        "The average of the organizations",
        "How different the organizations are",
        "How many organizations there are",
        // Twelve months with two options.
        "This for each month, option and number: 24 parts.",
        "A part with fewer than 5 organizations stays hidden.",
        "With 5 organizations, many parts of the result can stay hidden.",
    ] {
        assert!(said.contains(text), "no {text} in {said}");
    }
}

#[gpui::test]
fn an_empty_field_is_a_problem_only_after_a_try_and_gets_the_focus(cx: &mut TestAppContext) {
    let (shell, _, cx) = form(Template::Own, cx);
    wait(cx);
    assert!(!spoken(cx).contains(EMPTY));
    answer(PROPOSE, cx);
    cx.run_until_parked();
    assert_eq!(focused(cx), "Question");
    assert_eq!(description("Question", cx), EMPTY);
    // Nothing went to the group.
    assert!(matches!(view_of(&shell, cx), View::Propose { .. }));
    paste("How many visitors come?", cx);
    wait(cx);
    assert_eq!(description("Question", cx), "");
}

#[gpui::test]
fn a_problem_stands_under_its_field_while_the_person_writes(cx: &mut TestAppContext) {
    let (_, _, cx) = form(Template::Income, cx);
    go_to("Highest accepted", cx);
    press_keys("ctrl-a", cx);
    paste("-5", cx);
    cx.run_until_parked();
    // The core waits until the person stops.
    assert_eq!(description("Highest accepted", cx), "");
    wait(cx);
    let problem = "The highest number needs to be larger than the lowest one.";
    assert_eq!(description("Highest accepted", cx), problem);
    // A text that is no number needs no answer of the core.
    press_keys("ctrl-a", cx);
    paste("many", cx);
    cx.run_until_parked();
    assert_eq!(description("Highest accepted", cx), "Write a whole number.");
}

#[gpui::test]
fn only_the_last_change_gets_an_answer(cx: &mut TestAppContext) {
    let (_, _, cx) = form(Template::Income, cx);
    go_to("Highest accepted", cx);
    press_keys("ctrl-a", cx);
    paste("-5", cx);
    cx.executor().advance_clock(SOON / 2);
    press_keys("ctrl-a", cx);
    paste("9000", cx);
    // Now the first check would come.
    cx.executor().advance_clock(SOON / 2);
    cx.run_until_parked();
    assert_eq!(description("Highest accepted", cx), "");
    wait(cx);
    assert_eq!(description("Highest accepted", cx), "");
}

#[gpui::test]
fn the_length_of_the_periods_changes_the_first_and_the_last_one(cx: &mut TestAppContext) {
    let (_, page, cx) = form(Template::Income, cx);
    wait(cx);
    let time = |cx: &VisualTestContext| page.read_with(cx, |page, _| page.fields().unwrap().time);
    let months = time(cx);
    assert_eq!(months.unit(), PeriodUnit::Month);
    go_to("Compare each", cx);
    press_keys("right", cx);
    cx.run_until_parked();
    wait(cx);
    let quarters = time(cx);
    assert_eq!(quarters.unit(), PeriodUnit::Quarter);
    assert!(quarters.first <= quarters.last);
    assert_eq!(description("Until", cx), "", "a quarter that has ended");
}

#[gpui::test]
fn a_study_can_have_more_numbers_and_categories(cx: &mut TestAppContext) {
    let (_, page, cx) = form(Template::Income, cx);
    let parts = |cx: &VisualTestContext| {
        page.read_with(cx, |page, _| {
            let fields = page.fields().unwrap();
            (fields.measures.len(), fields.segments.len())
        })
    };
    assert_eq!(parts(cx), (1, 1));
    answer("Add a number", cx);
    assert_eq!(focused(cx), "Name", "the name of the new number");
    paste("Customers", cx);
    assert_eq!(parts(cx), (2, 1));
    let tree = tree(cx);
    assert!(inside(&tree, "Income of the day").contains("Remove Income of the day"));
    assert!(inside(&tree, "Customers").contains("Remove Customers"));
    // The first one goes away, and the second one keeps its text.
    answer("Remove Income of the day", cx);
    assert_eq!(parts(cx), (1, 1));
    assert_eq!(focused(cx), "Add a number");
    assert!(spoken(cx).contains("Customers"));
    for more in 2..=3 {
        answer("Add a category", cx);
        assert_eq!(parts(cx), (1, more));
    }
    assert!(!spoken(cx).contains("Add a category"), "three at most");
    answer("Remove Sector", cx);
    assert_eq!(focused(cx), "Add a category");
}

#[gpui::test]
fn a_study_goes_to_the_group_and_its_page_opens(cx: &mut TestAppContext) {
    let (shell, _, cx) = form(Template::Income, cx);
    write_options("Food\nClothes", cx);
    answer(PROPOSE, cx);
    cx.run_until_parked();
    let View::Study(study) = view_of(&shell, cx) else {
        panic!("{:?}: {}", view_of(&shell, cx), spoken(cx));
    };
    let line = shell.read_with(cx, |shell, cx| {
        let desk = shell.desk.read(cx);
        desk.study(&study).cloned()
    });
    let line = line.expect("the list has the study");
    assert_eq!(line.title, "How much do we sell on a normal day?");
    assert_eq!(line.situation, Situation::Open);
    // The form is done, so the same template begins again.
    let group = administered();
    let form = shell.read_with(cx, |shell, cx| shell.proposal(group, Template::Income, cx));
    assert!(form.is_none());
    press_keys("alt-left", cx);
    assert!(!matches!(view_of(&shell, cx), View::Propose { .. }));
}

#[gpui::test]
fn the_form_keeps_its_texts_while_the_person_looks_at_another_place(cx: &mut TestAppContext) {
    let (shell, page, cx) = form(Template::Income, cx);
    write_options("Food\nClothes", cx);
    press_keys("alt-2", cx);
    assert_eq!(view_of(&shell, cx), View::Groups);
    let again = open(Template::Income, &shell, cx);
    assert_eq!(again, page);
    assert!(spoken(cx).contains("Clothes"));
    // Another template has its own form.
    let other = open(Template::Spend, &shell, cx);
    assert_ne!(other, page);
}

#[gpui::test]
fn a_person_who_does_not_administer_the_group_sees_why_there_is_no_form(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    let mut groups = Example::groups().into_iter();
    let group = groups.find(|group| !group.is_administrator).unwrap().id;
    let template = Some(Template::Income);
    shell.update(cx, |shell, cx| {
        shell.open(View::Propose { group, template }, cx);
    });
    cx.run_until_parked();
    let why = crate::texts::faults::fault(Language::En, &Fault::NotAdministrator).in_sight();
    assert!(spoken(cx).contains(&*why));
}
