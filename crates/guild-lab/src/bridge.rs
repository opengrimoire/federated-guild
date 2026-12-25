//! The commands of the desktop app as lines of text, so that a browser test drives the real interface with the real core.
//!
//! The test starts this program and is the only one that can write to it. Nothing listens on the network for it, and no release has it.

use std::path::PathBuf;
use std::sync::Arc;

use guild_app::{
    Answer, App, GroupId, NewGroup, NumbersWords, ProposalId, Result as Told, ResultWords, Setting,
    StudyDraft, Template,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::demo::{Demo, Settings};
use crate::federation::Result;

/// One call of the interface.
#[derive(Deserialize)]
struct Call {
    /// The answer has the same number.
    id: u64,
    /// What the person chooses in the dialog of this command. `None` closes the dialog.
    path: Option<PathBuf>,
    #[serde(flatten)]
    command: Command,
}

/// The commands of the desktop app that need no window.
#[derive(Deserialize)]
#[serde(tag = "command", content = "input", rename_all = "snake_case")]
enum Command {
    Preferences {},
    SaveSetting {
        setting: Setting,
    },
    About {},
    FollowOverview {},
    Look {},
    ReadInvitation {
        text: String,
    },
    Join {
        text: String,
    },
    CreateGroup {
        group: NewGroup,
    },
    Invite {
        group: GroupId,
        name: String,
    },
    Invitation {
        group: GroupId,
        name: String,
    },
    MakeCopy {},
    StartDraft {
        group: GroupId,
        template: Template,
    },
    CheckDraft {
        group: GroupId,
        draft: StudyDraft,
    },
    Propose {
        group: GroupId,
        draft: StudyDraft,
    },
    Study {
        study: ProposalId,
    },
    Decline {
        study: ProposalId,
    },
    Stop {
        study: ProposalId,
    },
    Start {
        study: ProposalId,
    },
    Withdraw {
        study: ProposalId,
    },
    SentNumbers {
        study: ProposalId,
        page: usize,
    },
    Result {
        study: ProposalId,
        page: usize,
    },
    ExportResult {
        study: ProposalId,
        words: ResultWords,
    },
    ExportNumbers {
        study: ProposalId,
        words: NumbersWords,
    },
    OpenFile {
        study: ProposalId,
    },
    File {
        study: ProposalId,
    },
    Answer {
        study: ProposalId,
        revision: u32,
        answer: Answer,
    },
    PlannedNumbers {
        study: ProposalId,
        revision: u32,
        page: usize,
    },
    Approve {
        study: ProposalId,
        revision: u32,
    },
}

fn value(told: Told<impl Serialize>) -> Told<Value, Value> {
    let read = |value| serde_json::to_value(value).unwrap_or(Value::Null);
    match told {
        Ok(answer) => Ok(read(&answer)),
        Err(fault) => Err(serde_json::to_value(fault).unwrap_or(Value::Null)),
    }
}

async fn answer(app: &App, command: Command, path: Option<PathBuf>) -> Told<Value, Value> {
    match command {
        Command::Preferences {} => value(Ok(app.preferences())),
        Command::SaveSetting { setting } => value(app.save_setting(setting)),
        Command::About {} => value(Ok(app.about())),
        // The lines of the overview come from their own task.
        Command::FollowOverview {} => value(app.follow().await.map(|_| ())),
        Command::Look {} => {
            app.look().await;
            Ok(Value::Null)
        }
        Command::ReadInvitation { text } => value(app.read_invitation(&text).await),
        Command::Join { text } => value(app.join(&text).await),
        Command::CreateGroup { group } => value(app.create_group(group).await),
        Command::Invite { group, name } => value(app.invite(&group, &name).await),
        Command::Invitation { group, name } => value(app.invitation(&group, &name).await),
        Command::MakeCopy {} => match path {
            Some(path) => value(app.make_copy(&path).await),
            None => Ok(Value::Null),
        },
        Command::StartDraft { group, template } => value(app.start_draft(&group, template).await),
        Command::CheckDraft { group, draft } => value(app.check_draft(&group, &draft).await),
        Command::Propose { group, draft } => value(app.propose(&group, &draft).await),
        Command::Study { study } => value(app.study(&study).await),
        Command::Decline { study } => value(app.decline(&study).await),
        Command::Stop { study } => value(app.stop(&study).await),
        Command::Start { study } => value(app.start(&study).await),
        Command::Withdraw { study } => value(app.withdraw(&study).await),
        Command::SentNumbers { study, page } => value(app.sent_numbers(&study, page).await),
        Command::Result { study, page } => value(app.result(&study, page).await),
        Command::ExportResult { study, words } => match path {
            Some(path) => value(app.export_result(&study, &path, words).await.map(|()| true)),
            None => Ok(json!(false)),
        },
        Command::ExportNumbers { study, words } => match path {
            Some(path) => value(
                app.export_numbers(&study, &path, words)
                    .await
                    .map(|()| true),
            ),
            None => Ok(json!(false)),
        },
        Command::OpenFile { study } => match path {
            Some(path) => value(app.open_file(&study, &path).await),
            None => Ok(Value::Null),
        },
        Command::File { study } => value(Ok(app.file(&study).await)),
        Command::Answer {
            study,
            revision,
            answer,
        } => value(app.answer(&study, revision, answer).await),
        Command::PlannedNumbers {
            study,
            revision,
            page,
        } => value(app.planned_numbers(&study, revision, page).await),
        Command::Approve { study, revision } => value(app.approve(&study, revision).await),
    }
}

/// Starts a demonstration and answers each line of the input until it ends.
///
/// # Errors
///
/// Fails when the demonstration cannot start.
pub async fn run(settings: Settings) -> Result<()> {
    let mut demo = Demo::start(settings).await?;
    let app = Arc::new(App::new(demo.options.clone()));
    let ready =
        json!({ "file": demo.file, "folder": demo.options.folder, "invitation": demo.invitation });
    println!("{ready}");

    let (lines, mut calls) = mpsc::unbounded_channel();
    // The input has no end while the test lives, so it needs its own thread.
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(|line| line.ok()) {
            if lines.send(line).is_err() {
                return;
            }
        }
    });
    // The work of the simulated organizations must not delay the answers.
    let own = Arc::clone(&app);
    let end = tokio::spawn(async move {
        while let Some(line) = calls.recv().await {
            let call: Call = match serde_json::from_str(&line) {
                Ok(call) => call,
                Err(error) => {
                    eprintln!("A call was not read: {error}: {line}");
                    continue;
                }
            };
            let app = Arc::clone(&own);
            tokio::spawn(async move {
                if matches!(call.command, Command::FollowOverview {}) {
                    follow(Arc::clone(&app));
                }
                let line = match answer(&app, call.command, call.path).await {
                    Ok(answer) => json!({ "id": call.id, "answer": answer }),
                    Err(fault) => json!({ "id": call.id, "fault": fault }),
                };
                println!("{line}");
            });
        }
    });
    let end = async {
        if let Err(error) = end.await {
            eprintln!("The bridge has a fault: {error}");
        }
    };
    demo.work(end).await;
    app.close().await;
    Ok(())
}

/// Writes the overview now and after each change.
fn follow(app: Arc<App>) {
    tokio::spawn(async move {
        let Ok(mut overview) = app.follow().await else {
            return;
        };
        loop {
            let line = json!({ "overview": *overview.borrow_and_update() });
            println!("{line}");
            if overview.changed().await.is_err() {
                return;
            }
        }
    });
}
