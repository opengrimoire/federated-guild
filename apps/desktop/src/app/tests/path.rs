//! The complete path of a person: the real core, a real server and 19 simulated organizations.

use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Instant;

use guild_app::{Language, Options, Template};
use guild_lab::Scenario;
use guild_lab::demo::{Demo, Role, Settings};
use tokio::sync::oneshot;

use super::findings::{answer, tree};
use super::*;
use crate::file::Step;
use crate::propose::Step as FormStep;
use crate::testing::until_within;
use crate::texts::{common, file, groups, history, propose, study};

/// The person looks at the server each 30 seconds, and 19 organizations need time on a computer that also does other work.
const ARRIVAL: Duration = Duration::from_secs(180);
/// The computers of the group look every few seconds, and each one waits for all the others.
const RESULT: Duration = Duration::from_secs(300);
/// Longer than each pause of a form after a change.
const PAUSE: Duration = Duration::from_millis(500);
/// The computer also does the work of the others.
const BETWEEN: Duration = Duration::from_millis(100);
const EN: Language = Language::En;

/// The server and the other organizations, which work on their own threads until this ends.
struct Others {
    options: Options,
    file: PathBuf,
    invitation: Option<String>,
    end: Option<oneshot::Sender<()>>,
    work: Option<JoinHandle<()>>,
}

impl Others {
    fn start(scenario: Scenario, role: Role) -> Self {
        let (tell, told) = mpsc::channel();
        let (end, ended) = oneshot::channel();
        let settings = Settings {
            scenario,
            role,
            seed: 1,
        };
        let work = std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async {
                let mut demo = Demo::start(settings).await.unwrap();
                let (options, file) = (demo.options.clone(), demo.file.clone());
                tell.send((options, file, demo.invitation.clone())).unwrap();
                demo.work(async { ended.await.unwrap_or_default() }).await;
            });
        });
        let (options, file, invitation) = told.recv().expect("the group starts");
        Self {
            options,
            file,
            invitation,
            end: Some(end),
            work: Some(work),
        }
    }
}

impl Drop for Others {
    fn drop(&mut self) {
        drop(self.end.take());
        let ended = self.work.take().map(JoinHandle::join);
        assert!(std::thread::panicking() || matches!(ended, Some(Ok(()))));
    }
}

/// All names and texts of the parts with this role that a screen reader can say now. Without a role, those of all parts.
pub(super) fn names(role: Option<&str>, cx: &mut VisualTestContext) -> Vec<String> {
    let tree = tree(cx);
    let nodes = tree["nodes"].as_object().unwrap().values();
    let nodes = nodes.map(|node| &node["aria"]);
    let nodes = nodes.filter(|node| role.is_none_or(|role| node["role"] == role));
    let names = nodes.flat_map(|node| [node["label"].as_str(), node["value"].as_str()]);
    names.flatten().map(str::to_owned).collect()
}

/// Lets the app and the others work until something is true.
pub(super) fn wait(
    limit: Duration,
    cx: &mut VisualTestContext,
    mut is_true: impl FnMut(&mut VisualTestContext) -> bool,
) {
    until_within(limit, BETWEEN, || {
        cx.executor().advance_clock(PAUSE);
        cx.run_until_parked();
        is_true(cx)
    });
}

/// Waits until the page says this.
pub(super) fn wait_for(text: &str, limit: Duration, cx: &mut VisualTestContext) {
    find(None, limit, cx, text, |name| name.contains(text));
}

/// Waits until a part with this role has the right name, and gives the name.
pub(super) fn find(
    role: Option<&str>,
    limit: Duration,
    cx: &mut VisualTestContext,
    text: &str,
    is_it: impl Fn(&str) -> bool,
) -> String {
    let begin = Instant::now();
    loop {
        std::thread::sleep(BETWEEN);
        cx.executor().advance_clock(PAUSE);
        cx.run_until_parked();
        let said = names(role, cx);
        if let Some(found) = said.iter().find(|name| is_it(name)) {
            return found.clone();
        }
        assert!(begin.elapsed() < limit, "no {text} in {said:#?}");
    }
}

/// Waits for a button and presses it with the keyboard.
pub(super) fn use_button(start: &str, limit: Duration, cx: &mut VisualTestContext) {
    let name = find(Some("Button"), limit, cx, start, |name| {
        name.starts_with(start)
    });
    answer(&name, cx);
    cx.run_until_parked();
}

/// Waits for the result and reads the chart of the part whose name starts like this.
pub(super) fn read_chart(part: &str, limit: Duration, cx: &mut VisualTestContext) {
    find(Some("Slider"), limit, cx, "a chart", |_| true);
    use_button(part, ARRIVAL, cx);
    find(Some("Slider"), ARRIVAL, cx, part, |name| {
        name.starts_with(part)
    });
}

/// Writes in a field in place of what it has.
fn write(field: &str, text: &str, cx: &mut VisualTestContext) {
    go_to(field, cx);
    press_keys("ctrl-a", cx);
    paste(text, cx);
}

