//! The one form of everything that somebody signs.
//!
//! A document is `signature (64 bytes) || canonical JSON`. The signature and the hash cover a text with the purpose of the document and then the JSON, so a document of one kind never passes as another one.

use std::fmt;
use std::ops::Deref;

use ed25519_dalek::{Signature, Signer, VerifyingKey};
use guild_secagg::{Identity, SigningKey};
use guild_study::Problem;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

const SIGNATURE: usize = 64;

/// Why some bytes are not an acceptable document.
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    /// More bytes than any valid document of this kind needs.
    #[error("the document has {found} bytes, and the limit is {limit}")]
    TooLarge {
        /// Bytes of the document.
        found: usize,
        /// Bytes that the kind accepts.
        limit: usize,
    },
    /// Fewer bytes than a signature.
    #[error("the document has no signature")]
    TooShort,
    /// The signature is wrong, or somebody else signed.
    #[error("the signature is not from the expected key")]
    Signature,
    /// Not the expected structure.
    #[error("the document cannot be read: {0}")]
    Syntax(#[from] serde_json::Error),
    /// The same content, written in another way. It would have another hash.
    #[error("the document is not written in its canonical form")]
    NotCanonical,
    /// A content that contradicts itself or is outside a limit.
    #[error("the document is not valid: {0}")]
    Content(&'static str),
    /// A study that is not valid.
    #[error("the study is not valid: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    Study(Vec<Problem>),
}

/// The content of a signed document.
pub trait Document: Serialize + DeserializeOwned {
    /// Names the kind of document inside the signature and the hash. Each kind has its own text without a zero byte.
    const PURPOSE: &'static str;
    /// Most bytes of a document, with its signature.
    const LIMIT: usize;
    /// The type of its hash.
    type Id: From<[u8; 32]> + Copy + Eq + fmt::Debug;

    /// Checks the content.
    ///
    /// # Errors
    ///
    /// Returns the first problem.
    fn check(&self) -> Result<(), DocumentError>;

    /// The key that must sign, when the content names it.
    fn signer(&self) -> Option<Identity>;
}

/// A document with a correct signature and content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified<T: Document> {
    content: T,
    bytes: Vec<u8>,
    id: T::Id,
}

fn signed_text<T: Document>(json: &[u8]) -> Vec<u8> {
    [b"federated-guild/", T::PURPOSE.as_bytes(), b"/1\0", json].concat()
}

/// Checks an Ed25519 signature with the strict rules, which leave only one valid form.
pub(crate) fn verify(signer: &Identity, text: &[u8], signature: &[u8; SIGNATURE]) -> bool {
    VerifyingKey::from_bytes(&signer.0)
        .and_then(|key| key.verify_strict(text, &Signature::from_bytes(signature)))
        .is_ok()
}

impl<T: Document> Verified<T> {
    /// Checks and signs a content.
    ///
    /// # Errors
    ///
    /// Fails when the content is not valid, is too large, or names another signer.
    pub fn sign(content: T, key: &SigningKey) -> Result<Self, DocumentError> {
        let json = serde_json::to_vec(&content)?;
        let signature = key.sign(&signed_text::<T>(&json)).to_bytes();
        Self::open_from(
            &[signature.as_slice(), &json].concat(),
            &Identity::from(key),
        )
    }

    /// Opens a document whose content names its signer.
    ///
    /// # Errors
    ///
    /// Returns the first reason that makes the bytes unacceptable.
    pub fn open(bytes: &[u8]) -> Result<Self, DocumentError> {
        let (_, _, content) = Self::read(bytes)?;
        let signer = content.signer().ok_or(DocumentError::Signature)?;
        Self::open_from(bytes, &signer)
    }

    /// Opens a document that a known key must have signed.
    ///
    /// # Errors
    ///
    /// Returns the first reason that makes the bytes unacceptable.
    pub fn open_from(bytes: &[u8], signer: &Identity) -> Result<Self, DocumentError> {
        let (signature, json, content) = Self::read(bytes)?;
        let text = signed_text::<T>(json);
        let expected = content.signer().is_none_or(|named| named == *signer);
        if !expected || !verify(signer, &text, signature) {
            return Err(DocumentError::Signature);
        }
        if serde_json::to_vec(&content)? != json {
            return Err(DocumentError::NotCanonical);
        }
        content.check()?;
        Ok(Self {
            content,
            bytes: bytes.to_vec(),
            id: <[u8; 32]>::from(Sha256::digest(&text)).into(),
        })
    }

    fn read(bytes: &[u8]) -> Result<(&[u8; SIGNATURE], &[u8], T), DocumentError> {
        if bytes.len() > T::LIMIT {
            return Err(DocumentError::TooLarge {
                found: bytes.len(),
                limit: T::LIMIT,
            });
        }
        let (signature, json) = bytes.split_first_chunk().ok_or(DocumentError::TooShort)?;
        Ok((signature, json, serde_json::from_slice(json)?))
    }

    /// The bytes that travel and stay in storage.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The hash of the purpose and the content.
    pub fn id(&self) -> T::Id {
        self.id
    }

    /// Takes the content.
    pub fn into_content(self) -> T {
        self.content
    }
}

impl<T: Document> Deref for Verified<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.content
    }
}

/// Declares the hash of one kind of document as its own type, so that two kinds cannot be mixed.
macro_rules! document_id {
    ($(#[$comment:meta])* $name:ident) => {
        $(#[$comment])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $name(#[serde(with = "crate::hex")] pub [u8; 32]);

        impl From<[u8; 32]> for $name {
            fn from(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&crate::hex::encode(self.0))
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(formatter, concat!(stringify!($name), "({})"), self)
            }
        }

        impl std::str::FromStr for $name {
            type Err = crate::NotAnId;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                crate::hex::decode_array(text).map(Self).ok_or(crate::NotAnId)
            }
        }
    };
}
pub(crate) use document_id;
