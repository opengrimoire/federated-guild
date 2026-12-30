//! The page of a study, and the decision about it.

use guild_app::{Fault, Language, Preferences, Situation};
use guild_data::Finding;
use guild_study::{Analysis, Study};
use jiff::{ToSpan, civil::date};
use serde_json::Value;

use super::file::{choose, written};
use super::findings::{answer, focused, inside, tree};
use super::*;
use crate::file::findings::is_open;
use crate::format::count;
use crate::scenes::{SALES, SHOP};
use crate::study::StudyView;
use crate::texts::{faults, file as file_texts, study as words};
use crate::work::Chosen;

const APPROVE: &str = "Approve and take part";
const DECLINE: &str = "Do not take part";
const LEAVES: &str = "Leaves this computer";
/// The first average in the file of the shop, for each kind that it sells.
const OWN: &str = "31";

/// The page of the study that waits.
fn study_page(
    cx: &mut TestAppContext,
) -> (Entity<Shell>, Entity<StudyView>, &mut VisualTestContext) {
    let (shell, cx) = example(Start::Usual, cx);
    let page = shell.update_in(cx, |shell, window, cx| {
        shell.open(View::Study(Example::undecided()), cx);
        shell.study_page(Example::undecided(), window, cx)
    });
    cx.run_until_parked();
    (shell, page, cx)
}

/// Opens an invented file in the core, as another place of the app can do it.
fn open(name: &'static str, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let file = cx
            .global::<Work>()
            .open_file(Example::undecided(), &Chosen::example(name));
        cx.foreground_executor()
            .spawn(async move { file.await.map(drop).unwrap() })
            .detach();
    });
    cx.run_until_parked();
}

/// The page of the study that waits, with a file that it shows.
fn with_file<'a>(
    name: &'static str,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, Entity<StudyView>, &'a mut VisualTestContext) {
    let (shell, page, cx) = study_page(cx);
    open(name, cx);
    page.update_in(cx, |page, window, cx| page.shown(window, cx));
    cx.run_until_parked();
    (shell, page, cx)
}

fn situation(shell: &Entity<Shell>, cx: &VisualTestContext) -> Situation {
    shell.read_with(cx, |shell, cx| {
        let line = shell.desk.read(cx).study(&Example::undecided());
        line.unwrap().situation
    })
}

/// The names with this role, from the top of the page to its end.
fn named(role: &str, tree: &Value) -> Vec<String> {
    let nodes = tree["nodes"].as_object().unwrap();
    let mut waiting = vec![tree["root"].as_str().unwrap()];
    let mut names = Vec::new();
    while let Some(id) = waiting.pop() {
        let node = &nodes[id];
        if node["aria"]["role"] == role {
            names.extend(node["aria"]["label"].as_str().map(str::to_owned));
        }
        let children = node["children"].as_array().into_iter().flatten();
        waiting.extend(children.rev().filter_map(Value::as_str));
    }
    names
}

/// Opens a row of the page with the keyboard, and gives what a screen reader says inside of it.
fn unfold(part: &str, cx: &mut VisualTestContext) -> String {
    let row = format!("{part}, ");
    for _ in 0..40 {
        press_keys("tab", cx);
        if focused(cx).starts_with(&row) {
            press_keys("enter", cx);
            return inside(&tree(cx), part);
        }
    }
    panic!("no row {part}: {}", spoken(cx));
}

/// Every name and value that a screen reader finds, from the top of the page to its end.
fn in_order(tree: &Value) -> Vec<String> {
    let nodes = tree["nodes"].as_object().unwrap();
    let mut waiting = vec![tree["root"].as_str().unwrap()];
    let mut said = Vec::new();
    while let Some(id) = waiting.pop() {
        let node = &nodes[id];
        said.extend(node["aria"]["label"].as_str().map(str::to_owned));
        said.extend(node["aria"]["value"].as_str().map(str::to_owned));
        let children = node["children"].as_array().into_iter().flatten();
        waiting.extend(children.rev().filter_map(Value::as_str));
    }
    said
}

