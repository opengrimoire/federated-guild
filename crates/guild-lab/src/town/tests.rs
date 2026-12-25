//! The complete path of a person through the desktop app, with a real server and without a window.

use std::path::{Path, PathBuf};
use std::time::Duration;

use guild_app::{
    Answer, App, DraftProblem, Fault, Flaw, KeyPlace, NewGroup, NumbersWords, Options, ResultPage,
    ResultWords, Situation, Spot, StudyDraft, Template,
};
use guild_data::Need;
use guild_protocol::ProposalId;
use jiff::civil::date;

use super::{CODE, Neighbor, Town, file};
use crate::{Plan, Scenario};

/// Three people with the app, and enough simulated organizations for a visible result.
const PEOPLE: usize = 3;
const NEIGHBORS: usize = 3;
const PAUSE: Duration = Duration::from_millis(100);
const ROUNDS: usize = 600;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("guild-lab-{name}-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(folder: &Path, name: &str) -> App {
    App::new(Options {
        folder: folder.join(name),
        key: KeyPlace::File,
        certificate: None,
    })
}

/// Fills a template as a person would do it.
fn fill(draft: &mut StudyDraft) {
    draft.title = "Average ticket by category".to_owned();
    draft.purpose = "See how my average ticket compares with other shops".to_owned();
    let measure = &mut draft.measures[0];
    measure.label = "Average ticket".to_owned();
    measure.meaning = "Sales of the day divided by the number of tickets".to_owned();
    measure.unit = "MXN".to_owned();
    let segment = &mut draft.segments[0];
    segment.label = "Category".to_owned();
    segment.levels = ["Food", "Clothing", "Home", "Personal care"]
        .map(str::to_owned)
        .into();
}

fn result_words() -> ResultWords {
    let word = |text: &str| text.to_owned();
    ResultWords {
        period: word("Period"),
        measure: word("Number"),
        unit: word("Unit"),
        organizations: word("Organizations"),
        rows: word("Rows"),
        all_rows: word("Average of all rows"),
        by_organization: word("Average of the organizations"),
        deviation: word("Standard deviation"),
        own: word("My average"),
        difference: word("My difference"),
        own_rows: word("My rows"),
    }
}

fn numbers_words() -> NumbersWords {
    let word = |text: &str| text.to_owned();
    NumbersWords {
        study: word("Study"),
        title: word("Title"),
        group: word("Group"),
        server: word("Server"),
        first_sent: word("First sent"),
        last_sent: word("Last sent"),
        period: word("Period"),
        measure: word("Number"),
        unit: word("Unit"),
        counted: word("Counted"),
        has_data: word("Has data"),
        rows: word("Rows"),
        sum: word("Sum"),
        squares: word("Sum of squares"),
        average: word("Average"),
        average_square: word("Average squared"),
    }
}

