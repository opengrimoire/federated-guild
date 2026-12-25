//! A server and simulated organizations inside one program, for the desktop app to work with.
//!
//! The organizations use the same code as real ones: they join with an invitation, connect a file, approve, and take part in the sums. Only their files are synthetic, and nobody looks at their decisions.

use std::path::{Path, PathBuf};
use std::time::Duration;

use guild_compute::Table;
use guild_data::{DataFile, Keep, Mapping, Need, connect, suggest};
use guild_member::{Network, Runtime, Snapshot, StudyState, VaultKey, system_clock};
use guild_protocol::GroupId;
use guild_server::config::{Config, Creation, Limits};
use guild_study::Study;
use jiff::civil::Date;
use tokio::net::TcpStream;
use tokio::task::JoinHandle;

use crate::federation::{Result, free_address};
use crate::{Organization, Scenario};

/// The code that this server asks for before it creates a group.
pub const CODE: &str = "demonstration";
/// All organizations come from the same address.
const REQUESTS: u32 = 1_000_000;
const PAUSE: Duration = Duration::from_millis(50);

/// The server.
pub struct Town {
    /// The address for the members.
    pub address: String,
    server: JoinHandle<()>,
}

impl Town {
    /// Starts a server that only this computer reaches, and waits until it answers.
    ///
    /// # Errors
    ///
    /// Fails when there is no free port.
    pub async fn start(folder: &Path) -> Result<Self> {
        // The members sign the address, so it must be known before the server starts.
        let listen = free_address()?;
        let address = format!("http://{listen}/");
        let config = Config {
            listen,
            address: address.parse()?,
            database: folder.join("server.db"),
            creation: Creation::Code(CODE.to_owned()),
            behind_proxy: false,
            tls: None,
            limits: Limits {
                burst: REQUESTS,
                ..Limits::default()
            },
        };
        let server = tokio::spawn(async move {
            if let Err(error) = guild_server::serve(config, std::future::pending()).await {
                eprintln!("The server ended: {error}");
            }
        });
        let town = Self { address, server };
        while TcpStream::connect(listen).await.is_err() {
            if town.server.is_finished() {
                return Err("the server did not start".into());
            }
            tokio::time::sleep(PAUSE).await;
        }
        Ok(town)
    }
}

impl Drop for Town {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// An organization that approves every study that fits its file.
pub struct Neighbor {
    runtime: Runtime<Network>,
    file: Vec<u8>,
}

impl Neighbor {
    /// Creates the installation of an organization in an own folder.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be used.
    pub async fn new(folder: PathBuf, file: Vec<u8>) -> Result<Self> {
        std::fs::create_dir_all(&folder)?;
        let key = VaultKey::random(&mut guild_secagg::system_random());
        let network = Network::new(None)?;
        let database = folder.join("member.db");
        let runtime = Runtime::open(&database, &key, network, system_clock()).await?;
        Ok(Self { runtime, file })
    }

    /// Accepts an invitation.
    ///
    /// # Errors
    ///
    /// Fails when the invitation is not valid.
    pub async fn join(&self, invitation: &str) -> Result<GroupId> {
        Ok(self.runtime.join(invitation).await?)
    }

    /// Whether its file did not fit a study.
    ///
    /// # Errors
    ///
    /// Fails when its folder cannot be read.
    pub async fn has_declined(&self) -> Result<bool> {
        let studies = self.runtime.studies().await?;
        Ok(studies
            .iter()
            .any(|study| study.state == Some(StudyState::Declined)))
    }

    /// Does everything that is possible now.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer.
    pub async fn act(&self) -> Result<()> {
        for study in self.runtime.studies().await? {
            let is_new = study.state == Some(StudyState::Proposed);
            if !is_new || system_clock()() >= study.approval_end {
                continue;
            }
            match snapshot(&self.file, &study.content) {
                Some(snapshot) => self.runtime.approve(&study.id, &snapshot).await?,
                None => self.runtime.decline(&study.id).await?,
            }
        }
        let report = self.runtime.poll().await?;
        match report.troubles.into_iter().next() {
            Some(trouble) => Err(trouble.error.into()),
            None => Ok(()),
        }
    }
}

/// The rows of a file for a study, when the first suggestion needs no change.
fn snapshot(file: &[u8], study: &Study) -> Option<Snapshot> {
    let file = DataFile::open(file, &Mapping::default().choices).ok()?;
    let mut mapping = suggest(&file, study, None).mapping;
    // The generator writes no row two times.
    mapping.equal_rows = Some(Keep::Keep);
    let connection = connect(&file, study, &mapping, None);
    let findings = connection.findings().to_vec();
    if findings
        .iter()
        .any(|finding| finding.need() == Need::Change)
    {
        return None;
    }
    let prepared = connection.confirm(&findings).ok()?;
    Table::new(study, prepared.rows.clone()).ok()?;
    Some(Snapshot {
        sources: prepared.sources,
        rows: prepared.rows,
    })
}

/// The file of an organization, with the lines from `first` to `last`.
pub fn file(organization: &Organization, scenario: Scenario, first: Date, last: Date) -> String {
    let segment = scenario.segment();
    let mut text = format!("Date,Branch,{}", segment.label);
    for label in scenario.labels() {
        text.push(',');
        text.push_str(label);
    }
    text.push('\n');
    let lines = organization.lines.iter();
    for line in lines.filter(|line| (first..=last).contains(&line.date)) {
        let category = &segment.levels[line.category].label;
        text.push_str(&format!("{},{},{category}", line.date, line.branch + 1));
        for value in &line.values {
            text.push(',');
            if let Some(value) = value {
                text.push_str(&format!("{value:.2}"));
            }
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests;
