//! The program of a member without a screen. A folder holds its database and its key.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::str::FromStr;
use std::time::Duration;

use guild_member::{
    Folder, Lock, Network, Pace, Runtime, Snapshot, VaultKey, restore, system_clock,
};
use guild_protocol::{GroupId, ProposalId, hex};
use guild_study::Study;
use jiff::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;

const USAGE: &str = "\
Usage: guild-member <folder> <command> [options]

Every command:
  --certificate <file>          Also trust the certificates (PEM) in this file

Groups:
  create-group <server> <name>  Create a group on a server, and print its identifier
      --code-file <file>        The code that the server asks for
      --organization <name>     Take part in the group with this name
  invite <group> <name>         Print an invitation for one organization. It is a secret
  join <file>                   Answer the invitation in a file. The name - reads it from the input

Studies of an administrator:
  propose <group> <study file>  Propose a study, and print its identifier
      --approval-hours <n>      Time for the approval (168)
      --exchange-seconds <n>    Longest time for each exchange (86400)
  start <study>                 Start with the organizations that approved until now
  withdraw <study>              Withdraw a study that has not started

Studies of a member:
  approve <study> <data file>   Take part with these rows
  decline <study>               Do not take part
  stop <study>                  Stop the help in a study
  result <study>                Print the result
  sent <study>                  Print every number that left this computer for a study

Copy:
  copy <file>                   Write an encrypted copy of the folder, and print its key. Keep the key in another place
  restore <file> <key file>     Put a copy in a folder without groups. Do not use the old computer after it

Work:
  status                        Print groups and studies
  poll                          Do once everything that is possible now, and print the status
  run                           Do it until the program is stopped
      --idle-seconds <n>        Time between two looks when nothing runs (60)
      --active-seconds <n>      Time between two looks when a study runs (3)
";
/// The largest file that a command reads.
const FILE: u64 = 64 * 1024 * 1024;
const HOUR: i64 = 60 * 60;

type Failed = Box<dyn std::error::Error>;
type Result<T> = std::result::Result<T, Failed>;

fn main() -> ExitCode {
    let arguments: Vec<String> = match std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect()
    {
        Ok(arguments) => arguments,
        Err(_) => return fail("an argument is not valid text"),
    };
    match arguments.first().map(String::as_str) {
        Some("--help" | "-h") => return finish(print(USAGE.trim_end())),
        Some("--version" | "-V") => {
            return finish(print(concat!("guild-member ", env!("CARGO_PKG_VERSION"))));
        }
        _ => {}
    }
    let Some(command) = Command::parse(arguments) else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    finish(match runtime {
        Ok(runtime) => runtime.block_on(command.execute()),
        Err(error) => Err(error.into()),
    })
}

fn finish(result: Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(error),
    }
}

fn fail(error: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::FAILURE
}

/// Writes a line. A closed output is an error and not a panic.
fn print(text: &str) -> Result<()> {
    writeln!(std::io::stdout().lock(), "{text}")?;
    Ok(())
}

fn print_json(value: &impl Serialize) -> Result<()> {
    print(&serde_json::to_string_pretty(value)?)
}

/// Writes a line of the log.
fn log(text: impl std::fmt::Display) {
    eprintln!("{:.0} {text}", Timestamp::now());
}

struct Command {
    folder: String,
    name: String,
    values: Vec<String>,
    options: BTreeMap<String, String>,
}

