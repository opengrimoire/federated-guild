//! The list of the studies.

use guild_app::{GroupId, Language, Situation, StudyLine};
use guild_member::Membership;
use serde_json::Value;

use super::findings::{focused, tree};
use super::*;
use crate::texts::{groups, studies};

/// What a screen reader says for each line of a part of the list, in its order.
fn lines(tree: &Value, part: &str) -> Vec<String> {
    let nodes = tree["nodes"].as_object().unwrap();
    let is_part = |node: &&Value| node["aria"]["role"] == "List" && node["aria"]["label"] == part;
    let Some(list) = nodes.values().find(is_part) else {
        return Vec::new();
    };
    let children = |node: &Value| {
        let children = node["children"].as_array().into_iter().flatten();
        let children = children.map(|child| nodes[child.as_str().unwrap()].clone());
        children.collect::<Vec<Value>>()
    };
    let lines = children(list).into_iter().flat_map(|line| children(&line));
    let lines = lines.filter(|line| line["aria"]["role"] == "Button");
    lines
        .filter_map(|line| Some(line["aria"]["label"].as_str()?.to_owned()))
        .collect()
}

/// The names of the studies of a part.
fn names(tree: &Value, part: &str) -> Vec<String> {
    let lines = lines(tree, part).into_iter();
    lines
        .filter_map(|line| Some(line.lines().next()?.to_owned()))
        .collect()
}

/// Everything that the line of a study says.
fn line(name: &str, cx: &mut VisualTestContext) -> String {
    let tree = tree(cx);
    let parts = ["Your decision", "In progress", "Ended"];
    let mut lines = parts.into_iter().flat_map(|part| lines(&tree, part));
    let line = lines.find(|line| line.lines().next() == Some(name));
    line.unwrap_or_else(|| panic!("no study {name}: {tree}"))
}

#[gpui::test]
fn the_studies_that_need_a_decision_come_first_and_the_ended_ones_last(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    let tree = tree(cx);
    assert_eq!(
        names(&tree, "Your decision"),
        ["¿Cuánto gasta en promedio cada cliente, por mes y tipo de tienda?"]
    );
    assert_eq!(
        names(&tree, "In progress"),
        [
            "Ventas por hora de apertura",
            "Rotación del personal en 2025",
            "Visitantes por origen"
        ]
    );
    assert_eq!(
        names(&tree, "Ended"),
        [
            "Ventas mensuales de 2025",
            "Ventas mensuales sin temporada alta",
            "Costo de la renta por metro cuadrado",
            "Horas de trabajo por semana"
        ]
    );
}

#[gpui::test]
fn a_line_says_the_months_the_group_and_the_state(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    let decision = line(
        "¿Cuánto gasta en promedio cada cliente, por mes y tipo de tienda?",
        cx,
    );
    let mut said = decision.lines().skip(1);
    assert_eq!(said.next(), Some("2025"));
    assert_eq!(said.next(), Some("Comercios del centro histórico"));
    assert_eq!(said.next(), Some("3 days to decide"));
    assert_eq!(said.next(), None);
    let other_group = line("Visitantes por origen", cx);
    assert!(other_group.contains("Red de oficinas de turismo"));
    assert!(other_group.contains("4 of 6 ready"));
    let failed = line("Costo de la renta por metro cuadrado", cx);
    assert!(failed.ends_with("\nNo result"));
}

#[gpui::test]
fn a_line_says_that_its_server_does_not_answer(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    let name = "Ventas por hora de apertura";
    assert_eq!(line(name, cx).lines().count(), 4);
    change(cx, |overview| {
        let mut study = overview.studies.iter_mut();
        let study = study.find(|study| study.title == name).unwrap();
        study.fault = Some(Fault::Unreachable);
    });
    let trouble = crate::texts::faults::trouble(Language::En, &Fault::Unreachable).in_sight();
    assert!(line(name, cx).ends_with(&*trouble));
}

#[gpui::test]
fn the_whole_line_opens_the_study_with_the_keyboard_and_with_the_pointer(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    let name = "Ventas mensuales de 2025";
    let study = shell.read_with(cx, |shell, cx| {
        let overview = shell.desk.read(cx).overview().ready().unwrap();
        let study = overview
            .studies
            .iter()
            .position(|study| study.title == name);
        (study.unwrap(), overview.studies[study.unwrap()].id)
    });
    let said = line(name, cx);
    go_to(&said, cx);
    press_keys("enter", cx);
    assert_eq!(view_of(&shell, cx), View::Study(study.1));
    press_keys("alt-left", cx);
    assert_eq!(view_of(&shell, cx), View::Studies);
    let place = cx.debug_bounds(Box::leak(format!("study-{}", study.0).into_boxed_str()));
    cx.simulate_click(place.unwrap().center(), Modifiers::default());
    assert_eq!(view_of(&shell, cx), View::Study(study.1));
}

#[gpui::test]
fn a_study_moves_to_the_ended_ones_when_it_has_its_result(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    let name = "Ventas por hora de apertura";
    change(cx, |overview| {
        let mut study = overview.studies.iter_mut();
        let study = study.find(|study| study.title == name).unwrap();
        (study.situation, study.participants) = (Situation::Done, Some(21));
    });
    let tree = tree(cx);
    assert!(!names(&tree, "In progress").contains(&name.to_owned()));
    assert!(names(&tree, "Ended").contains(&name.to_owned()));
    assert!(line(name, cx).ends_with("\nResult"));
}

