//! One server and many members as separate programs on this machine.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use guild_member::{Snapshot, StudyState};
use guild_protocol::Phase;
use guild_study::Study;
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair};
use serde_json::Value;

/// An error for the person who runs the laboratory.
pub type Failed = Box<dyn std::error::Error + Send + Sync>;
/// A result for the person who runs the laboratory.
pub type Result<T> = std::result::Result<T, Failed>;

/// How long a program can need to start.
const START: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(50);
/// Programs that work at the same time when the laboratory gives the turns.
const PARALLEL: usize = 4;
const HOST: &str = "localhost";

/// How the members reach the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// With TLS, as in a real group.
    Https,
    /// Without TLS and through a program that keeps every byte. Only for a search in the traffic.
    Recorded,
}

/// A group with its programs. The administrator is not one of the members.
pub struct Federation {
    folder: PathBuf,
    programs: PathBuf,
    address: String,
    listen: SocketAddr,
    line: Line,
    server: Option<Child>,
    /// Programs of members that run by themselves.
    running: Vec<Option<Child>>,
    members: usize,
    group: String,
}

/// A program that is not in the same folder as this one.
fn program(folder: &Path, name: &str) -> Result<PathBuf> {
    let path = folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("build {name} first: {} does not exist", path.display()).into())
    }
}

pub(crate) fn free_address() -> Result<SocketAddr> {
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?.local_addr()?)
}

/// Makes an authority and a certificate of the server that only this group uses.
fn write_certificates(folder: &Path) -> Result<()> {
    let mut authority = CertificateParams::new(Vec::new())?;
    // Windows takes a certificate with the name of its issuer for a self-signed one.
    authority
        .distinguished_name
        .push(DnType::CommonName, "Authority of the laboratory");
    authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let authority = CertifiedIssuer::self_signed(authority, KeyPair::generate()?)?;
    let key = KeyPair::generate()?;
    let mut server = CertificateParams::new(vec![HOST.to_owned()])?;
    server.distinguished_name.push(DnType::CommonName, HOST);
    let server = server.signed_by(&key, &authority)?;
    fs::write(folder.join("authority.pem"), authority.pem())?;
    fs::write(folder.join("server.pem"), server.pem())?;
    fs::write(folder.join("server.key"), key.serialize_pem())?;
    Ok(())
}

/// Copies one direction of a connection, and keeps a copy of it in a file.
fn record(mut from: TcpStream, mut to: TcpStream, file: &Path) -> std::io::Result<()> {
    let mut file = File::create(file)?;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let length = from.read(&mut buffer)?;
        if length == 0 {
            return to.shutdown(std::net::Shutdown::Write);
        }
        file.write_all(&buffer[..length])?;
        to.write_all(&buffer[..length])?;
    }
}

/// Starts a relay that ends with the laboratory. A server that is down looks like a closed connection.
fn start_recorder(listener: TcpListener, server: SocketAddr, folder: PathBuf) {
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    thread::spawn(move || {
        for member in listener.incoming().flatten() {
            let Ok(server) = TcpStream::connect(server) else {
                continue;
            };
            let (Ok(member_copy), Ok(server_copy)) = (member.try_clone(), server.try_clone())
            else {
                continue;
            };
            let number = NUMBER.fetch_add(1, Ordering::Relaxed);
            let sent = folder.join(format!("{number}-sent"));
            let received = folder.join(format!("{number}-received"));
            // A connection that breaks is normal here, because programs are killed.
            thread::spawn(move || record(member, server, &sent));
            thread::spawn(move || record(server_copy, member_copy, &received));
        }
    });
}

fn finish(command: &mut Command) -> Result<String> {
    let output = command.stdin(Stdio::null()).output()?;
    if output.status.success() {
        return Ok(String::from_utf8(output.stdout)?.trim().to_owned());
    }
    let error = String::from_utf8_lossy(&output.stderr);
    Err(format!("{command:?}: {}", error.trim()).into())
}

