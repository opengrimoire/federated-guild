use guild_app::{Fault, Result};

/// Something that a screen needs before it can show its content.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Loaded<T> {
    /// The answer is not here yet.
    #[default]
    Waiting,
    /// The answer.
    Ready(T),
    /// Why there is none.
    Fault(Fault),
}

impl<T> Loaded<T> {
    /// The content, when it is here.
    pub fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(content) => Some(content),
            Self::Waiting | Self::Fault(_) => None,
        }
    }
}

impl<T> From<Result<T>> for Loaded<T> {
    fn from(answer: Result<T>) -> Self {
        match answer {
            Ok(content) => Self::Ready(content),
            Err(fault) => Self::Fault(fault),
        }
    }
}