/// Connects the file of the person, confirms what the app found, and approves.
fn take_part(others: &Others, cx: &mut VisualTestContext) {
    use_button(study::connect(EN), ARRIVAL, cx);
    assert!(cx.did_prompt_for_paths());
    let path = others.file.clone();
    cx.simulate_path_prompt_response(|_| Some(vec![path]));
    // The bar of the steps comes with the file.
    wait(ARRIVAL, cx, |cx| {
        let buttons = names(Some("Button"), cx);
        let mut ways = Step::ALL.map(|step| file::next_step(EN, step).to_string());
        ways[0] = file::next(EN).to_string();
        buttons.iter().any(|name| ways.contains(name))
    });
    for step in [Step::Columns, Step::Rows] {
        use_button(file::steps(EN, step), ARRIVAL, cx);
        // Two requests of one day can take the same time.
        for question in [file::confirm(EN), file::keep(EN), file::leave_out(EN)] {
            let count = |cx: &mut VisualTestContext| {
                names(Some("Button"), cx)
                    .iter()
                    .filter(|name| *name == question)
                    .count()
            };
            loop {
                let open = count(cx);
                if open == 0 {
                    break;
                }
                answer(question, cx);
                wait(ARRIVAL, cx, |cx| count(cx) < open);
            }
        }
    }
    use_button(file::next(EN), ARRIVAL, cx);
    use_button(study::approve(EN), ARRIVAL, cx);
}

/// The window of the person beside the others.
fn start<'a>(
    others: &Others,
    cx: &'a mut TestAppContext,
) -> (Engine, Entity<Shell>, &'a mut VisualTestContext) {
    let engine = Engine::new(others.options.clone()).unwrap();
    let (shell, cx) = window(&engine, cx);
    cx.simulate_resize(size(px(1280.0), px(800.0)));
    (engine, shell, cx)
}

#[gpui::test]
#[ignore = "slow: it needs a real server and 19 other organizations, so it has its own command"]
fn a_member_joins_takes_part_and_reads_the_result_and_the_record(cx: &mut TestAppContext) {
    let others = Others::start(Scenario::Shops, Role::Member);
    let (engine, _, cx) = start(&others, cx);
    wait_for(groups::invitation(EN), ARRIVAL, cx);
    let invitation = others.invitation.clone().expect("a member has one");
    write(groups::invitation(EN), &invitation, cx);
    wait_for("Independent shops", ARRIVAL, cx);
    use_button(groups::join(EN), ARRIVAL, cx);
    // The list of the studies opens when the group let the organization in.
    use_button("How large is the average ticket", ARRIVAL, cx);
    take_part(&others, cx);
    read_chart("Food", RESULT, cx);

    use_button(history::left_title(EN), ARRIVAL, cx);
    use_button(common::save_table(EN), ARRIVAL, cx);
    let table = others.file.with_file_name("record.csv");
    assert!(cx.did_prompt_for_new_path());
    let place = table.clone();
    cx.simulate_new_path_selection(|_| Some(place));
    wait_for("Saved", ARRIVAL, cx);
    let table = std::fs::read_to_string(&table).unwrap();
    // Each line says its group and its server, so that nobody needs the app to understand the file.
    let lines: Vec<&str> = table.lines().skip(1).collect();
    assert!(!lines.is_empty(), "{table}");
    for line in lines {
        let has_place = line.contains("Independent shops") && line.contains("http://127.0.0.1:");
        assert!(has_place, "{line}");
    }
    engine.close();
}

#[gpui::test]
#[ignore = "slow: it needs a real server and 19 other organizations, so it has its own command"]
fn an_administrator_asks_a_question_and_the_group_answers(cx: &mut TestAppContext) {
    let others = Others::start(Scenario::Offices, Role::Administrator);
    let (engine, _, cx) = start(&others, cx);
    press_keys("alt-2", cx);
    wait_for("Municipality 20", ARRIVAL, cx);
    use_button(propose::title(EN), ARRIVAL, cx);
    use_button(propose::templates(EN, Template::Days), ARRIVAL, cx);
    use_button(propose::next_step(EN, FormStep::Parts), ARRIVAL, cx);
    // The files of the other organizations have these words.
    find(None, ARRIVAL, cx, propose::levels(EN), |name| {
        name == propose::levels(EN)
    });
    write(propose::category(EN), "Procedure", cx);
    let options = "Construction license\nBusiness permit\nProperty certificate";
    write(propose::levels(EN), options, cx);
    use_button(propose::next_step(EN, FormStep::Rules), ARRIVAL, cx);
    use_button(propose::propose(EN), ARRIVAL, cx);
    wait_for("How long do people wait for an answer?", ARRIVAL, cx);
    take_part(&others, cx);
    // The file of one organization does not fit, so the study would wait for it.
    wait_for(
        "You approved, and 19 of 20 organizations are ready",
        ARRIVAL,
        cx,
    );
    use_button(study::start(EN), ARRIVAL, cx);
    use_button(study::start(EN), ARRIVAL, cx);
    read_chart("Business permit", RESULT, cx);
    engine.close();
}