impl Command {
    fn parse(arguments: Vec<String>) -> Option<Self> {
        let mut words = Vec::new();
        let mut options = BTreeMap::new();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            if let Some(name) = argument.strip_prefix("--") {
                let is_new = options.insert(name.to_owned(), arguments.next()?).is_none();
                if !is_new {
                    return None;
                }
            } else {
                words.push(argument);
            }
        }
        let mut words = words.into_iter();
        let command = Self {
            folder: words.next()?,
            name: words.next()?,
            values: words.collect(),
            options,
        };
        let (values, allowed): (usize, &[&str]) = match command.name.as_str() {
            "create-group" => (2, &["code-file", "organization"]),
            "propose" => (2, &["approval-hours", "exchange-seconds"]),
            "invite" | "approve" | "restore" => (2, &[]),
            "join" | "start" | "withdraw" | "decline" | "stop" | "result" | "sent" | "copy" => {
                (1, &[])
            }
            "status" | "poll" => (0, &[]),
            "run" => (0, &["idle-seconds", "active-seconds"]),
            _ => return None,
        };
        let is_allowed = |name: &String| name == "certificate" || allowed.contains(&name.as_str());
        (command.values.len() == values && command.options.keys().all(is_allowed))
            .then_some(command)
    }

    fn option(&self, name: &str) -> Option<&str> {
        self.options.get(name).map(String::as_str)
    }

    fn number<N: FromStr>(&self, name: &str, normal: N) -> Result<N> {
        self.option(name).map_or(Ok(normal), |text| {
            text.parse()
                .map_err(|_| format!("--{name} needs a number").into())
        })
    }

    fn group(&self) -> Result<GroupId> {
        self.values[0]
            .parse()
            .map_err(|_| "this is not the identifier of a group".into())
    }

    fn study(&self) -> Result<ProposalId> {
        self.values[0]
            .parse()
            .map_err(|_| "this is not the identifier of a study".into())
    }

    async fn execute(self) -> Result<()> {
        let folder = Folder::open(&self.folder)?;
        let mut rng = guild_secagg::system_random();
        let key = VaultKey::from_file(&folder.key(), &mut rng)?;
        if self.name == "restore" {
            let _lock = lock(&folder)?;
            let copy_key = VaultKey::from_text(&read_text(&self.values[1])?)
                .ok_or("the file does not have the key of a copy")?;
            return Ok(restore(&folder, Path::new(&self.values[0]), &copy_key, &key).await?);
        }
        let certificate = self.option("certificate").map(read).transpose()?;
        let network = Network::new(certificate.as_deref())?;
        let member = Runtime::open(&folder.database(), &key, network, system_clock()).await?;
        let result = self.work(&member, &folder).await;
        member.close().await;
        result
    }

    async fn work(&self, member: &Runtime<Network>, folder: &Folder) -> Result<()> {
        let values = &self.values;
        match self.name.as_str() {
            "create-group" => {
                let code = self.option("code-file").map(read_text).transpose()?;
                let organization = self.option("organization");
                let group = member
                    .create_group(&values[0], &values[1], code, organization)
                    .await?;
                print(&group.to_string())
            }
            "invite" => print(&member.invite(&self.group()?, &values[1]).await?),
            "join" => print(&member.join(&read_text(&values[0])?).await?.to_string()),
            "propose" => {
                let study: Study = read_json(&values[1])?;
                let hours: i64 = self.number("approval-hours", 168)?;
                let seconds = self.number("exchange-seconds", 24 * 60 * 60)?;
                let end = system_clock()().saturating_add(hours.saturating_mul(HOUR));
                let study = member.propose(&self.group()?, study, end, seconds).await?;
                print(&study.to_string())
            }
            "start" => Ok(member.start(&self.study()?).await?),
            "withdraw" => Ok(member.withdraw(&self.study()?).await?),
            "approve" => {
                let snapshot: Snapshot = read_json(&values[1])?;
                Ok(member.approve(&self.study()?, &snapshot).await?)
            }
            "decline" => Ok(member.decline(&self.study()?).await?),
            "stop" => Ok(member.stop(&self.study()?).await?),
            "result" => {
                let result = member.result(&self.study()?).await?;
                print_json(&result.ok_or("this study has no result here")?)
            }
            "sent" => {
                let sent = member.disclosure(&self.study()?).await?;
                print_json(&sent.ok_or("no number left for this study")?)
            }
            "copy" => {
                let key = member.copy(folder.path(), Path::new(&values[0])).await?;
                print(&key.to_text())
            }
            "status" => print_status(member).await,
            "poll" => {
                let _lock = lock(folder)?;
                poll(member).await?;
                print_status(member).await
            }
            _ => self.run(member, folder).await,
        }
    }

    async fn run(&self, member: &Runtime<Network>, folder: &Folder) -> Result<()> {
        let idle = Duration::from_secs(self.number("idle-seconds", 60)?);
        let active = Duration::from_secs(self.number("active-seconds", 3)?);
        let _lock = lock(folder)?;
        log("runs");
        let work = async {
            loop {
                let pause = match poll(member).await? {
                    Pace::Active => active,
                    Pace::Idle => idle,
                };
                tokio::time::sleep(pause).await;
            }
        };
        tokio::select! {
            result = work => result,
            result = stopped() => {
                log("ends");
                Ok(result?)
            }
        }
    }
}

/// Makes sure that only one program does the work of a folder.
fn lock(folder: &Folder) -> Result<Lock> {
    folder
        .lock()?
        .ok_or_else(|| "this folder already runs".into())
}

async fn print_status(member: &Runtime<Network>) -> Result<()> {
    print_json(&serde_json::json!({
        "identity": hex::encode(member.identity().0),
        "groups": member.groups().await?,
        "studies": member.studies().await?,
    }))
}

async fn poll(member: &Runtime<Network>) -> Result<Pace> {
    let report = member.poll().await?;
    for trouble in report.troubles {
        match trouble.study {
            Some(study) => log(format_args!("study {study}: {}", trouble.error)),
            None => log(format_args!("group {}: {}", trouble.group, trouble.error)),
        }
    }
    Ok(report.pace)
}

fn read(path: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if path == "-" {
        std::io::stdin().lock().take(FILE).read_to_end(&mut bytes)?;
        return Ok(bytes);
    }
    let file = File::open(Path::new(path))?;
    if file.metadata()?.len() > FILE {
        return Err("the file is too large".into());
    }
    file.take(FILE).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn read_text(path: &str) -> Result<String> {
    let text = String::from_utf8(read(path)?).map_err(|_| "the file is not text")?;
    Ok(text.trim().to_owned())
}

fn read_json<T: DeserializeOwned>(path: &str) -> Result<T> {
    Ok(serde_json::from_slice(&read(path)?)?)
}

/// Waits until the system or a person stops the program.
async fn stopped() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate())?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => result,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}