/// Connects a file, accepts what the app found, looks at the numbers and approves.
async fn take_part(app: &App, study: &ProposalId, path: &Path) {
    let first = app.open_file(study, path).await.unwrap();
    let mut view = app.open_file(study, path).await.unwrap();
    // The window of the first file cannot approve the second one, even when the person did nothing in between.
    let other = app.approve(study, first.revision).await;
    assert_eq!(other, Err(Fault::Changed));
    for _ in 0..20 {
        let open = view
            .findings
            .iter()
            .find(|finding| finding.need == Need::Confirm && !finding.is_confirmed);
        let Some(open) = open else { break };
        let answer = Answer::Confirm {
            finding: open.finding.clone(),
        };
        view = app.answer(study, view.revision, answer).await.unwrap();
    }
    assert!(view.is_ready, "{:?}", view.findings);
    // An old window cannot approve.
    let old = app.approve(study, view.revision - 1).await;
    assert_eq!(old, Err(Fault::Changed));
    let page = app.planned_numbers(study, view.revision, 0).await.unwrap();
    assert!(page.with_data > 0);
    app.approve(study, view.revision).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_group_goes_from_the_first_invitation_to_an_exported_result() {
    let folder = Folder::new("path");
    let town = Town::start(&folder.0).await.unwrap();
    let plan = Plan {
        scenario: Scenario::Shops,
        seed: 7,
        organizations: PEOPLE + NEIGHBORS,
        months: 60,
        difference: 0.3,
    };
    let files: Vec<PathBuf> = plan
        .generate()
        .iter()
        .enumerate()
        .map(|(number, organization)| {
            let first = date(2025, 1, 1);
            let text = file(organization, plan.scenario, first, date(2026, 12, 31));
            let path = folder.0.join(format!("shop {number}.csv"));
            std::fs::write(&path, text).unwrap();
            path
        })
        .collect();

    // The first person creates the group and invites the others.
    let people: Vec<App> = (0..PEOPLE)
        .map(|number| app(&folder.0, &format!("person {number}")))
        .collect();
    let group = NewGroup {
        server: town.address.clone(),
        name: "Shops of the old town".to_owned(),
        organization: Some("Shop 0".to_owned()),
        code: Some(CODE.to_owned()),
    };
    let wrong = NewGroup {
        code: Some("another".to_owned()),
        ..group.clone()
    };
    let refused = people[0].create_group(wrong).await;
    assert_eq!(refused, Err(Fault::Refused));
    let group = people[0].create_group(group).await.unwrap();
    for (number, person) in people.iter().enumerate().skip(1) {
        let name = format!("Shop {number}");
        let text = people[0].invite(&group, &name).await.unwrap();
        assert_eq!(people[0].invitation(&group, &name).await.unwrap(), text);
        let invited = person.read_invitation(&text).await.unwrap();
        assert_eq!(invited.name, "Shops of the old town");
        assert_eq!(invited.organization, name);
        assert_eq!(person.join(&text).await.unwrap(), group);
        // The same text does not work for somebody else.
        let stranger = app(&folder.0, &format!("stranger {number}"));
        assert!(stranger.join(&text).await.is_err());
    }
    let mut neighbors = Vec::new();
    for (number, path) in files.iter().enumerate().skip(PEOPLE) {
        let place = folder.0.join(format!("neighbor {number}"));
        let data = std::fs::read(path).unwrap();
        let neighbor = Neighbor::new(place, data).await.unwrap();
        let name = format!("Shop {number}");
        let text = people[0].invite(&group, &name).await.unwrap();
        neighbor.join(&text).await.unwrap();
        neighbors.push(neighbor);
    }

    let mut overviews = Vec::new();
    for person in &people {
        overviews.push(person.follow().await.unwrap());
    }
    let turn = async |neighbors: &[Neighbor]| {
        for neighbor in neighbors {
            neighbor.act().await.unwrap();
        }
        for person in &people {
            person.look().await;
        }
        tokio::time::sleep(PAUSE).await;
    };
    for round in 0.. {
        assert!(round < ROUNDS, "the group is not complete");
        turn(&neighbors).await;
        let is_complete = |groups: &[guild_app::GroupView]| {
            groups
                .iter()
                .any(|group| group.members.len() == PEOPLE + NEIGHBORS)
        };
        if overviews.iter().all(|it| is_complete(&it.borrow().groups)) {
            break;
        }
    }

    // The administrator prepares a study, and the app says what is not right.
    let mut draft = people[0]
        .start_draft(&group, Template::Spend)
        .await
        .unwrap();
    let check = people[0].check_draft(&group, &draft).await.unwrap();
    let has = |spot, flaw| {
        let problems = check.problems.iter();
        problems
            .clone()
            .any(|it| it.spot == spot && it.flaw == flaw)
    };
    assert!(has(Spot::Title, Flaw::Text) && has(Spot::Measure { measure: 0 }, Flaw::Text));
    assert!(check.is_small);
    fill(&mut draft);
    draft.min_group = 5;
    let check = people[0].check_draft(&group, &draft).await.unwrap();
    assert_eq!(check.problems, []);
    assert_eq!(check.parts, 48);
    let mut large = draft.clone();
    large.min_group = check.members + 1;
    let check = people[0].check_draft(&group, &large).await.unwrap();
    assert!(matches!(
        check.problems[..],
        [DraftProblem {
            spot: Spot::Group,
            flaw: Flaw::Range { min: 5, .. }
        }]
    ));
    let mut recent = draft.clone();
    recent.last_period = recent.last_period.plus(1);
    let refused = people[0].propose(&group, &recent).await;
    assert_eq!(refused, Err(Fault::TooRecent));
    let refused = people[1].propose(&group, &draft).await;
    assert_eq!(refused, Err(Fault::NotAdministrator));
    let study = people[0].propose(&group, &draft).await.unwrap();

    // Each person decides. One organization does not answer, so the administrator does not wait for it.
    for round in 0.. {
        assert!(round < ROUNDS, "the study did not arrive");
        for person in &people {
            person.look().await;
        }
        tokio::time::sleep(PAUSE).await;
        if overviews.iter().all(|it| !it.borrow().studies.is_empty()) {
            break;
        }
    }
    people[2].open_file(&study, &files[2]).await.unwrap();
    people[2].decline(&study).await.unwrap();
    assert!(people[2].file(&study).await.is_none());
    for (person, path) in people.iter().zip(&files) {
        let page = person.study(&study).await.unwrap();
        assert_eq!(
            page.line.situation == Situation::Declined,
            path == &files[2]
        );
        assert_eq!(page.asked.unwrap().len(), PEOPLE + NEIGHBORS);
        take_part(person, &study, path).await;
    }
    for round in 0.. {
        assert!(round < ROUNDS, "nobody can start the study");
        turn(&neighbors[1..]).await;
        if overviews[0].borrow().studies[0].can_start {
            break;
        }
    }
    people[0].start(&study).await.unwrap();
    for round in 0.. {
        assert!(round < ROUNDS, "the study has no result");
        turn(&neighbors).await;
        let is_done = |situation| situation == Situation::Done;
        if overviews
            .iter()
            .all(|it| is_done(it.borrow().studies[0].situation))
        {
            break;
        }
    }

    // Everybody has the same numbers of the group, next to the own ones.
    let mut pages = Vec::new();
    for person in &people {
        let page = person.result(&study, 0).await.unwrap();
        // A part without any number has only its name.
        assert_eq!(page.parts.len() + page.hidden.len(), 4);
        pages.push(page);
    }
    let group_lines = |page: &ResultPage| {
        let lines = page.parts.iter().flat_map(|part| {
            let shown = part.lines.iter().filter(|line| line.group.is_some());
            shown.map(|line| (part.part.categories.clone(), line.period, line.group))
        });
        let mut lines: Vec<_> = lines.collect();
        lines.sort_by(|one, other| (&one.0, one.1).cmp(&(&other.0, other.1)));
        lines
    };
    assert!(!group_lines(&pages[0]).is_empty());
    for page in &pages {
        assert_eq!(group_lines(page), group_lines(&pages[0]));
        let mut lines = page.parts.iter().flat_map(|part| &part.lines);
        assert!(lines.any(|line| line.group.is_some() && line.own.is_some()));
    }

    // What left is still here, and both tables can be opened in another program.
    let page = people[1].study(&study).await.unwrap();
    assert_eq!(page.sent.len(), 2);
    assert_eq!(page.line.sent, page.sent.last().map(|sent| sent.moment));
    let participants = page.participants.unwrap();
    assert!(participants.contains(&"Shop 2".to_owned()));
    assert!(!participants.contains(&"Shop 3".to_owned()));
    let sent = people[1].sent_numbers(&study, 0).await.unwrap();
    assert!(sent.with_data > 0);
    let table = folder.0.join("result.csv");
    people[1]
        .export_result(&study, &table, result_words())
        .await
        .unwrap();
    let text = std::fs::read_to_string(&table).unwrap();
    assert_eq!(text.lines().count(), 49);
    people[1]
        .export_numbers(&study, &table, numbers_words())
        .await
        .unwrap();
    let text = std::fs::read_to_string(&table).unwrap();
    assert!(text.contains(&study.to_string()));
    let moment = page.sent.first().map(|sent| sent.moment).unwrap();
    let moment = jiff::Timestamp::from_second(moment).unwrap().to_string();
    assert!(text.lines().skip(1).all(|line| line.contains(&moment)));

    // A new computer goes on from a copy.
    let copy = folder.0.join("copy");
    let key = people[1].make_copy(&copy).await.unwrap();
    assert_eq!(people[0].restore(&copy, &key).await, Err(Fault::HasGroups));
    let other = app(&folder.0, "other computer");
    assert!(other.follow().await.unwrap().borrow().groups.is_empty());
    assert_eq!(
        other.restore(&copy, "no key").await,
        Err(Fault::WrongCopyKey)
    );
    other.restore(&copy, &key).await.unwrap();
    let overview = other.follow().await.unwrap();
    assert_eq!(overview.borrow().studies[0].situation, Situation::Done);
    assert_eq!(
        other.result(&study, 0).await.unwrap(),
        people[1].result(&study, 0).await.unwrap()
    );
}
