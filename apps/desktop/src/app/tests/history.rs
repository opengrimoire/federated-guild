//! The history: which studies stand there, and what the record of one says.

use std::path::PathBuf;

use guild_app::{Fault, Language, Preferences};
use guild_member::SentSum;
use guild_protocol::{Attempt, Sum};

use super::findings::{answer, inside, tree};
use super::*;
use crate::scenes::{DONE, WAITING};
use crate::texts::{common, faults, history as words, study as study_words};

const EN: Language = Language::En;

fn usual() -> Example {
    Example::new(Start::Usual, Preferences::default())
}

/// The record of the invented study with this number.
fn record(core: Example, number: u8, cx: &mut TestAppContext) -> &mut VisualTestContext {
    let (shell, cx) = with_core(core, cx);
    shell.update(cx, |shell, cx| {
        shell.open(View::Record(Example::numbered(number)), cx);
    });
    cx.run_until_parked();
    cx
}

fn left(cx: &mut VisualTestContext) -> String {
    inside(&tree(cx), words::left_title(EN))
}

/// The lines of the list, as a screen reader says them.
fn lines(cx: &mut VisualTestContext) -> Vec<String> {
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().unwrap();
    let list = nodes.values().find(|node| {
        node["aria"]["role"] == "List" && node["aria"]["label"] == common::history(EN)
    });
    let line = |id: &serde_json::Value| {
        let button = &nodes[id.as_str().unwrap()]["children"][0];
        let name = &nodes[button.as_str().unwrap()]["aria"]["label"];
        name.as_str().unwrap().to_owned()
    };
    let list = list.map(|list| list["children"].as_array().unwrap());
    list.into_iter().flatten().map(line).collect()
}

#[gpui::test]
fn the_history_has_the_studies_that_got_numbers_from_the_last_one(cx: &mut TestAppContext) {
    let (shell, cx) = with_core(usual(), cx);
    press_keys("alt-3", cx);
    let mut sent = Example::studies();
    sent.retain(|study| study.sent.is_some());
    sent.sort_by_key(|study| std::cmp::Reverse(study.sent));
    let said = lines(cx);
    assert!(sent.len() > 1 && said.len() == sent.len());
    for (study, line) in sent.iter().zip(&said) {
        assert!(line.starts_with(&study.title), "{line}");
        assert!(line.contains("Your protected numbers left on "), "{line}");
    }
    let first = sent[0].id;
    answer(&said[0], cx);
    assert_eq!(view_of(&shell, cx), View::Record(first));
}

#[gpui::test]
fn a_history_without_numbers_says_so(cx: &mut TestAppContext) {
    let (_, cx) = with_core(usual(), cx);
    change(cx, |overview| {
        for study in &mut overview.studies {
            study.sent = None;
        }
    });
    press_keys("alt-3", cx);
    assert!(lines(cx).is_empty());
    assert!(spoken(cx).contains(words::none(EN)));
}

#[gpui::test]
fn a_record_says_what_left_and_who_sees_it(cx: &mut TestAppContext) {
    let cx = record(usual(), DONE, cx);
    let said = left(cx);
    for text in [
        words::counts(EN),
        words::values(EN),
        words::protected_line(EN),
        study_words::column_sum(EN),
    ] {
        assert!(said.contains(text), "no {text} in {said}");
    }
    // The mark beside the line has the whole text, also for a screen reader.
    let whole = words::protected(EN).words().replace('\n', " ");
    let nodes = tree(cx)["nodes"].clone();
    let mut nodes = nodes.as_object().unwrap().values();
    assert!(nodes.any(|node| node["aria"]["description"].as_str() == Some(&whole)));
    let page = spoken(cx);
    let id = Example::numbered(DONE).to_string();
    for text in [
        "Left on ",
        words::approved(EN),
        &id,
        study_words::sees(EN),
        study_words::exposed(EN),
        study_words::people(EN),
    ] {
        assert!(page.contains(text), "no {text}");
    }
}

#[gpui::test]
fn the_identifier_of_a_record_goes_to_the_clipboard(cx: &mut TestAppContext) {
    let cx = record(usual(), DONE, cx);
    answer(common::copy(EN), cx);
    let copied = cx.update(|_, cx| cx.read_from_clipboard()?.text());
    assert_eq!(copied, Some(Example::numbered(DONE).to_string()));
}

#[gpui::test]
fn a_second_attempt_has_its_own_line(cx: &mut TestAppContext) {
    let sum = |sum, attempt, moment| SentSum {
        sum,
        attempt,
        moment,
        count: 36,
    };
    let sums = vec![
        sum(Sum::Counts, Attempt::First, 1_790_000_000),
        sum(Sum::Counts, Attempt::Second, 1_790_000_060),
    ];
    let cx = record(usual().having_sent(sums), DONE, cx);
    let said = left(cx);
    assert!(said.contains(&words::again(EN, words::counts(EN))));
    assert!(!said.contains(words::values(EN)));
    // Only counts left, so no table shows a sum.
    assert!(!said.contains(study_words::column_sum(EN)));
    assert!(said.contains(study_words::only_counted(EN)), "{said}");
}

#[gpui::test]
fn a_study_that_got_nothing_has_an_empty_record(cx: &mut TestAppContext) {
    let cx = record(usual(), WAITING, cx);
    let said = left(cx);
    assert!(said.contains(words::none(EN)));
    assert!(!said.contains(common::save_table(EN)));
}

#[gpui::test]
fn the_record_and_the_study_lead_to_each_other(cx: &mut TestAppContext) {
    let (shell, cx) = with_core(usual(), cx);
    let study = Example::numbered(DONE);
    shell.update(cx, |shell, cx| shell.open(View::Record(study), cx));
    cx.run_until_parked();
    answer(words::study(EN), cx);
    assert_eq!(view_of(&shell, cx), View::Study(study));
    go_to(words::left_title(EN), cx);
    press_keys("enter", cx);
    assert_eq!(view_of(&shell, cx), View::Record(study));
}

#[gpui::test]
fn the_numbers_that_left_go_to_a_file(cx: &mut TestAppContext) {
    let cx = record(usual(), DONE, cx);
    for (fault, text) in [
        (None, common::saved(EN).to_owned()),
        (
            Some(Fault::FileAccess),
            faults::fault(EN, &Fault::FileAccess).lines().to_string(),
        ),
    ] {
        if let Some(fault) = fault {
            cx.update(|_, cx| cx.global::<Work>().refuse(fault));
        }
        answer(common::save_table(EN), cx);
        assert!(cx.did_prompt_for_new_path());
        cx.simulate_new_path_selection(|_| Some(PathBuf::from("/home/ana/secret/left.csv")));
        cx.run_until_parked();
        let said = spoken(cx);
        assert!(said.contains(&text), "no {text}");
        assert!(!said.contains("/secret/"), "the page shows a path");
        cx.executor().advance_clock(Duration::from_secs(10));
        cx.run_until_parked();
    }
}

#[gpui::test]
fn a_record_that_does_not_open_says_why(cx: &mut TestAppContext) {
    let (shell, cx) = with_core(usual(), cx);
    change(cx, |overview| overview.studies.clear());
    shell.update(cx, |shell, cx| {
        shell.open(View::Record(Example::numbered(DONE)), cx);
    });
    cx.run_until_parked();
    assert!(spoken(cx).contains(&*faults::fault(EN, &Fault::Unknown).lines()));
}
