//! A local group with simulated organizations, so that one person can try the complete path alone.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use guild_app::{Answer, App, GroupId, KeyPlace, NewGroup, Options, ProposalId, Template};
use guild_data::{Keep, Need};
use guild_member::system_clock;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};

use crate::federation::{Failed, Result};
use crate::town::{CODE, Neighbor, Town, file};
use crate::{Plan, Scenario};

/// The supported size of a group, with the person.
const ORGANIZATIONS: usize = 20;
/// A neighbor whose file does not fit declines, and the study starts without it.
const ENOUGH: u32 = 15;
/// The files start here, so each organization has a complete year for any recent study.
const MONTHS_OF_A_FILE: i32 = 24;
const PAUSE: Duration = Duration::from_secs(1);
/// More answers than a file of a scenario can need.
const ANSWERS: usize = 20;

/// Who the person is in the group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Somebody else made the group and asks the question.
    Member,
    /// The group exists, and the person asks the question.
    Administrator,
}

impl Role {
    /// Reads the name of a role.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "member" => Some(Self::Member),
            "administrator" => Some(Self::Administrator),
            _ => None,
        }
    }
}

/// What the person tries.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// The organizations of the group.
    pub scenario: Scenario,
    /// The place of the person.
    pub role: Role,
    /// The start of all random numbers.
    pub seed: u64,
}

/// The words of a study about one scenario.
struct Question {
    template: Template,
    title: &'static str,
    purpose: &'static str,
    field: &'static str,
    group: &'static str,
    organization: &'static str,
}

const fn question(scenario: Scenario) -> Question {
    match scenario {
        Scenario::Region => Question {
            template: Template::Spend,
            title: "How much does each customer spend?",
            purpose: "See if the spend for each customer in my business is usual for its sector",
            field: "spend",
            group: "Tourism of the region",
            organization: "Business",
        },
        Scenario::Shops => Question {
            template: Template::Spend,
            title: "How large is the average ticket?",
            purpose: "See in which categories my shops sell less in each ticket than others",
            field: "ticket",
            group: "Independent shops",
            organization: "Shop",
        },
        Scenario::Offices => Question {
            template: Template::Days,
            title: "How long does each procedure take?",
            purpose: "Find the procedures where other municipalities answer sooner",
            field: "days",
            group: "Municipal offices",
            organization: "Municipality",
        },
    }
}

/// A folder that ends with the demonstration.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!("The folder {} stays: {error}", self.0.display());
        }
    }
}

/// The organization that made the group, when it is not the person.
struct Host {
    app: App,
    group: GroupId,
    file: PathBuf,
    has_asked: bool,
}

/// The server, the simulated organizations, and what the person needs.
pub struct Demo {
    settings: Settings,
    neighbors: Vec<Neighbor>,
    host: Option<Host>,
    /// How the app of the person starts.
    pub options: Options,
    /// The file of the person.
    pub file: PathBuf,
    /// The text to join the group. An administrator needs none.
    pub invitation: Option<String>,
    _town: Town,
    // The last field, because everything above uses the folder.
    _folder: Folder,
}

