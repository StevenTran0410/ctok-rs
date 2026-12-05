use std::fmt;

/// Why a count could not be produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The requested tokenizer version is not served by any family.
    UnknownVersion(String),
    /// The embedded vocabulary failed its checksum pin or could not be parsed.
    Vocabulary(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownVersion(v) => write!(f, "Unknown Claude tokenizer version: {v:?}"),
            Error::Vocabulary(msg) => write!(f, "vocabulary error: {msg}"),
        }
    }
}

impl std::error::Error for Error {}