/// What a screen reader says after the name of the button that has this line.
fn described(tree: &Value, line: &str) -> Option<String> {
    let nodes = tree["nodes"].as_object().unwrap();
    let mut buttons = nodes.values().filter(|node| {
        let name = node["aria"]["label"].as_str();
        node["aria"]["role"] == "Button" && name.is_some_and(|name| name.contains(line))
    });
    let button = buttons.next()?;
    button["aria"]["description"].as_str().map(str::to_owned)
}

/// Presses a line with the keyboard, and gives what a screen reader says in its part of the page.
fn press_line(line: &str, part: &str, cx: &mut VisualTestContext) -> String {
    for _ in 0..60 {
        press_keys("tab", cx);
        if focused(cx).contains(line) {
            press_keys("enter", cx);
            return inside(&tree(cx), part);
        }
    }
    panic!("no line {line}: {}", spoken(cx));
}

/// The lines about who sees what and about what the others can find out, each with its whole text when one opens.
type Lines = Vec<(String, Option<String>)>;

fn privacy_lines(study: &guild_app::StudyPage) -> (Lines, Lines) {
    let en = Language::En;
    let unit = words::unit_words(en, study.content.row);
    let whole = |text: crate::parts::detail::Detail| Some(text.words().to_owned());
    let seers = vec![
        (
            words::server_line(en).to_owned(),
            whole(words::server_sees(en)),
        ),
        (
            words::members_line(en, unit),
            whole(words::members_see(en, unit)),
        ),
        (
            words::administrator_line(en).to_owned(),
            whole(words::administrator_sees(en)),
        ),
    ];
    let exposures = study.exposures.iter().map(|exposure| {
        let line = words::exposure_line(en, *exposure, study.content.row);
        let text = words::exposure(en, *exposure, study.content.row);
        (line.text, (!line.is_whole).then(|| text.words().to_owned()))
    });
    (seers, exposures.collect())
}

fn has_button(name: &str, cx: &mut VisualTestContext) -> bool {
    named("Button", &tree(cx)).iter().any(|known| known == name)
}

#[gpui::test]
fn the_page_answers_the_six_questions_in_their_order(cx: &mut TestAppContext) {
    let (_, _, cx) = with_file(SHOP, cx);
    let tree = tree(cx);
    assert_eq!(
        named("Heading", &tree),
        [
            "¿Cuánto gasta en promedio cada cliente, por mes y tipo de tienda?",
            "What is asked",
            "Who takes part",
            "Stays on this computer",
            LEAVES,
            "Who sees what",
            "What the others can still find out",
            words::side_decision(Language::En),
        ]
    );
}

#[gpui::test]
fn everything_about_what_leaves_and_who_sees_it_has_a_line_without_a_press(
    cx: &mut TestAppContext,
) {
    let (_, page, cx) = with_file(SHOP, cx);
    let tree = tree(cx);
    let en = Language::En;
    let sees = inside(&tree, words::sees(en));
    let study = page.read_with(cx, |page, _| page.study().cloned()).unwrap();
    let (seers, exposures) = privacy_lines(&study);
    for (line, _) in &seers {
        assert!(sees.contains(line), "{line}: {sees}");
    }
    // The line that says what nobody sees names its exception.
    let except = words::except_line(en);
    assert!(except.contains("except in the cases below"));
    assert!(sees.contains(except), "{sees}");
    let exposed = inside(&tree, words::exposed(en));
    // The line about an organization that lies is on the page of every study.
    assert!(study.exposures.contains(&guild_app::Exposure::FalseCount));
    assert_eq!(exposures.len(), study.exposures.len());
    for (line, _) in &exposures {
        assert!(exposed.contains(line), "{line}: {exposed}");
    }
    // What leaves has its line in sight, and the whole text is one press away.
    let line = inside(&tree, LEAVES);
    assert!(line.contains("At most") && line.contains("protected first"));
    let most = words::most(en);
    let whole: Vec<&str> = most.lines().collect();
    assert!(!whole.iter().any(|part| line.contains(part)), "{line}");
    let leaves = unfold(LEAVES, cx);
    for sentence in whole.into_iter().chain([words::squares_note(en)]) {
        assert!(leaves.contains(sentence), "{sentence}: {leaves}");
    }
}

