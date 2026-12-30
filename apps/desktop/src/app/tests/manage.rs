//! What a person can do with a study that is on its way, and what the page says in each state.

use gpui::{KeyDownEvent, KeyUpEvent, Keystroke, PlatformInput};
use guild_app::{Fault, Language, Situation, StudyLine};
use guild_member::Stop;
use guild_protocol::Failure;

use super::findings::{answer, focused, tree};
use super::*;
use crate::scenes::{APPROVED, RUNNING, WAITING};
use crate::texts::{common, faults, studies, study as words};

const EN: Language = Language::En;
/// The document with the sentence of each state.
const DOCUMENT: &str = include_str!("../../../../../docs/ui.md");

/// The page of the invented study with this number.
fn page_of(number: u8, cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, cx) = example(Start::Usual, cx);
    shell.update(cx, |shell, cx| {
        shell.open(View::Study(Example::numbered(number)), cx);
    });
    cx.run_until_parked();
    (shell, cx)
}

/// Changes a study, as news from its server do.
fn set(number: u8, cx: &mut VisualTestContext, set: impl FnOnce(&mut StudyLine)) {
    change(cx, |overview| {
        let study = Example::numbered(number);
        let line = overview.studies.iter_mut().find(|line| line.id == study);
        set(line.unwrap());
    });
    cx.run_until_parked();
}

fn situation(number: u8, shell: &Entity<Shell>, cx: &VisualTestContext) -> Situation {
    shell.read_with(cx, |shell, cx| {
        let line = shell.desk.read(cx).study(&Example::numbered(number));
        line.unwrap().situation
    })
}

fn says(text: &str, cx: &mut VisualTestContext) -> bool {
    let quoted = serde_json::to_string(text).unwrap();
    tree(cx).to_string().contains(quoted.trim_matches('"'))
}

/// What the page lets the person do, from its three acts.
fn acts(cx: &mut VisualTestContext) -> Vec<&'static str> {
    let tree = tree(cx);
    let is_button = |name: &str| {
        let mut nodes = tree["nodes"].as_object().unwrap().values();
        nodes.any(|node| node["aria"]["role"] == "Button" && node["aria"]["label"] == name)
    };
    [words::start(EN), words::stop(EN), words::withdraw(EN)]
        .into_iter()
        .filter(|name| is_button(name))
        .collect()
}

/// The next decision fails.
fn refuse(fault: Fault, cx: &mut VisualTestContext) {
    cx.update(|_, cx| cx.global::<Work>().refuse(fault));
}

#[gpui::test]
fn each_reason_has_the_sentence_of_the_document(cx: &mut TestAppContext) {
    let (_, cx) = page_of(RUNNING, cx);
    let stops = [
        Stop::Person,
        Stop::FewMembersDiffer,
        Stop::Combination,
        Stop::OtherDivision,
        Stop::OtherNumbers,
        Stop::MissingRecord,
        Stop::Contradiction,
    ];
    let failures = [
        Failure::Withdrawn,
        Failure::NotStarted,
        Failure::TooFewApprovals,
        Failure::TooFewMembers,
        Failure::Refused,
        Failure::NothingVisible,
        Failure::Damaged,
    ];
    let ends = stops.map(|reason| Situation::Stopped { reason });
    let ends = ends
        .into_iter()
        .chain(failures.map(|reason| Situation::Failed { reason }));
    for end in ends {
        set(RUNNING, cx, |line| {
            (line.situation, line.work, line.can_stop) = (end, None, false);
        });
        let reason = studies::reason(EN, end).unwrap();
        assert!(says(reason, cx), "{end:?}");
        // The whole reason of a stop is behind the mark beside its line, and a screen reader says it too.
        if let Situation::Stopped { reason: stop } = end {
            let whole = faults::stop(EN, stop);
            let is_line = whole.words() == reason;
            assert!(is_line || says(whole.words(), cx), "{end:?}");
            assert!(DOCUMENT.contains(whole.words()), "{end:?}");
        }
        assert!(DOCUMENT.contains(&format!("| \"{reason}\"")), "{end:?}");
        assert!(acts(cx).is_empty(), "{end:?}");
    }
}