impl Demo {
    /// Starts the server and lets every organization join except the person.
    ///
    /// # Errors
    ///
    /// Fails when the server or an organization cannot start.
    pub async fn start(settings: Settings) -> Result<Self> {
        static LAST: AtomicUsize = AtomicUsize::new(0);
        let number = LAST.fetch_add(1, Ordering::Relaxed);
        let name = format!("federated-guild-demo-{}-{number}", std::process::id());
        let folder = Folder(std::env::temp_dir().join(name));
        std::fs::create_dir(&folder.0)?;
        let words = question(settings.scenario);
        let now = Timestamp::from_second(system_clock()())?;
        let today = TimeZone::UTC.to_datetime(now).date();
        let mut files = files(settings, today)?.into_iter();
        let mut next = || files.next().ok_or("an organization has no file");

        let own = format!("Your {}", words.organization.to_lowercase());
        let file = folder.0.join(format!("{own}.csv"));
        std::fs::write(&file, next()?)?;
        let options = options(&folder.0, "you");

        let town = Town::start(&folder.0).await?;
        let is_host = settings.role == Role::Administrator;
        let first = format!("{} 1", words.organization);
        let app = App::new(match settings.role {
            Role::Administrator => options.clone(),
            Role::Member => self::options(&folder.0, "host"),
        });
        let group = app
            .create_group(NewGroup {
                server: town.address.clone(),
                name: words.group.to_owned(),
                organization: Some(if is_host { own.clone() } else { first }),
                code: Some(CODE.to_owned()),
            })
            .await
            .map_err(failed)?;
        let host = if is_host {
            None
        } else {
            let file = folder.0.join("host.csv");
            std::fs::write(&file, next()?)?;
            Some(file)
        };

        let mut neighbors = Vec::new();
        for (number, data) in files.enumerate() {
            let name = format!("{} {}", words.organization, number + 2);
            let invitation = app.invite(&group, &name).await.map_err(failed)?;
            let place = folder.0.join(format!("neighbor {number}"));
            let neighbor = Neighbor::new(place, data.into_bytes()).await?;
            neighbor.join(&invitation).await?;
            neighbors.push(neighbor);
        }
        let (host, invitation) = match host {
            Some(file) => {
                let invitation = app.invite(&group, &own).await.map_err(failed)?;
                let host = Host {
                    app,
                    group,
                    file,
                    has_asked: false,
                };
                (Some(host), Some(invitation))
            }
            None => {
                app.close().await;
                (None, None)
            }
        };
        Ok(Self {
            settings,
            neighbors,
            host,
            options,
            file,
            invitation,
            _town: town,
            _folder: folder,
        })
    }

    /// Lets the simulated organizations work until `end`.
    pub async fn work(&mut self, end: impl Future<Output = ()>) {
        tokio::pin!(end);
        loop {
            tokio::select! {
                () = &mut end => return,
                () = self.turn() => {}
            }
        }
    }

    async fn turn(&mut self) {
        for neighbor in &self.neighbors {
            if let Err(error) = neighbor.act().await {
                eprintln!("An organization has a problem: {error}");
            }
        }
        let mut declined = 0;
        for neighbor in &self.neighbors {
            declined += usize::from(matches!(neighbor.has_declined().await, Ok(true)));
        }
        if let Some(host) = &mut self.host
            && let Err(error) = host.act(self.settings.scenario, declined).await
        {
            eprintln!("The administrator has a problem: {error}");
        }
        tokio::time::sleep(PAUSE).await;
    }

    /// What the person can do, for the terminal.
    pub fn help(&self) -> String {
        let file = self.file.display();
        let end =
            "The other organizations decide alone. Close the app to end and remove all this data.";
        match &self.invitation {
            Some(invitation) => format!(
                "Join the group with this invitation:\n\n{invitation}\n\nA study arrives in less than a minute. Connect this file to it:\n\n{file}\n\n{end}"
            ),
            None => {
                let words = question(self.settings.scenario);
                let segment = self.settings.scenario.segment();
                let levels: Vec<&str> = segment
                    .levels
                    .iter()
                    .map(|level| level.label.as_str())
                    .collect();
                let field = self.settings.scenario.field(words.field);
                format!(
                    "You administer the group \"{}\". Propose a study with the words of the files, so that the other organizations can answer:\n\n  Number: {}\n  Category: {}\n  Its values: {}\n\nYour own file:\n\n{file}\n\n{end}",
                    words.group,
                    field.map(|field| field.label).unwrap_or_default(),
                    segment.label,
                    levels.join(", "),
                )
            }
        }
    }
}

impl Host {
    /// Asks the question when everybody is in the group, takes part in it, and starts it when only the ones that `declined` are missing.
    async fn act(&mut self, scenario: Scenario, declined: usize) -> Result<()> {
        let overview = self.app.follow().await.map_err(failed)?;
        let is_complete = overview
            .borrow()
            .groups
            .iter()
            .any(|group| group.members.len() == ORGANIZATIONS);
        if is_complete && !self.has_asked {
            let study = self.ask(scenario).await?;
            self.has_asked = true;
            take_part(&self.app, &study, &self.file).await?;
        }
        let ready = overview.borrow().studies.iter().find_map(|study| {
            let approvals = usize::try_from(study.approvals?).ok()?;
            let is_ready = study.can_start && approvals + declined >= ORGANIZATIONS;
            is_ready.then_some(study.id)
        });
        if let Some(study) = ready {
            self.app.start(&study).await.map_err(failed)?;
        }
        self.app.look().await;
        Ok(())
    }