/// The mistake: a short line whose whole text is nowhere, or only for the eyes.
#[gpui::test]
fn each_line_about_who_sees_opens_its_whole_text_and_says_it_before(cx: &mut TestAppContext) {
    let (_, page, cx) = with_file(SHOP, cx);
    let en = Language::En;
    let study = page.read_with(cx, |page, _| page.study().cloned()).unwrap();
    let (seers, exposures) = privacy_lines(&study);
    let mut opened = 0;
    let parts = [(words::sees(en), seers), (words::exposed(en), exposures)];
    for (part, lines) in parts {
        for (line, whole) in lines {
            let Some(whole) = whole else { continue };
            let paragraphs = whole.lines().collect::<Vec<_>>();
            let before = tree(cx);
            let shown = inside(&before, part);
            assert!(!paragraphs.iter().any(|text| shown.contains(text)));
            // A screen reader gets the whole text with the line, without a press.
            let described = described(&before, &line).expect("the line is a button");
            assert_eq!(described, whole.replace('\n', " "), "{line}");
            let after = press_line(&line, part, cx);
            for text in paragraphs {
                assert!(after.contains(text), "{text}: {after}");
            }
            opened += 1;
        }
    }
    // The three who see, and at least the organization that lies.
    assert!(opened >= 4, "{opened}");
}

/// The mistake: a person reaches the approval before what the others can find out.
#[gpui::test]
fn the_lines_about_who_sees_come_before_the_approval(cx: &mut TestAppContext) {
    let (_, page, cx) = with_file(SHOP, cx);
    let study = page.read_with(cx, |page, _| page.study().cloned()).unwrap();
    let (seers, exposures) = privacy_lines(&study);
    let order = in_order(&tree(cx));
    let place = |text: &str| {
        let found = order.iter().position(|said| said.contains(text));
        found.unwrap_or_else(|| panic!("{text} is not on the page: {order:?}"))
    };
    let approval = place(APPROVE);
    let lines = seers
        .iter()
        .chain(&exposures)
        .map(|(line, _)| line.as_str());
    for line in lines.chain([words::except_line(Language::En)]) {
        assert!(place(line) < approval, "{line}");
    }
}

/// A count that is lower than the tables and the zeros of the periods without data would say that less leaves than what leaves.
#[gpui::test]
fn the_count_of_what_leaves_equals_the_numbers_in_the_tables(cx: &mut TestAppContext) {
    let (_, page, cx) = with_file(SHOP, cx);
    let (sizes, in_tables, unseen) = page.read_with(cx, |page, cx| {
        let numbers = page.numbers().expect("a ready file has numbers").read(cx);
        let in_tables = numbers.in_tables(Language::En);
        (numbers.sizes(), in_tables, numbers.unseen())
    });
    let (parts, most) = sizes.expect("the numbers are here");
    // Every part is here, so the tables and the zeros are all numbers of the count.
    assert_eq!(unseen, 0);
    assert!(most > 0);
    assert_eq!(most, in_tables);
    let line = words::leaves_line(Language::En, parts, count(most));
    let row = inside(&tree(cx), LEAVES);
    assert!(row.contains(&line), "{line}: {row}");
}

#[gpui::test]
fn without_a_file_a_person_can_only_connect_one_or_say_no(cx: &mut TestAppContext) {
    let (_, _, cx) = study_page(cx);
    assert!(has_button(words::connect(Language::En), cx));
    assert!(!has_button(words::change(Language::En), cx));
    assert!(!has_button(APPROVE, cx) && has_button(DECLINE, cx));
    // Nothing can leave without a file, and the row says how to see it. No press opens it.
    let tree = tree(cx);
    let leaves = inside(&tree, LEAVES);
    assert!(
        leaves.contains(words::connect_to_see(Language::En)),
        "{leaves}"
    );
    let buttons = named("Button", &tree);
    assert!(!buttons.iter().any(|name| name.starts_with(LEAVES)));
}

