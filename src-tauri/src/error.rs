//! One error type for the whole backend. Every message is read by the person using the app,
//! so it says what happened and what to do next, without codes.

use serde::{Serialize, Serializer};

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("This file cannot be used: {0}.")]
    Template(String),
    #[error("Connect to KoboToolbox first.")]
    NotConnected,
    #[error("KoboToolbox did not accept the token. Copy it again from your account settings and connect again.")]
    BadToken,
    /// No answer from the server: offline, wrong address, timeout.
    #[error("{0}")]
    Offline(String),
    #[error("Their submission is left out of every report. Use it again to make documents.")]
    LeftOut,
    #[error("Turn on help from Claude in Settings first.")]
    NoKey,
    #[error("The key for Claude is not accepted. Copy it again, or make a new one, and enter it in Settings.")]
    BadKey,
    #[error(
        "This file has no blanks. In Word, write what changes in square brackets, such as [Name] or [Date], and try again."
    )]
    NoBlanks,
    #[error("Something went wrong with the saved data: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("The file could not be read or written: {0}")]
    Io(#[from] std::io::Error),
    #[error("Unexpected data: {0}")]
    Json(#[from] serde_json::Error),
}

impl Error {
    pub fn msg(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }

    pub fn bad_template(why: impl Into<String>) -> Self {
        Self::Template(why.into())
    }

    pub fn other(e: impl std::fmt::Display) -> Self {
        Self::Message(format!("Something went wrong: {e}"))
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::NotConnected => "notConnected",
            Self::BadToken => "badToken",
            Self::Offline(_) => "offline",
            Self::Template(_) => "template",
            Self::LeftOut => "leftOut",
            Self::NoKey => "noKey",
            Self::BadKey => "badKey",
            Self::NoBlanks => "noBlanks",
            _ => "other",
        }
    }
}

/// The page gets `{ kind, message }`: the message to show, the kind to decide what to offer.
impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("Error", 2)?;
        s.serialize_field("kind", self.kind())?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}