#[gpui::test]
fn each_state_has_its_sentence(cx: &mut TestAppContext) {
    let (_, cx) = page_of(RUNNING, cx);
    for (state, sentence) in [
        (Situation::Missed, "The time to decide ended on"),
        (Situation::Declined, "You do not take part"),
        (Situation::Approved, "You approved"),
        (
            Situation::LeftOut,
            "The study started without your organization",
        ),
        (
            Situation::Elsewhere,
            "Your organization took part, but this computer has no record of it",
        ),
        (
            Situation::Running,
            "The computers are working on it: keep the app open",
        ),
        (Situation::Done, "Result with 21 organizations"),
        (Situation::Expired, "The result is not available any more"),
    ] {
        set(RUNNING, cx, |line| line.situation = state);
        assert!(says(sentence, cx), "{state:?}");
        assert!(DOCUMENT.contains(sentence) || state == Situation::Done);
    }
}

/// The names of the buttons of the page.
fn buttons(cx: &mut VisualTestContext) -> Vec<String> {
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().unwrap().values();
    nodes
        .filter(|node| node["aria"]["role"] == "Button")
        .filter_map(|node| node["aria"]["label"].as_str().map(str::to_owned))
        .collect()
}

#[gpui::test]
fn the_main_action_of_each_state_is_on_the_page(cx: &mut TestAppContext) {
    let (_, cx) = page_of(WAITING, cx);
    let has =
        |name: &str, cx: &mut VisualTestContext| buttons(cx).iter().any(|known| known == name);
    for (state, main) in [
        (Situation::Proposed, words::connect(EN)),
        (Situation::Declined, words::again(EN)),
    ] {
        set(WAITING, cx, |line| {
            line.situation = state;
            line.can_decide = true;
        });
        assert!(has(main, cx), "{state:?}: {:?}", buttons(cx));
    }
    set(WAITING, cx, |line| {
        line.situation = Situation::Approved;
        line.can_decide = false;
        line.can_start = true;
    });
    assert!(has(words::start(EN), cx), "{:?}", buttons(cx));
    // A state where a person can do nothing has no button of the study.
    set(WAITING, cx, |line| {
        line.situation = Situation::Missed;
        line.can_start = false;
        line.can_withdraw = false;
    });
    let ours = [words::connect(EN), words::start(EN), words::decline(EN)];
    assert!(!ours.iter().any(|name| has(name, cx)), "{:?}", buttons(cx));
}

#[gpui::test]
fn the_page_offers_only_what_the_state_allows(cx: &mut TestAppContext) {
    let (shell, cx) = page_of(APPROVED, cx);
    assert_eq!(acts(cx), [words::stop(EN)]);
    shell.update(cx, |shell, cx| {
        shell.open(View::Study(Example::numbered(WAITING)), cx);
    });
    cx.run_until_parked();
    // The start is in sight and dim, with the reason, until enough organizations are ready.
    let reason = "The study can start when";
    assert_eq!(acts(cx), [words::start(EN), words::withdraw(EN)]);
    assert!(says(reason, cx));
    set(WAITING, cx, |line| line.can_start = true);
    assert_eq!(acts(cx), [words::start(EN), words::withdraw(EN)]);
    assert!(!says(reason, cx));
}

#[gpui::test]
fn a_start_says_who_stays_out_and_needs_a_second_word(cx: &mut TestAppContext) {
    let (shell, cx) = page_of(WAITING, cx);
    set(WAITING, cx, |line| {
        (line.approvals, line.can_start, line.can_decide) = (Some(5), true, true);
    });
    answer(words::start(EN), cx);
    assert!(says(words::start_title(EN), cx));
    assert!(says(
        "5 of 6 organizations are ready. The others stay out of this study.",
        cx
    ));
    assert!(says(&words::start_without_own(EN), cx));
    // The question has the numbers of this moment.
    set(WAITING, cx, |line| {
        (line.approvals, line.can_decide) = (Some(6), false);
    });
    assert!(says("6 of 6 organizations are ready.", cx));
    assert!(!says(&words::start_without_own(EN), cx));

    answer(words::cancel(EN), cx);
    assert!(!says(words::start_title(EN), cx));
    assert_eq!(situation(WAITING, &shell, cx), Situation::Open);
    assert_eq!(focused(cx), words::start(EN));

    press_keys("enter", cx);
    answer(words::start(EN), cx);
    assert_eq!(situation(WAITING, &shell, cx), Situation::Running);
    assert!(!says(words::start_title(EN), cx));
}