#[gpui::test]
fn a_file_with_open_questions_cannot_be_approved(cx: &mut TestAppContext) {
    let (_, page, cx) = with_file(SALES, cx);
    let stays = inside(&tree(cx), "Stays on this computer");
    let missing = file_texts::missing(Language::En, 1);
    let end = missing.split_once(' ').unwrap().1;
    assert!(
        stays.contains(end) || stays.contains("about your file"),
        "{stays}"
    );
    assert!(!has_button(APPROVE, cx));
    let open = page.read_with(cx, |page, _| {
        let file = page.file().unwrap();
        file.findings.iter().filter(|view| is_open(view)).count()
    });
    assert!(open > 0 && has_button(&words::answer(Language::En, open), cx));
    page.update_in(cx, |page, window, cx| page.approve(window, cx));
    cx.run_until_parked();
    assert!(has_button(DECLINE, cx));
}

#[gpui::test]
fn a_person_approves_the_numbers_on_the_page(cx: &mut TestAppContext) {
    let (shell, _, cx) = with_file(SHOP, cx);
    let leaves = unfold(LEAVES, cx);
    assert!(leaves.contains("Artesanías, Gasto por cliente"), "{leaves}");
    assert!(
        leaves.contains(OWN) && leaves.contains("Not enough data"),
        "{leaves}"
    );
    answer(APPROVE, cx);
    assert_eq!(situation(&shell, cx), Situation::Approved);
    // Nothing is left to decide, and the page starts again at its top.
    assert!(!has_button(APPROVE, cx) && !has_button(DECLINE, cx));
    let top = shell.read_with(cx, |shell, _| shell.route.scroll().offset().y);
    assert_eq!(top, px(0.0));
}

#[gpui::test]
fn a_page_that_is_not_current_cannot_approve(cx: &mut TestAppContext) {
    let (shell, _, cx) = with_file(SHOP, cx);
    // The same file opens again in another place, and this page does not know it.
    open(SHOP, cx);
    answer(APPROVE, cx);
    assert_eq!(situation(&shell, cx), Situation::Proposed);
    let said = spoken(cx);
    let sentence = faults::fault(Language::En, &Fault::Changed).lines();
    assert!(said.contains(&*sentence), "{said}");
    // The page shows the numbers of now, and the person can approve these.
    answer(APPROVE, cx);
    assert_eq!(situation(&shell, cx), Situation::Approved);
}

