use std::ffi::OsString;
use std::path::PathBuf;

use crate::KeyPlace;

/// How the app starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// The folder with the data.
    pub folder: PathBuf,
    /// Where the key of the data is.
    pub key: KeyPlace,
    /// Certificates (PEM) that the app also trusts.
    pub certificate: Option<Vec<u8>>,
}

/// The arguments of the program. They are for tests and demonstrations, so an ordinary start has none.
const USAGE: &str =
    "usage: federated-guild [--data <folder>] [--key-in-file] [--certificate <file>]";

impl Options {
    /// Reads the arguments of the program, without its name. The usual folder is `folder`.
    ///
    /// # Errors
    ///
    /// Returns a sentence for the terminal when an argument is not known, or the file of a certificate cannot be read.
    pub fn from_arguments(
        folder: PathBuf,
        arguments: impl IntoIterator<Item = OsString>,
    ) -> Result<Self, String> {
        let mut options = Self {
            folder,
            key: KeyPlace::Keyring,
            certificate: None,
        };
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let mut value = || arguments.next().map(PathBuf::from).ok_or(USAGE);
            match argument.to_str() {
                Some("--data") => options.folder = value()?,
                Some("--key-in-file") => options.key = KeyPlace::File,
                Some("--certificate") => {
                    let read = std::fs::read(value()?);
                    let text =
                        read.map_err(|error| format!("the certificate was not read: {error}"))?;
                    options.certificate = Some(text);
                }
                _ => return Err(USAGE.to_owned()),
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(arguments: &[&str]) -> Result<Options, String> {
        Options::from_arguments("usual".into(), arguments.iter().map(OsString::from))
    }

    #[test]
    fn the_key_leaves_the_keyring_only_when_a_person_asks_for_it() {
        let usual = read(&[]).unwrap();
        assert_eq!(usual.key, KeyPlace::Keyring);
        assert_eq!(usual.folder, PathBuf::from("usual"));
        let other = read(&["--data", "other"]).unwrap();
        assert_eq!(other.key, KeyPlace::Keyring);
        assert_eq!(other.folder, PathBuf::from("other"));
        assert_eq!(read(&["--key-in-file"]).unwrap().key, KeyPlace::File);
    }

    #[test]
    fn an_argument_that_does_not_fit_stops_the_start() {
        assert!(read(&["--data"]).is_err());
        assert!(read(&["--key-in-files"]).is_err());
        assert!(read(&["--certificate", "/nothing/here.pem"]).is_err());
    }
}
