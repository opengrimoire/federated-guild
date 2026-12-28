use guild_compute::ComputeError;
use guild_data::ReadError;
use guild_member::{Error, Stop, TransportError};
use guild_protocol::{InvitationError, ServerError};
use guild_study::Problem;
use serde::Serialize;

/// Why the app could not do something. The interface has a sentence for each code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Fault {
    /// The app itself has a fault.
    Broken,
    /// Another program works with the same folder.
    AlreadyOpen,
    /// The folder of the app cannot be used.
    Folder,
    /// The system has no keyring, or the keyring did not answer.
    Keyring,
    /// The folder has data, but the keyring does not have its key.
    KeyMissing,
    /// The key does not open the data.
    WrongKey,
    /// The local database failed, for example because the disk is full.
    Storage,
    /// The local database is damaged.
    DamagedData,
    /// Another version of the app made the local database.
    OtherVersion,
    /// The file is not a copy of an installation, or it is damaged.
    NotACopy,
    /// The key does not open the copy.
    WrongCopyKey,
    /// This installation already has a group, so a copy cannot take its place.
    HasGroups,
    /// A file that the person chose cannot be read or written.
    FileAccess,
    /// A data file cannot be read as a table.
    File {
        /// Why.
        reason: ReadError,
    },
    /// This version cannot show what the study would send, so it does not take part.
    UnknownAnalysis,
    /// The server did not answer.
    Unreachable,
    /// The certificate of the server is not trusted.
    Untrusted,
    /// The app cannot prepare secure connections, for example because of its own certificate file.
    Setup,
    /// The server sent something that is not valid or does not fit.
    BadAnswer,
    /// The server does not accept this organization.
    Refused,
    /// The server does not know this group or study.
    UnknownToServer,
    /// The server does not know this invitation.
    UnknownInvitation,
    /// Something changed in the meantime.
    Changed,
    /// The server has too much work now.
    Busy,
    /// The server has no place for more.
    ServerFull,
    /// The server has a fault.
    ServerFault,
    /// The invitation is not complete.
    DamagedInvitation,
    /// The address of the server is not valid.
    BadAddress,
    /// A name is empty, too long or has hidden characters.
    BadName,
    /// A commercial number is too recent.
    TooRecent,
    /// A period has not ended.
    Future,
    /// The study is not valid or too large.
    UnfitStudy,
    /// The connected rows do not fit the study.
    UnfitData,
    /// The connected columns do not agree with an earlier study about the same numbers.
    ChangedSources {
        /// Why.
        reason: Stop,
    },
    /// The app does not know this group or study.
    Unknown,
    /// Only the administrator of the group can do it.
    NotAdministrator,
    /// The organizations that approved, together with earlier studies, could show a few of them.
    UnsafeGroup {
        /// Why.
        reason: Stop,
    },
    /// The group has no place for another organization.
    FullGroup,
    /// Too few organizations approved.
    TooFew {
        /// Organizations that can take part.
        found: u32,
        /// Organizations that the study requires.
        required: u32,
    },
}

impl From<TransportError> for Fault {
    fn from(error: TransportError) -> Self {
        match error {
            TransportError::Unreachable => Self::Unreachable,
            TransportError::Untrusted => Self::Untrusted,
            TransportError::Setup => Self::Setup,
            TransportError::TooLarge => Self::BadAnswer,
        }
    }
}

impl From<ServerError> for Fault {
    fn from(error: ServerError) -> Self {
        match error {
            ServerError::Login | ServerError::Forbidden => Self::Refused,
            ServerError::NotFound => Self::UnknownToServer,
            ServerError::Conflict | ServerError::NotNow => Self::Changed,
            ServerError::Invalid | ServerError::TooLarge => Self::BadAnswer,
            ServerError::TooManyRequests => Self::Busy,
            ServerError::Full => Self::ServerFull,
            ServerError::Internal => Self::ServerFault,
        }
    }
}

impl From<InvitationError> for Fault {
    fn from(error: InvitationError) -> Self {
        match error {
            InvitationError::Damaged => Self::DamagedInvitation,
            InvitationError::Address => Self::BadAddress,
            InvitationError::Name => Self::BadName,
        }
    }
}

impl From<ReadError> for Fault {
    fn from(reason: ReadError) -> Self {
        Self::File { reason }
    }
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        Self::from(&error)
    }
}

impl From<&Error> for Fault {
    fn from(error: &Error) -> Self {
        match error {
            Error::Database(_) | Error::Broken(_) if error.is_damage() => Self::DamagedData,
            Error::Database(_) | Error::Broken(_) => Self::Storage,
            Error::OtherVersion => Self::OtherVersion,
            Error::WrongKey => Self::WrongKey,
            Error::NoCopy => Self::NotACopy,
            Error::CopyFile(_) => Self::FileAccess,
            Error::Transport(error) => (*error).into(),
            Error::Server(error) => (*error).into(),
            Error::Invitation(error) => (*error).into(),
            Error::Contradiction(_) | Error::Document(_) | Error::Group(_) | Error::Sum(_) => {
                Self::BadAnswer
            }
            Error::Study(problems) => Self::of_study(problems),
            Error::Compute(ComputeError::NotShown) => Self::UnknownAnalysis,
            Error::Compute(_) => Self::UnfitStudy,
            Error::Table(_) | Error::Sources => Self::UnfitData,
            Error::ChangedSources(refusal) => Self::ChangedSources {
                reason: (*refusal).into(),
            },
            Error::Unknown => Self::Unknown,
            Error::NotAdministrator => Self::NotAdministrator,
            Error::NotNow => Self::Changed,
            Error::UnsafeGroup(refusal) => Self::UnsafeGroup {
                reason: (*refusal).into(),
            },
            Error::FullGroup => Self::FullGroup,
            Error::TooFew { found, required } => Self::TooFew {
                found: *found,
                required: *required,
            },
        }
    }
}

impl Fault {
    fn of_study(problems: &[Problem]) -> Self {
        let has = |test: fn(&Problem) -> bool| problems.iter().any(test);
        if has(|problem| matches!(problem, Problem::TooRecent(_))) {
            Self::TooRecent
        } else if has(|problem| matches!(problem, Problem::Future(_))) {
            Self::Future
        } else {
            Self::UnfitStudy
        }
    }
}