#[gpui::test]
fn a_page_without_its_numbers_cannot_approve(cx: &mut TestAppContext) {
    let (shell, page, cx) = with_file(SHOP, cx);
    open(SHOP, cx);
    // The page knows that the file changed, and the new numbers are not here yet.
    page.update_in(cx, |page, window, cx| {
        page.shown(window, cx);
        page.forget_numbers();
        page.approve(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(situation(&shell, cx), Situation::Proposed);
}

#[gpui::test]
fn a_person_who_said_no_can_decide_again(cx: &mut TestAppContext) {
    let (shell, page, cx) = with_file(SHOP, cx);
    answer(DECLINE, cx);
    assert_eq!(situation(&shell, cx), Situation::Declined);
    // The no is said already, and the core forgot the file.
    assert!(!has_button(DECLINE, cx) && !has_button(APPROVE, cx));
    assert!(has_button("Decide again", cx));
    open(SHOP, cx);
    page.update_in(cx, |page, window, cx| page.shown(window, cx));
    cx.run_until_parked();
    answer(APPROVE, cx);
    assert_eq!(situation(&shell, cx), Situation::Approved);
}

#[gpui::test]
fn the_exact_text_is_one_step_deeper(cx: &mut TestAppContext) {
    let (_, page, cx) = study_page(cx);
    let en = Language::En;
    let exact = page.read_with(cx, |page, _| page.study().unwrap().definition.clone());
    assert!(exact.contains("min_organizations"));
    assert!(!spoken(cx).contains("min_organizations"));
    answer(words::definition(en), cx);
    let open = in_order(&tree(cx)).join("\n");
    assert!(open.contains(&exact), "{open}");
    assert!(open.contains(&Example::undecided().to_string()), "{open}");
    // The keyboard stays in the dialog.
    let mut stops = Vec::new();
    for _ in 0..4 {
        press_keys("tab", cx);
        stops.push(focused(cx));
    }
    let copy = crate::texts::common::copy(en);
    assert!(stops.iter().any(|stop| stop == copy), "{stops:?}");
    assert!(!stops.iter().any(|stop| stop == DECLINE), "{stops:?}");
    assert!(
        !stops.iter().any(|stop| stop.starts_with("Studies")),
        "{stops:?}"
    );
    // The note about the text is what a screen reader says at its question mark.
    let note = words::definition_note(en).replace('\n', " ");
    let nodes = tree(cx)["nodes"].as_object().cloned().unwrap();
    let is_said = |node: &Value| node["aria"]["description"].as_str() == Some(&note);
    assert!(nodes.values().any(is_said), "{note}");
    answer(crate::texts::common::done(en), cx);
    assert!(!spoken(cx).contains("min_organizations"));
    // The focus is on the button that opened the text again.
    assert_eq!(focused(cx), words::definition(en));
}

/// The mistake: a button that does nothing, with its reason only in a closed row.
#[gpui::test]
fn without_the_numbers_the_page_says_why_nobody_can_approve(cx: &mut TestAppContext) {
    let (shell, page, cx) = with_file(SHOP, cx);
    let needs = words::needs_numbers(Language::En);
    assert!(!spoken(cx).contains(needs));
    page.update_in(cx, |page, window, cx| {
        page.forget_numbers();
        cx.global::<Work>().refuse(Fault::Storage);
        page.shown(window, cx);
    });
    cx.run_until_parked();
    assert!(spoken(cx).contains(needs));
    page.update_in(cx, |page, window, cx| page.approve(window, cx));
    cx.run_until_parked();
    assert_eq!(situation(&shell, cx), Situation::Proposed);
}

#[gpui::test]
fn after_the_file_the_page_shows_what_would_leave(cx: &mut TestAppContext) {
    let (shell, _, cx) = with_file(SHOP, cx);
    answer("Look at the file", cx);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.route.view(), View::File(Example::undecided()));
    });
    answer(file_texts::next(Language::En), cx);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.route.view(), View::Study(Example::undecided()));
        assert!(shell.route.scroll().offset().y < px(-200.0));
    });
    frames(cx);
    let place = cx.debug_bounds("leaves").expect("the part is drawn");
    assert!(
        place.top() > px(0.0) && place.top() < px(200.0),
        "{place:?}"
    );
    // The page goes there once.
    shell.update_in(cx, |shell, _, cx| {
        shell.route.scroll().set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    });
    cx.run_until_parked();
    let top = shell.read_with(cx, |shell, _| shell.route.scroll().offset().y);
    assert_eq!(top, px(0.0));
}

#[gpui::test]
fn back_from_the_file_shows_the_same_place_of_the_study(cx: &mut TestAppContext) {
    let (shell, _, cx) = with_file(SHOP, cx);
    go_to("Look at the file", cx);
    let place = shell.read_with(cx, |shell, _| shell.route.scroll().offset().y);
    press_keys("enter", cx);
    press_keys("alt-left", cx);
    let after = shell.read_with(cx, |shell, _| shell.route.scroll().offset().y);
    assert_eq!(place, after);
    assert_ne!(focused(cx), "Look at the file");
    assert!(has_button(APPROVE, cx));
}

#[gpui::test]
fn the_file_of_the_shop_has_no_open_question(cx: &mut TestAppContext) {
    let (_, page, cx) = with_file(SHOP, cx);
    let file = page.read_with(cx, |page, _| page.file().cloned()).unwrap();
    let open = file.findings.iter().filter(|view| is_open(view));
    assert_eq!(
        open.map(|view| &view.finding).collect::<Vec<_>>(),
        [] as [&Finding; 0]
    );
}

