//! The streams a link carries, by the names they are opened under.

use std::fmt;
use std::str::FromStr;

/// A stream's name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StreamName {
    /// The work host's conversation as its socket carries it, as bytes:
    /// newline-delimited JSON, the server's hello first.
    Control,
    /// A session's event log and the requests about it.
    Session(String),
    /// The sessions the server drives, then each change to them.
    Sessions,
    /// One connection to the server's terminal host, as bytes, under a name
    /// the client chooses.
    Terminal(String),
    /// The server's files.
    File,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("no stream is named {0:?}")]
pub struct UnknownStream(pub String);

impl fmt::Display for StreamName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Control => f.write_str("control"),
            Self::Session(id) => write!(f, "session/{id}"),
            Self::Sessions => f.write_str("sessions"),
            Self::Terminal(id) => write!(f, "terminal/{id}"),
            Self::File => f.write_str("file"),
        }
    }
}

impl FromStr for StreamName {
    type Err = UnknownStream;

    fn from_str(name: &str) -> Result<Self, UnknownStream> {
        let id = |id: &str| {
            (!id.is_empty() && !id.contains('/'))
                .then(|| id.to_string())
                .ok_or_else(|| UnknownStream(name.into()))
        };
        match name.split_once('/') {
            None => match name {
                "control" => Ok(Self::Control),
                "file" => Ok(Self::File),
                "sessions" => Ok(Self::Sessions),
                _ => Err(UnknownStream(name.into())),
            },
            Some(("session", rest)) => Ok(Self::Session(id(rest)?)),
            Some(("terminal", rest)) => Ok(Self::Terminal(id(rest)?)),
            Some(_) => Err(UnknownStream(name.into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stream_name_reads_back_as_it_is_written() {
        for name in [
            StreamName::Control,
            StreamName::Session("0a1b".into()),
            StreamName::Sessions,
            StreamName::Terminal("t-1".into()),
            StreamName::File,
        ] {
            assert_eq!(name.to_string().parse::<StreamName>().unwrap(), name);
        }
    }

    #[test]
    fn a_name_of_no_stream_is_refused() {
        for name in [
            "",
            "controls",
            "workspace",
            "session",
            "session/",
            "session/a/b",
            "pty/1",
        ] {
            assert!(name.parse::<StreamName>().is_err(), "{name:?}");
        }
    }
}
