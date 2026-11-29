//! The messages of `tests/vectors/protocol.json`, which `docs/spec/wire.md`
//! points other implementations at, read as this implementation's types and
//! written back exactly as they are kept.

use adroit_protocol::{
    FileReply, FileRequest, SessionEvent, SessionReply, SessionRequest, SessionsReply,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/protocol.json")).unwrap()
}

fn each_reads_and_writes_back<T: Serialize + DeserializeOwned>(kind: &str) {
    let vectors = vectors();
    let messages = vectors[kind].as_array().unwrap();
    assert!(!messages.is_empty(), "{kind}");
    for message in messages {
        let read: T = serde_json::from_value(message.clone())
            .unwrap_or_else(|error| panic!("{kind}: {message}: {error}"));
        assert_eq!(&serde_json::to_value(read).unwrap(), message, "{kind}");
    }
}

#[test]
fn every_session_event_reads_and_writes_back() {
    each_reads_and_writes_back::<SessionEvent>("session_event");
}

#[test]
fn every_session_request_reads_and_writes_back() {
    each_reads_and_writes_back::<SessionRequest>("session_request");
}

#[test]
fn every_session_reply_reads_and_writes_back() {
    each_reads_and_writes_back::<SessionReply>("session_reply");
}

#[test]
fn every_file_request_reads_and_writes_back() {
    each_reads_and_writes_back::<FileRequest>("file_request");
}

#[test]
fn every_file_reply_reads_and_writes_back() {
    each_reads_and_writes_back::<FileReply>("file_reply");
}

#[test]
fn every_sessions_reply_reads_and_writes_back() {
    each_reads_and_writes_back::<SessionsReply>("sessions_reply");
}