fn append(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

impl Federation {
    /// Starts a server, creates a group and lets `members` organizations join.
    ///
    /// # Errors
    ///
    /// Fails when a program does not exist or does not do its work.
    pub fn new(name: &str, members: usize, line: Line) -> Result<Self> {
        let programs = std::env::current_exe()?
            .parent()
            .ok_or("this program has no folder")?
            .to_owned();
        program(&programs, "guild-server")?;
        program(&programs, "guild-member")?;
        let folder = std::env::temp_dir().join(format!("guild-lab-{}-{name}", std::process::id()));
        for part in ["server", "traffic", "data"] {
            fs::create_dir_all(folder.join(part))?;
        }
        let listen = free_address()?;
        let address = match line {
            Line::Https => format!("https://{HOST}:{}", listen.port()),
            Line::Recorded => {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
                let address = format!("http://{}", listener.local_addr()?);
                start_recorder(listener, listen, folder.join("traffic"));
                address
            }
        };
        let mut federation = Self {
            folder,
            programs,
            address,
            listen,
            line,
            server: None,
            running: std::iter::repeat_with(|| None).take(members).collect(),
            members,
            group: String::new(),
        };
        federation.prepare_server()?;
        federation.start_server()?;
        let address = federation.address.clone();
        if line == Line::Https {
            federation.refuse_unknown_certificate(&address)?;
        }
        federation.group = federation.administrator(&["create-group", &address, "Laboratory"])?;
        for member in 0..members {
            let name = organization(member);
            let invitation = federation.administrator(&["invite", &federation.group, &name])?;
            let file = federation.folder.join("data").join("invitation");
            fs::write(&file, invitation)?;
            federation.member(member, &["join", &text(&file)?])?;
        }
        federation.administrator(&["poll"])?;
        federation.turn(&federation.everybody())?;
        Ok(federation)
    }

    fn prepare_server(&self) -> Result<()> {
        let folder = self.folder.join("server");
        let tls = match self.line {
            Line::Https => {
                write_certificates(&folder)?;
                "[tls]\ncertificate = \"server.pem\"\nkey = \"server.key\"\n"
            }
            Line::Recorded => "",
        };
        // Every member has the same address here, so the limits for one address are larger.
        let config = format!(
            "listen = \"{}\"\naddress = \"{}\"\ndatabase = \"server.db\"\nopen_creation = true\n{tls}\
             [limits]\nburst = 100000\nrequests_per_second = 100000\nconnections_per_address = 1000\n",
            self.listen, self.address,
        );
        fs::write(folder.join("server.toml"), config)?;
        Ok(())
    }

    /// Starts the server and waits until it answers.
    ///
    /// # Errors
    ///
    /// Fails when it does not start.
    pub fn start_server(&mut self) -> Result<()> {
        let folder = self.folder.join("server");
        let log = append(&folder.join("server.log"))?;
        let mut server = Command::new(program(&self.programs, "guild-server")?)
            .arg(folder.join("server.toml"))
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?;
        let start = Instant::now();
        while TcpStream::connect(self.listen).is_err() {
            if let Some(status) = server.try_wait()? {
                return Err(format!("the server ended: {status}").into());
            }
            if start.elapsed() > START {
                server.kill()?;
                server.wait()?;
                return Err("the server does not answer".into());
            }
            thread::sleep(PAUSE);
        }
        self.server = Some(server);
        Ok(())
    }

    /// Kills the server without a warning, as a power cut does.
    ///
    /// # Errors
    ///
    /// Fails when the system refuses it.
    pub fn kill_server(&mut self) -> Result<()> {
        if let Some(mut server) = self.server.take() {
            server.kill()?;
            server.wait()?;
        }
        Ok(())
    }

    /// Keeps a copy of the database of the server, which must not run.
    ///
    /// # Errors
    ///
    /// Fails when the server runs, or when a file cannot be copied.
    pub fn save_server(&self) -> Result<()> {
        self.copy_database("server", "saved")
    }

    /// Puts the server back to the last copy. It must not run.
    ///
    /// # Errors
    ///
    /// Fails when the server runs, or when a file cannot be copied.
    pub fn roll_back_server(&self) -> Result<()> {
        self.copy_database("saved", "server")
    }

    fn copy_database(&self, from: &str, to: &str) -> Result<()> {
        if self.server.is_some() {
            return Err("the server runs".into());
        }
        let (from, to) = (self.folder.join(from), self.folder.join(to));
        fs::create_dir_all(&to)?;
        for name in ["server.db", "server.db-wal", "server.db-shm"] {
            let target = to.join(name);
            if target.try_exists()? {
                fs::remove_file(&target)?;
            }
            if from.join(name).try_exists()? {
                fs::copy(from.join(name), target)?;
            }
        }
        Ok(())
    }

    /// The positions of all members.
    pub fn everybody(&self) -> Vec<usize> {
        (0..self.members).collect()
    }

    /// The folder with every file of the group.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The folder of a member. The one after the last member is the administrator.
    pub fn home(&self, position: usize) -> PathBuf {
        self.folder.join(format!("member-{position}"))
    }

    fn command(&self, position: usize) -> Result<Command> {
        let mut command = Command::new(program(&self.programs, "guild-member")?);
        command.arg(self.home(position));
        if self.line == Line::Https {
            let authority = self.folder.join("server").join("authority.pem");
            command.arg("--certificate").arg(authority);
        }
        Ok(command)
    }

    /// Checks that a program without the certificate of the group does not talk to the server.
    fn refuse_unknown_certificate(&self, address: &str) -> Result<()> {
        let mut command = Command::new(program(&self.programs, "guild-member")?);
        command.arg(self.folder.join("stranger"));
        match finish(command.args(["create-group", address, "Laboratory"])) {
            Err(error) if error.to_string().contains("is not trusted") => Ok(()),
            Err(error) => Err(error),
            Ok(_) => Err("a server with an unknown certificate was accepted".into()),
        }
    }

    /// Runs one command of the program of a member, and returns what it prints.
    ///
    /// # Errors
    ///
    /// Fails when the program fails.
    pub fn member(&self, position: usize, arguments: &[&str]) -> Result<String> {
        finish(self.command(position)?.args(arguments))
    }

    /// Runs one command of the program of the administrator, and returns what it prints.
    ///
    /// # Errors
    ///
    /// Fails when the program fails.
    pub fn administrator(&self, arguments: &[&str]) -> Result<String> {
        self.member(self.members, arguments)
    }

    /// Proposes a study, and lets every member with rows approve it. Returns the identifier of the study.
    ///
    /// # Errors
    ///
    /// Fails when a program fails.
    pub fn approve(
        &self,
        study: &Study,
        snapshots: &[Snapshot],
        exchange: Duration,
    ) -> Result<String> {
        let data = self.folder.join("data");
        let file = data.join("study.json");
        fs::write(&file, serde_json::to_vec(study)?)?;
        let seconds = exchange.as_secs().to_string();
        let study = self.administrator(&[
            "propose",
            &self.group,
            &text(&file)?,
            "--exchange-seconds",
            &seconds,
        ])?;
        self.turn(&self.everybody())?;
        for (member, snapshot) in snapshots.iter().enumerate() {
            let file = data.join(format!("{DATA_FILE}-{member}.json"));
            fs::write(&file, serde_json::to_vec(snapshot)?)?;
            self.member(member, &["approve", &study, &text(&file)?])?;
        }
        self.turn(&self.everybody())?;
        Ok(study)
    }

    /// Gives each of these members one turn, a few at the same time. A member that fails keeps its error in its log.
    ///
    /// # Errors
    ///
    /// Fails when a program cannot start.
    pub fn turn(&self, members: &[usize]) -> Result<()> {
        for part in members.chunks(PARALLEL) {
            let mut turns = Vec::new();
            for &member in part {
                turns.push(self.start(member, &["poll"])?);
            }
            for mut turn in turns {
                turn.wait()?;
            }
        }
        Ok(())
    }

    fn start(&self, position: usize, arguments: &[&str]) -> Result<Child> {
        let log = append(&self.home(position).join("member.log"))?;
        Ok(self
            .command(position)?
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?)
    }

    /// Lets the program of a member run by itself.
    ///
    /// # Errors
    ///
    /// Fails when it cannot start.
    pub fn run(&mut self, position: usize) -> Result<()> {
        if self.running[position].is_none() {
            let options = ["run", "--idle-seconds", "1", "--active-seconds", "1"];
            self.running[position] = Some(self.start(position, &options)?);
        }
        Ok(())
    }

    /// Kills the program of a member without a warning.
    ///
    /// # Errors
    ///
    /// Fails when the system refuses it, or when the program ended by itself before.
    pub fn kill(&mut self, position: usize) -> Result<()> {
        if let Some(mut program) = self.running[position].take() {
            if let Some(status) = program.try_wait()? {
                return Err(format!("the program of member {position} ended: {status}").into());
            }
            program.kill()?;
            program.wait()?;
        }
        Ok(())
    }

    fn view(&self, position: usize, command: &str, study: &str) -> Result<Value> {
        let status: Value = serde_json::from_str(&self.member(position, &[command])?)?;
        status["studies"]
            .as_array()
            .and_then(|studies| studies.iter().find(|view| view["id"] == study))
            .cloned()
            .ok_or_else(|| "the study is unknown".into())
    }

    /// Gives the administrator one turn, and returns what the server says about a study. It says nothing while it is down.
    ///
    /// # Errors
    ///
    /// Fails when the program fails.
    pub fn phase(&self, study: &str) -> Result<Option<Phase>> {
        let view = self.view(self.members, "poll", study)?;
        Ok(serde_json::from_value(view["phase"].clone())?)
    }

    /// Where a study is for a member.
    ///
    /// # Errors
    ///
    /// Fails when the program fails.
    pub fn state(&self, member: usize, study: &str) -> Result<StudyState> {
        let view = self.view(member, "status", study)?;
        Ok(serde_json::from_value(view["state"].clone())?)
    }

    /// What the group learned, as a member has it.
    ///
    /// # Errors
    ///
    /// Fails when the member has no result.
    pub fn result(&self, member: usize, study: &str) -> Result<Value> {
        let mut result: Value = serde_json::from_str(&self.member(member, &["result", study])?)?;
        Ok(result["group"].take())
    }
}

/// The start of the name of each data file. A search looks for it outside the device of the member.
pub const DATA_FILE: &str = "ventas-privadas";

/// The name of a member in the group.
pub fn organization(member: usize) -> String {
    format!("Organization {}", member + 1)
}

fn text(path: &Path) -> Result<String> {
    Ok(path.to_str().ok_or("the path is not text")?.to_owned())
}

impl Drop for Federation {
    fn drop(&mut self) {
        for mut program in self.running.drain(..).flatten().chain(self.server.take()) {
            // It can be over already, and there is nothing else to do at the end.
            let _ = program.kill();
            let _ = program.wait();
        }
        if !thread::panicking() && std::env::var_os("GUILD_LAB_KEEP").is_none() {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }
}