/// A study with more parts than one page of numbers has.
fn wide_study() -> Study {
    let mut study = Example::asked();
    let Analysis::Benchmark { measures } = &mut study.analysis else {
        panic!("the study is a comparison");
    };
    for extra in 0..2 {
        let (mut field, mut measure) = (study.fields[1].clone(), measures[1].clone());
        field.id = format!("extra_{extra}");
        field.label = format!("Extra {extra}");
        measure.field.clone_from(&field.id);
        study.fields.push(field);
        measures.push(measure);
    }
    study
}

/// A file with every number of the wide study, and another kind each day.
fn wide_file() -> String {
    let kinds = Example::asked().segments.remove(0).levels;
    let names = "Fecha;Gasto por cliente;Clientes;Extra 0;Extra 1;Tipo de tienda";
    let mut rows = vec![names.to_owned()];
    let first = date(2025, 1, 1);
    for (day, date) in first.series(1.day()).take(365).enumerate() {
        let (kind, number) = (&kinds[day % kinds.len()].label, 100 + day * 7 % 60);
        let (one, other) = (number + 5, 20 + day % 9);
        rows.push(format!("{date};{number}.50;{number};{one};{other};{kind}"));
    }
    rows.join("\n")
}

#[gpui::test]
fn the_other_parts_come_with_a_press_and_none_is_forgotten(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (_, cx) = wide_page(&folder, cx);
    unfold(LEAVES, cx);
    // The list has one line for each part, and one table is in sight.
    let parts = |cx: &mut VisualTestContext| {
        let tree = tree(cx);
        let list = inside(&tree, words::parts_list(Language::En));
        let names: Vec<&str> = list.lines().skip(1).collect();
        assert!(
            names
                .iter()
                .enumerate()
                .all(|(at, name)| !names[..at].contains(name)),
            "{names:?}"
        );
        let tables = named("Table", &tree);
        assert_eq!(tables.len(), 1, "{tables:?}");
        assert!(names.contains(&&*tables[0]), "{tables:?}: {names:?}");
        (names.len(), tables[0].clone())
    };
    let (count, first) = parts(cx);
    assert_eq!(count, 12);
    let unseen = words::unseen_parts(Language::En, 4);
    assert!(spoken(cx).contains(&*unseen), "{unseen}");
    answer("Show more parts", cx);
    // The first of the new parts shows its table.
    let (count, new) = parts(cx);
    assert_eq!(count, 16);
    assert_ne!(first, new);
    assert!(!spoken(cx).contains("with data of yours"));
    assert!(!has_button("Show more parts", cx));
}

/// The page of the wide study, back from the page of its file.
fn wide_page<'a>(
    folder: &Folder,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let path = written(folder, "ancho.csv", wide_file().as_bytes());
    let core = Example::new(Start::Usual, Preferences::default()).asking(wide_study());
    let (shell, cx) = with_core(core, cx);
    shell.update(cx, |shell, cx| {
        shell.open(View::Study(Example::undecided()), cx)
    });
    cx.run_until_parked();
    go_to("Connect a file", cx);
    choose(Some(path), cx);
    press_keys("alt-left", cx);
    (shell, cx)
}

/// The mistake: the button is in the side panel, and the reason why it did nothing is at the top of a page that is not at its top.
#[gpui::test]
fn an_approval_that_fails_says_so_beside_its_button(cx: &mut TestAppContext) {
    let (shell, _, cx) = with_file(SHOP, cx);
    cx.update(|_, cx| cx.global::<Work>().refuse(Fault::Unreachable));
    answer(APPROVE, cx);
    assert_eq!(situation(&shell, cx), Situation::Proposed);
    // The exact text is the last thing of the main column, so what comes after it is beside the buttons.
    let problem = faults::fault(Language::En, &Fault::Unreachable).lines();
    let said = in_order(&tree(cx));
    let place = |text: &str| said.iter().position(|part| part == text);
    let end = place(words::definition(Language::En)).expect("the page has its exact text");
    let place = place(&problem).expect("the page says the problem");
    assert!(place > end, "{said:?}");
    // The next try works.
    answer(APPROVE, cx);
    assert_eq!(situation(&shell, cx), Situation::Approved);
    assert!(!spoken(cx).contains(&*problem));
}