    async fn ask(&self, scenario: Scenario) -> Result<ProposalId> {
        let words = question(scenario);
        let field = scenario.field(words.field).ok_or("no such number")?;
        let draft = self.app.start_draft(&self.group, words.template).await;
        let mut draft = draft.map_err(failed)?;
        draft.title = words.title.to_owned();
        draft.purpose = words.purpose.to_owned();
        draft.min_group = ENOUGH;
        for measure in &mut draft.measures {
            measure.label.clone_from(&field.label);
            measure.meaning.clone_from(&field.meaning);
            measure.unit.clone_from(&field.unit);
        }
        let segment = scenario.segment();
        for place in &mut draft.segments {
            place.label.clone_from(&segment.label);
            place.levels = segment.levels.iter().map(|it| it.label.clone()).collect();
        }
        let study = self.app.propose(&self.group, &draft).await;
        study.map_err(failed)
    }
}

/// Connects a file, accepts what the app found, and approves.
async fn take_part(app: &App, study: &ProposalId, path: &Path) -> Result<()> {
    let view = app.open_file(study, path).await.map_err(failed)?;
    // The generator writes no row two times.
    let keep = Answer::EqualRows { keep: Keep::Keep };
    let mut view = app
        .answer(study, view.revision, keep)
        .await
        .map_err(failed)?;
    for _ in 0..ANSWERS {
        let open = view
            .findings
            .iter()
            .find(|finding| finding.need == Need::Confirm && !finding.is_confirmed);
        let Some(open) = open else { break };
        let answer = Answer::Confirm {
            finding: open.finding.clone(),
        };
        view = app
            .answer(study, view.revision, answer)
            .await
            .map_err(failed)?;
    }
    app.approve(study, view.revision).await.map_err(failed)
}

/// A fault of the app has no sentence, because the sentences are in the interface.
fn failed(fault: guild_app::Fault) -> Failed {
    format!("{fault:?}").into()
}

fn options(folder: &Path, name: &str) -> Options {
    Options {
        folder: folder.join(name),
        key: KeyPlace::File,
        certificate: None,
    }
}

/// The files of all organizations until today. The first one has no difficulty, and it is for the person.
fn files(settings: Settings, today: Date) -> Result<Vec<String>> {
    let first = today
        .first_of_month()
        .checked_sub(MONTHS_OF_A_FILE.months())?;
    let plan = Plan {
        scenario: settings.scenario,
        seed: settings.seed,
        organizations: ORGANIZATIONS,
        months: Plan::months_until(today),
        difference: 0.3,
    };
    let organizations = plan.generate();
    let texts = organizations.iter().rev();
    Ok(texts
        .map(|organization| file(organization, settings.scenario, first, today))
        .collect())
}

/// Starts the desktop app at `program` in a new group and returns when a person closes it.
///
/// # Errors
///
/// Fails when the group or the app cannot start.
pub async fn run(settings: Settings, program: &Path) -> Result<()> {
    let mut demo = Demo::start(settings).await?;
    println!("{}", demo.help());
    let mut app = Command::new(program)
        .arg("--data")
        .arg(&demo.options.folder)
        .arg("--key-in-file")
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| format!("The app {} did not start: {error}", program.display()))?;
    let end = async {
        loop {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {
                    // The app can have ended alone, because a terminal sends it the same signal.
                    let _ = app.kill();
                    break;
                }
                () = tokio::time::sleep(PAUSE) => {}
            }
            if !matches!(app.try_wait(), Ok(None)) {
                break;
            }
        }
    };
    demo.work(end).await;
    app.wait()?;
    Ok(())
}