#[gpui::test]
fn a_person_can_stop_taking_part(cx: &mut TestAppContext) {
    let (shell, cx) = page_of(RUNNING, cx);
    answer(words::stop(EN), cx);
    assert!(says(&words::stop_note(EN), cx));
    press_keys("escape", cx);
    assert!(!says(&words::stop_note(EN), cx));
    assert_eq!(situation(RUNNING, &shell, cx), Situation::Running);

    answer(words::stop(EN), cx);
    answer(words::stop(EN), cx);
    let reason = Stop::Person;
    assert_eq!(
        situation(RUNNING, &shell, cx),
        Situation::Stopped { reason }
    );
    assert!(says("You stopped it.", cx));
    assert!(acts(cx).is_empty());
    // The button is gone, and the next key still works in the page.
    let is_on_page = shell.update_in(cx, |shell, window, _| shell.focus.is_focused(window));
    assert!(is_on_page);
}

#[gpui::test]
fn the_administrator_can_withdraw_a_study(cx: &mut TestAppContext) {
    let (shell, cx) = page_of(WAITING, cx);
    answer(words::withdraw(EN), cx);
    assert!(says(&words::withdraw_note(EN), cx));
    answer(words::withdraw(EN), cx);
    let reason = Failure::Withdrawn;
    assert_eq!(situation(WAITING, &shell, cx), Situation::Failed { reason });
    assert!(says("The administrator withdrew it.", cx));
}

#[gpui::test]
fn a_problem_stays_in_the_question_until_the_person_closes_it(cx: &mut TestAppContext) {
    let (shell, cx) = page_of(RUNNING, cx);
    answer(words::stop(EN), cx);
    refuse(Fault::Unreachable, cx);
    answer(words::stop(EN), cx);
    let problem = faults::fault(EN, &Fault::Unreachable).lines();
    assert!(says(&problem, cx));
    assert!(says(words::stop_title(EN), cx));
    assert_eq!(situation(RUNNING, &shell, cx), Situation::Running);
    answer(words::cancel(EN), cx);
    assert!(!says(&problem, cx));
    // The second try works.
    answer(words::stop(EN), cx);
    answer(words::stop(EN), cx);
    assert!(says("You stopped it.", cx));
}

#[gpui::test]
fn a_question_goes_away_when_the_study_moved_on(cx: &mut TestAppContext) {
    let (_, cx) = page_of(WAITING, cx);
    answer(words::withdraw(EN), cx);
    set(WAITING, cx, |line| {
        line.situation = Situation::Running;
        line.can_withdraw = false;
    });
    assert!(!says(words::withdraw_title(EN), cx));
    assert!(acts(cx).is_empty());
}

#[gpui::test]
fn the_problem_of_a_question_that_went_away_stands_on_the_page(cx: &mut TestAppContext) {
    let (_, cx) = page_of(RUNNING, cx);
    answer(words::stop(EN), cx);
    refuse(Fault::Unreachable, cx);
    answer(words::stop(EN), cx);
    set(RUNNING, cx, |line| line.can_stop = false);
    assert!(!says(words::stop_title(EN), cx));
    assert!(says(&faults::fault(EN, &Fault::Unreachable).lines(), cx));
}

/// Presses keys without a pause, so nothing that is on its way arrives between them.
fn at_once(names: &'static str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        for name in names.split(' ') {
            let keystroke = Keystroke::parse(name).unwrap();
            let down = KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            };
            window.dispatch_event(PlatformInput::KeyDown(down), cx);
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
        }
    });
}

