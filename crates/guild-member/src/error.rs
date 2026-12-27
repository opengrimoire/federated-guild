use guild_compute::{ComputeError, Refusal, TableError};
use guild_protocol::{DocumentError, GroupError, InvitationError, ServerError};
use guild_study::Problem;

use crate::transport::TransportError;

/// Why the runtime could not do something.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The local database failed.
    #[error("the local database failed: {0}")]
    Database(#[from] sqlx::Error),
    /// The local database has a content that this program did not write.
    #[error("the local database is not valid: {0}")]
    Broken(&'static str),
    /// Another version of the program made the local database.
    #[error("another version of the program made the local database")]
    OtherVersion,
    /// The key does not open the local database.
    #[error("this key does not open the local database")]
    WrongKey,
    /// The file is not a copy of an installation, or it is damaged.
    #[error("the file is not a copy of an installation")]
    NoCopy,
    /// The file of a copy cannot be read or written.
    #[error("the file of the copy cannot be used: {0}")]
    CopyFile(std::io::ErrorKind),
    /// The server did not answer.
    #[error(transparent)]
    Transport(#[from] TransportError),
    /// The server said no.
    #[error(transparent)]
    Server(#[from] ServerError),
    /// The server sent something that does not fit what this member already knows.
    #[error("the server sent something that does not fit: {0}")]
    Contradiction(&'static str),
    /// A signed document is not valid.
    #[error(transparent)]
    Document(#[from] DocumentError),
    /// An invitation is not valid.
    #[error(transparent)]
    Invitation(#[from] InvitationError),
    /// The documents of a study do not fit together.
    #[error(transparent)]
    Group(#[from] GroupError),
    /// The secure sum refused something.
    #[error(transparent)]
    Sum(#[from] guild_secagg::Error),
    /// A calculation is not possible.
    #[error(transparent)]
    Compute(#[from] ComputeError),
    /// The local rows do not fit the study.
    #[error(transparent)]
    Table(#[from] TableError),
    /// The study asks for periods that are too recent.
    #[error("the study is not acceptable: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    Study(Vec<Problem>),
    /// A field or a segment has no source, or two have the same one.
    #[error("each field and segment of the study needs its own source")]
    Sources,
    /// The connected data does not agree with an earlier result about the same numbers.
    #[error("this connection does not fit an earlier study: {0}")]
    ChangedSources(Refusal),
    /// This installation does not know it.
    #[error("this group or study is not known here")]
    Unknown,
    /// Only the administrator of the group can do it.
    #[error("only the administrator of the group can do this")]
    NotAdministrator,
    /// The study is at another step.
    #[error("the study is at another step")]
    NotNow,
    /// The organizations that approved, together with the groups of earlier studies, could isolate a few of them.
    #[error("this group cannot start after the groups of earlier studies: {0}")]
    UnsafeGroup(Refusal),
    /// The members and the open invitations of a group reached the limit.
    #[error("the group has no place for another organization")]
    FullGroup,
    /// The group is smaller than the study requires.
    #[error("{found} organizations are ready, and the study requires {required}")]
    TooFew {
        /// Organizations that can take part.
        found: u32,
        /// Organizations that the study requires.
        required: u32,
    },
}

impl Error {
    /// Whether the content of the local database is damaged. Any other failure, such as a full disk, can end by itself.
    pub fn is_damage(&self) -> bool {
        match self {
            Self::Broken(_) => true,
            Self::Database(sqlx::Error::Database(error)) => error
                .code()
                .and_then(|code| code.parse::<i32>().ok())
                // The lowest byte is the main code, and the others say more about it.
                .is_some_and(|code| DAMAGED.contains(&(code & 0xff))),
            _ => false,
        }
    }
}

/// The codes of SQLite for a damaged file and for a file that is not a database.
const DAMAGED: [i32; 2] = [11, 26];

/// A result of the runtime.
pub type Result<T, E = Error> = std::result::Result<T, E>;
