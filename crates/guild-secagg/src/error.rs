use thiserror::Error;

/// Why a step of the secure sum stopped.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Error {
    /// The terms are outside the limits of the protocol, or a total could pass the largest number.
    #[error("the terms of the sum are not valid")]
    Terms,
    /// The group is too small, too large, or has somebody who is not in the signed list.
    #[error("the group is not acceptable")]
    Group,
    /// The group is not the one of the first sum.
    #[error("the group is different from the group of the first sum")]
    Basis,
    /// Two public keys are equal, or a key is weak.
    #[error("a public key is not acceptable")]
    PublicKey,
    /// The group does not contain this member with its own keys.
    #[error("this member is not in the group with its own keys")]
    Absent,
    /// A signature is not correct.
    #[error("a signature is not correct")]
    Signature,
    /// A piece of a secret does not open.
    #[error("a piece of a secret does not open")]
    Piece,
    /// The state or the message belongs to another sum.
    #[error("the state belongs to another sum")]
    Session,
    /// There are too few members to continue.
    #[error("too few members remain in the sum")]
    TooFew,
    /// The list of contributors has somebody who cannot be in it.
    #[error("the list of contributors is not acceptable")]
    Contributors,
    /// A message or a stored state does not have the correct form.
    #[error("a message does not have the correct form")]
    Malformed,
    /// The number of values is different from the terms.
    #[error("the number of values is different from the terms")]
    Length,
    /// A value of this member is outside its declared bounds.
    #[error("value {index} is outside its declared bounds")]
    OutOfBounds {
        /// Position of the value.
        index: usize,
    },
    /// The recovered total cannot be correct.
    #[error("the total is damaged")]
    Damaged,
    /// A library refused an operation that has correct input.
    #[error("a cryptographic operation failed")]
    Internal,
}