#[gpui::test]
fn a_question_stays_until_its_act_has_an_answer(cx: &mut TestAppContext) {
    let (shell, cx) = page_of(RUNNING, cx);
    answer(words::stop(EN), cx);
    refuse(Fault::Unreachable, cx);
    go_to(words::stop(EN), cx);
    // The person leaves the question before the answer is here.
    at_once("enter escape", cx);
    cx.run_until_parked();
    assert!(says(words::stop_title(EN), cx));
    assert!(says(&faults::fault(EN, &Fault::Unreachable).lines(), cx));
    assert_eq!(situation(RUNNING, &shell, cx), Situation::Running);
}

#[gpui::test]
fn an_answer_that_comes_after_the_study_moved_on_closes_the_question(cx: &mut TestAppContext) {
    let (_, cx) = page_of(RUNNING, cx);
    answer(words::stop(EN), cx);
    refuse(Fault::Unreachable, cx);
    go_to(words::stop(EN), cx);
    cx.update(|_, cx| {
        cx.global::<Work>().change(|overview| {
            let study = Example::numbered(RUNNING);
            let line = overview.studies.iter_mut().find(|line| line.id == study);
            line.unwrap().can_stop = false;
        });
    });
    at_once("enter", cx);
    cx.run_until_parked();
    assert!(!says(words::stop_title(EN), cx));
    assert!(says(&faults::fault(EN, &Fault::Unreachable).lines(), cx));
}

#[gpui::test]
fn a_study_that_runs_says_two_lines_at_most_and_the_rest_one_step_deeper(cx: &mut TestAppContext) {
    let (shell, cx) = page_of(RUNNING, cx);
    let (line, now) = shell.read_with(cx, |shell, cx| {
        let desk = shell.desk.read(cx);
        let line = desk.study(&Example::numbered(RUNNING)).unwrap().clone();
        (line, desk.now())
    });
    let lines = studies::next(EN, &line, now);
    assert!((1..=2).contains(&lines.len()));
    for line in &lines {
        assert!(says(line, cx));
    }
    // The rest is the description of a mark, so a screen reader says it too.
    let more = studies::more(EN, &line, now).unwrap();
    assert!(more.words().contains(studies::usually(EN)));
    let tree = tree(cx).to_string();
    let quoted = serde_json::to_string(&more.words().replace('\n', " ")).unwrap();
    assert!(
        tree.contains(&format!("\"description\":{quoted}")),
        "{tree}"
    );
}

/// The mistake: news closes the part with the button of a dialog, and the dialog goes away under the eyes of the person with the focus in it.
#[gpui::test]
fn the_exact_text_stays_open_when_the_study_ends(cx: &mut TestAppContext) {
    let (_, cx) = page_of(RUNNING, cx);
    answer(words::definition(EN), cx);
    assert!(spoken(cx).contains("min_organizations"));
    let reason = Failure::TooFewMembers;
    set(RUNNING, cx, |line| {
        (line.situation, line.work, line.can_stop) = (Situation::Failed { reason }, None, false);
    });
    assert!(spoken(cx).contains("min_organizations"));
    assert!(!says(words::asked(EN), cx));
    answer(common::done(EN), cx);
    assert!(!spoken(cx).contains("min_organizations"));
}

#[gpui::test]
fn a_study_that_ended_keeps_what_it_said_in_one_closed_part(cx: &mut TestAppContext) {
    let (_, cx) = page_of(RUNNING, cx);
    let reason = Failure::TooFewMembers;
    set(RUNNING, cx, |line| {
        (line.situation, line.work, line.can_stop) = (Situation::Failed { reason }, None, false);
    });
    assert!(!says(words::asked(EN), cx));
    assert!(!says(words::sees(EN), cx));
    answer(words::about(EN), cx);
    for row in [words::asked(EN), words::people(EN), words::definition(EN)] {
        assert!(says(row, cx), "{row}");
    }
    assert!(says(words::sees(EN), cx));
}