#[gpui::test]
fn a_part_without_studies_has_no_name(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    change(cx, |overview| {
        let is_decided = |study: &StudyLine| study.situation != Situation::Proposed;
        overview.studies.retain(is_decided);
    });
    let page = spoken(cx);
    assert!(!page.contains("Your decision"), "{page}");
    assert!(page.contains("In progress"));
}

/// Changes the studies that ended to this many, each one a day older than the one before.
fn ended(count: usize, cx: &mut VisualTestContext) {
    change(cx, |overview| {
        let is_done = |study: &StudyLine| study.situation == Situation::Done;
        let done = overview.studies.iter().find(|study| is_done(study));
        let done = done.unwrap().clone();
        let day = 24 * 60 * 60;
        // The oldest one comes first here, and last on the page.
        overview.studies = (0..count)
            .rev()
            .map(|number| StudyLine {
                id: [u8::try_from(number).unwrap() + 100; 32].into(),
                title: format!("Study {number}"),
                deadline: done.deadline - day * i64::try_from(number).unwrap(),
                ..done.clone()
            })
            .collect();
    });
}

#[gpui::test]
fn only_the_latest_studies_that_ended_are_in_sight(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    let numbered = |numbers: std::ops::Range<usize>| {
        let names = numbers.map(|number| format!("Study {number}"));
        names.collect::<Vec<String>>()
    };
    ended(5, cx);
    assert_eq!(names(&tree(cx), "Ended"), numbered(0..5));
    assert!(cx.debug_bounds("all-ended").is_none());
    ended(7, cx);
    assert_eq!(names(&tree(cx), "Ended"), numbered(0..5));
    go_to("Show all 7", cx);
    press_keys("enter", cx);
    assert_eq!(names(&tree(cx), "Ended"), numbered(0..7));
    assert!(cx.debug_bounds("all-ended").is_none());
    // The keyboard goes on from the first study that came.
    press_keys("tab", cx);
    let said = focused(cx);
    assert!(said.starts_with("Study 5"), "{said}");
    // The way back from a study leads to the same list.
    press_keys("enter", cx);
    press("back", cx);
    assert_eq!(names(&tree(cx), "Ended"), numbered(0..7));
}

/// The group that the person of the example administers.
fn own_group(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> GroupId {
    shell.read_with(cx, |shell, cx| {
        let overview = shell.desk.read(cx).overview().ready().unwrap();
        let own = overview.groups.iter().find(|group| group.is_administrator);
        own.unwrap().id
    })
}

#[gpui::test]
fn an_administrator_proposes_from_the_head_of_the_list(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    let group = own_group(&shell, cx);
    go_to("Propose a study", cx);
    press_keys("enter", cx);
    let propose = View::Propose {
        group,
        template: None,
    };
    assert_eq!(view_of(&shell, cx), propose);
    press_keys("alt-left", cx);
    // With two groups the person chooses one first.
    change(cx, |overview| overview.groups[0].is_administrator = true);
    press("propose", cx);
    assert_eq!(view_of(&shell, cx), View::Groups);
    press_keys("alt-left", cx);
    change(cx, |overview| {
        overview.groups.retain(|group| !group.is_administrator);
    });
    assert!(cx.debug_bounds("propose").is_none());
}

#[gpui::test]
fn without_studies_an_administrator_with_a_large_group_can_propose_one(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    change(cx, |overview| overview.studies.clear());
    let page = spoken(cx);
    assert!(
        page.contains(studies::ready_for_first(Language::En)),
        "{page}"
    );
    // The one button is not in the head too.
    assert_eq!(page.matches("Propose a study").count(), 1, "{page}");
    go_to("Propose a study", cx);
    press_keys("enter", cx);
    let propose = View::Propose {
        group: own_group(&shell, cx),
        template: None,
    };
    assert_eq!(view_of(&shell, cx), propose);
}

#[gpui::test]
fn without_studies_an_administrator_with_a_small_group_goes_to_its_invitations(
    cx: &mut TestAppContext,
) {
    let (shell, cx) = example(Start::Usual, cx);
    change(cx, |overview| {
        overview.studies.clear();
        overview.groups[1].members.truncate(4);
    });
    let page = spoken(cx);
    assert!(
        page.contains(&studies::invite_to(
            Language::En,
            "Red de oficinas de turismo",
            5
        )),
        "{page}"
    );
    assert!(!page.contains("Propose a study"), "{page}");
    go_to("Open the group", cx);
    press_keys("enter", cx);
    assert_eq!(view_of(&shell, cx), View::Groups);
    assert_eq!(focused(cx), groups::organization_name(Language::En));
}

#[gpui::test]
fn without_studies_a_member_reads_who_proposes_one(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    change(cx, |overview| {
        overview.studies.clear();
        overview.groups.retain(|group| !group.is_administrator);
    });
    let page = spoken(cx);
    let none = studies::none(Language::En, "Comercios del centro histórico");
    assert!(page.contains(&none), "{page}");
    assert!(!page.contains("Propose a study"), "{page}");
}

#[gpui::test]
fn without_studies_an_organization_that_waits_reads_that_it_waits(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    change(cx, |overview| {
        overview.studies.clear();
        overview.groups.retain(|group| !group.is_administrator);
        overview.groups[0].membership = Membership::Waiting;
    });
    let page = spoken(cx);
    let waits = groups::waiting(Language::En, "Comercios del centro histórico");
    assert!(page.contains(&waits), "{page}");
    assert!(!page.contains("appear here"), "{page}");
}