#[gpui::test]
fn another_file_takes_the_problem_of_the_last_decision_away(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (_, cx) = wide_page(&folder, cx);
    cx.update(|_, cx| cx.global::<Work>().refuse(Fault::Unreachable));
    answer(APPROVE, cx);
    let problem = faults::fault(Language::En, &Fault::Unreachable).lines();
    assert!(spoken(cx).contains(&*problem));
    unfold(words::stays(Language::En), cx);
    go_to(file_texts::other(Language::En), cx);
    choose(
        Some(written(&folder, "otro.csv", wide_file().as_bytes())),
        cx,
    );
    press_keys("alt-left", cx);
    assert!(!spoken(cx).contains(&*problem));
}

#[gpui::test]
fn a_file_that_opens_late_does_not_take_the_person_back(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (shell, cx) = wide_page(&folder, cx);
    unfold(words::stays(Language::En), cx);
    go_to(file_texts::other(Language::En), cx);
    press("choose-file", cx);
    cx.simulate_path_prompt_response(|_| Some(vec![folder.join("ancho.csv")]));
    // The person goes to another place before the file is open.
    shell.update(cx, |shell, cx| shell.open(View::Groups, cx));
    cx.run_until_parked();
    assert_eq!(view_of(&shell, cx), View::Groups);
}

#[gpui::test]
fn before_the_decision_the_page_says_who_asks_what_and_from_which_file(cx: &mut TestAppContext) {
    let (_, page, cx) = with_file(SHOP, cx);
    let en = Language::En;
    let study = page.read_with(cx, |page, _| page.study().cloned()).unwrap();

    let people = unfold(words::people(en), cx);
    let names = study.asked.clone().unwrap();
    assert!(!names.is_empty());
    for text in [&study.group_name, &study.server] {
        assert!(people.contains(text.as_str()), "{text}: {people}");
    }
    // A name stands alone, so the page never says which organization has not decided.
    for name in &names {
        assert!(people.lines().any(|line| line == name), "{name}: {people}");
    }

    let asked = unfold(words::asked(en), cx);
    for field in &study.content.fields {
        let mark = if field.commercial {
            words::commercial(en)
        } else {
            words::not_commercial(en)
        };
        for text in [field.label.as_str(), field.meaning.as_str(), mark] {
            assert!(asked.contains(text), "{text}: {asked}");
        }
    }
    let stays = unfold(words::stays(en), cx);
    assert!(stays.contains(SHOP), "{stays}");
    for segment in &study.content.segments {
        assert!(asked.contains(&segment.label), "{asked}");
        for level in &segment.levels {
            assert!(asked.contains(&level.label), "{}: {asked}", level.label);
        }
        assert!(stays.contains(&segment.label), "{stays}");
    }
    for field in &study.content.fields {
        assert!(stays.contains(&field.label), "{stays}");
    }
}

#[gpui::test]
fn one_row_is_open_at_a_time_and_its_line_stays(cx: &mut TestAppContext) {
    let (_, page, cx) = with_file(SHOP, cx);
    let en = Language::En;
    let study = page.read_with(cx, |page, _| page.study().cloned()).unwrap();
    let rule = "Accepts from";
    // A closed row has the facts of this study in one line, and not the rules of a number.
    let closed = inside(&tree(cx), words::asked(en));
    assert!(closed.contains(&study.content.fields[0].label), "{closed}");
    assert!(!closed.contains(rule), "{closed}");
    let open = unfold(words::asked(en), cx);
    assert!(open.contains(rule), "{open}");
    assert!(open.contains(&study.content.fields[0].label), "{open}");
    // Another row closes the first one.
    let people = unfold(words::people(en), cx);
    assert!(people.contains(&study.server), "{people}");
    let closed = inside(&tree(cx), words::asked(en));
    assert!(!closed.contains(rule), "{closed}");
}
