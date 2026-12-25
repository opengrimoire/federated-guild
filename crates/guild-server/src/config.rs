//! The configuration file of the server.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use guild_protocol::server_address;
use serde::Deserialize;
use url::Url;

/// Why the configuration cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// A file cannot be read.
    #[error("the file {path} cannot be read: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The reason.
        source: std::io::Error,
    },
    /// The text is not a configuration.
    #[error("the configuration is not valid: {0}")]
    Syntax(#[from] toml::de::Error),
    /// The address for the members is wrong.
    #[error(
        "`address` must be the https address that the members use, only with a host and a port"
    )]
    Address,
    /// Somebody in the network could read or change the traffic.
    #[error(
        "without `[tls]`, `listen` must be a loopback address, or `behind_proxy` must be true with a proxy that adds TLS"
    )]
    NoTls,
    /// It is not clear who can create groups.
    #[error("write either `creation_code_file` or `open_creation = true`")]
    Creation,
    /// The code is easy to guess.
    #[error("the creation code needs {MIN_CODE} or more characters")]
    WeakCode,
}

const MIN_CODE: usize = 16;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    listen: SocketAddr,
    address: String,
    database: PathBuf,
    creation_code_file: Option<PathBuf>,
    #[serde(default)]
    open_creation: bool,
    #[serde(default)]
    behind_proxy: bool,
    tls: Option<Tls>,
    #[serde(default)]
    limits: Limits,
}

/// The files of the certificate, in PEM form.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tls {
    /// The certificate and the ones between it and its authority.
    pub certificate: PathBuf,
    /// The private key.
    pub key: PathBuf,
}

/// Who can create groups.
#[derive(Clone, PartialEq, Eq)]
pub enum Creation {
    /// Everybody.
    Open,
    /// Who has the code.
    Code(String),
}

impl std::fmt::Debug for Creation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Open => "Open",
            Self::Code(_) => "Code",
        })
    }
}

/// Limits that keep one group or address from using the whole server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Groups on the server.
    pub groups: u32,
    /// Invitations of a group that the administrator has not removed.
    pub invitations: u32,
    /// The highest version of the member list of a group.
    pub lists: u32,
    /// Groups that one address can create in a day.
    pub groups_per_address: u32,
    /// Studies of a group, with the ones that are over.
    pub studies: u32,
    /// Studies of a group that are not over.
    pub open_studies: u32,
    /// Longest time for the approval, in days.
    pub approval_days: u32,
    /// Days to start a study after the end of its approval.
    pub start_days: u32,
    /// Days that a total and its protected contributions wait for members that are away.
    pub retention_days: u32,
    /// Connections at the same time.
    pub connections: usize,
    /// Connections at the same time from one address.
    pub connections_per_address: usize,
    /// Seconds that a connection can be silent.
    pub idle_seconds: u64,
    /// Memory for large messages in transit, in megabytes.
    pub transit_megabytes: u32,
    /// Requests that one address or member can send at once.
    pub burst: u32,
    /// Requests for each second after that.
    pub requests_per_second: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            groups: 100,
            invitations: 200,
            lists: 1000,
            groups_per_address: 10,
            studies: 1000,
            open_studies: 20,
            approval_days: 90,
            start_days: 7,
            retention_days: 30,
            connections: 1024,
            connections_per_address: 128,
            idle_seconds: 60,
            transit_megabytes: 64,
            burst: 400,
            requests_per_second: 20,
        }
    }
}

/// A checked configuration.
#[derive(Clone, Debug)]
pub struct Config {
    /// Where the server listens.
    pub listen: SocketAddr,
    /// The address that the members use.
    pub address: Url,
    /// The database file.
    pub database: PathBuf,
    /// Who can create groups.
    pub creation: Creation,
    /// Whether the address of a client comes from a header of the proxy.
    pub behind_proxy: bool,
    /// The certificate, when the server adds TLS by itself.
    pub tls: Option<Tls>,
    /// The limits.
    pub limits: Limits,
}

fn read(path: &Path) -> Result<String, ConfigError> {
    std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
        path: path.to_owned(),
        source,
    })
}

impl Config {
    /// Reads and checks a configuration file. Relative paths start at the folder of the file.
    ///
    /// # Errors
    ///
    /// Returns the first problem.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let folder = path.parent().unwrap_or(Path::new("."));
        Self::parse(&read(path)?, folder)
    }

    fn parse(text: &str, folder: &Path) -> Result<Self, ConfigError> {
        let file: File = toml::from_str(text)?;
        let address = server_address(&file.address).map_err(|_| ConfigError::Address)?;
        if file.tls.is_none() && !file.behind_proxy && !file.listen.ip().is_loopback() {
            return Err(ConfigError::NoTls);
        }
        let creation = match (file.creation_code_file, file.open_creation) {
            (None, true) => Creation::Open,
            (Some(path), false) => {
                let code = read(&folder.join(path))?.trim().to_owned();
                if code.chars().count() < MIN_CODE {
                    return Err(ConfigError::WeakCode);
                }
                Creation::Code(code)
            }
            _ => return Err(ConfigError::Creation),
        };
        Ok(Self {
            listen: file.listen,
            address,
            database: folder.join(file.database),
            creation,
            behind_proxy: file.behind_proxy,
            tls: file.tls.map(|tls| Tls {
                certificate: folder.join(tls.certificate),
                key: folder.join(tls.key),
            }),
            limits: file.limits,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"
        listen = "127.0.0.1:8443"
        address = "https://guild.example"
        database = "server.db"
    "#;

    fn parse(rest: &str) -> Result<Config, ConfigError> {
        Config::parse(&format!("{BASE}\n{rest}"), Path::new("/data"))
    }

    #[test]
    fn a_small_file_is_enough() {
        let config = parse("open_creation = true").unwrap();
        assert_eq!(config.database, Path::new("/data/server.db"));
        assert_eq!(config.limits, Limits::default());
        let config = parse("open_creation = true\n[limits]\ngroups = 3").unwrap();
        assert_eq!(config.limits.groups, 3);
        assert_eq!(config.limits.studies, Limits::default().studies);
    }

    #[test]
    fn an_unknown_word_is_an_error() {
        assert!(matches!(
            parse("open_creation = true\nopen_creatoin = false"),
            Err(ConfigError::Syntax(_))
        ));
    }

    #[test]
    fn who_creates_groups_is_always_written() {
        assert!(matches!(parse(""), Err(ConfigError::Creation)));
        assert!(matches!(
            parse("open_creation = true\ncreation_code_file = \"code\""),
            Err(ConfigError::Creation)
        ));
    }

    #[test]
    fn a_public_address_needs_tls() {
        let public = BASE.replace("127.0.0.1", "0.0.0.0");
        let parse = |rest: &str| {
            Config::parse(
                &format!("{public}\nopen_creation = true\n{rest}"),
                Path::new("/data"),
            )
        };
        assert!(matches!(parse(""), Err(ConfigError::NoTls)));
        assert!(parse("behind_proxy = true").is_ok());
        let config = parse("[tls]\ncertificate = \"cert.pem\"\nkey = \"/etc/key.pem\"").unwrap();
        let tls = config.tls.unwrap();
        assert_eq!(tls.certificate, Path::new("/data/cert.pem"));
        assert_eq!(tls.key, Path::new("/etc/key.pem"));
    }
}
