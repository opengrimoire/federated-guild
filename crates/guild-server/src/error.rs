use guild_protocol::ServerError;

/// Why a request or a step of the server stopped.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The answer for who asked.
    #[error(transparent)]
    Answer(#[from] ServerError),
    /// The database failed.
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
    /// The database has something that this program never writes.
    #[error("the database has an impossible content: {0}")]
    Broken(&'static str),
    /// A calculation in the background stopped.
    #[error("a calculation stopped")]
    Stopped,
}

impl Error {
    /// What the other side learns.
    pub fn answer(&self) -> ServerError {
        match self {
            Self::Answer(answer) => *answer,
            Self::Database(_) | Self::Broken(_) | Self::Stopped => ServerError::Internal,
        }
    }
}

/// The result of a step of the server.
pub type Result<T, E = Error> = std::result::Result<T, E>;
