//! The server's files as a client reads and writes them: each write names
//! the version it was read at, so a file an agent wrote first is reported
//! as a conflict instead of being overwritten.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A file's contents as they were when read: their SHA-256 and the time the
/// file was last changed, in milliseconds since the Unix epoch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVersion {
    pub sha256: String,
    pub modified: u64,
}

impl FileVersion {
    pub fn of(contents: impl AsRef<[u8]>, modified: u64) -> Self {
        Self {
            sha256: hex(&Sha256::digest(contents.as_ref())),
            modified,
        }
    }

    /// The same contents, whenever they were written: a file touched but not
    /// changed is not a conflict.
    pub fn same_contents(&self, other: &Self) -> bool {
        self.sha256 == other.sha256
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    File,
    Directory,
    Symlink,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileStat {
    pub kind: FileKind,
    pub size: u64,
    pub modified: u64,
}

/// What a client asks of the server's files on the `file` stream. Paths are
/// absolute on the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FileRequest {
    Stat {
        id: String,
        path: String,
    },
    Read {
        id: String,
        path: String,
    },
    /// Writes `contents` (base64) when the file is still at `expected`, or,
    /// with no `expected`, when there is no file yet.
    Write {
        id: String,
        path: String,
        contents: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected: Option<FileVersion>,
    },
    /// Says when any of `paths` changes, until unwatched.
    Watch {
        id: String,
        paths: Vec<String>,
    },
    Unwatch {
        id: String,
        paths: Vec<String>,
    },
    /// The lines under `root` that match `pattern`, as rg finds them.
    Search {
        id: String,
        root: String,
        pattern: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        glob: Option<String>,
        #[serde(default = "default_limit")]
        limit: usize,
    },
}

fn default_limit() -> usize {
    1000
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchMatch {
    pub path: String,
    pub line: u64,
    pub text: String,
}

/// What the server answers on the `file` stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FileReply {
    /// A watch or an unwatch was taken.
    Done {
        id: String,
    },
    Stat {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stat: Option<FileStat>,
    },
    /// The file's contents, in base64, and the version they were read at.
    Read {
        id: String,
        contents: String,
        version: FileVersion,
    },
    Written {
        id: String,
        version: FileVersion,
    },
    /// The file was not at the version the write expected; `current` is what
    /// it is now, `None` when there is no file.
    Conflict {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        current: Option<FileVersion>,
    },
    Matches {
        id: String,
        matches: Vec<SearchMatch>,
        /// More matched than the limit let through.
        truncated: bool,
    },
    /// A watched path changed; `version` is `None` once it is gone.
    Changed {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<FileVersion>,
    },
    Failed {
        id: String,
        error: String,
    },
}

/// Whether a write that expected `expected` may replace a file now at
/// `current`.
pub fn may_write(current: Option<&FileVersion>, expected: Option<&FileVersion>) -> bool {
    match (current, expected) {
        (None, None) => true,
        (Some(current), Some(expected)) => current.same_contents(expected),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_goes_through_only_on_the_version_it_was_read_at() {
        let read = FileVersion::of("one", 10);
        let touched = FileVersion::of("one", 20);
        let changed = FileVersion::of("two", 20);
        assert!(may_write(Some(&read), Some(&read)));
        assert!(
            may_write(Some(&touched), Some(&read)),
            "touched, not changed"
        );
        assert!(!may_write(Some(&changed), Some(&read)));
        assert!(!may_write(None, Some(&read)), "deleted since it was read");
    }

    #[test]
    fn a_write_with_no_version_only_creates_a_file() {
        assert!(may_write(None, None));
        assert!(!may_write(Some(&FileVersion::of("", 0)), None));
    }

    #[test]
    fn a_version_names_its_contents_by_sha256() {
        assert_eq!(
            FileVersion::of("abc", 0).sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn requests_are_written_with_their_op() {
        let request = FileRequest::Read {
            id: "1".into(),
            path: "/etc/hosts".into(),
        };
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            serde_json::json!({ "op": "read", "id": "1", "path": "/etc/hosts" })
        );
        let search: FileRequest = serde_json::from_value(serde_json::json!({
            "op": "search", "id": "2", "root": "/src", "pattern": "fn main"
        }))
        .unwrap();
        assert!(matches!(search, FileRequest::Search { limit: 1000, .. }));
    }
}
