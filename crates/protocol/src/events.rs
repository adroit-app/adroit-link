//! A session as structured events: what an agent did, in the one shape
//! every client draws, whichever agent it is.
//!
//! The server keeps each session's events in a log numbered from 1, and a
//! client subscribes from the number after the last one it holds. Whether a
//! session waits on the user is decided by its open asks alone.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One event of a session's log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionEvent {
    /// Its place in the session's log, from 1.
    pub seq: u64,
    /// When it happened, in milliseconds since the Unix epoch.
    pub at: u64,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    TurnStarted {
        turn: String,
    },
    TurnEnded {
        turn: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<Usage>,
    },
    TurnInterrupted {
        turn: String,
    },
    TurnFailed {
        turn: String,
        error: String,
    },
    /// A message begins; its content arrives in deltas.
    MessageStarted {
        message: String,
        role: Role,
    },
    MessageDelta {
        message: String,
        content: Content,
    },
    MessageEnded {
        message: String,
    },
    ToolCalled {
        tool: String,
        /// The tool call that started this one, for a subagent's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<String>,
        name: String,
        input: Value,
    },
    ToolFinished {
        tool: String,
        output: String,
        #[serde(default)]
        failed: bool,
        /// The files the tool changed, in one shape whatever the agent.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        diffs: Vec<FileDiff>,
    },
    /// The agent waits on the user for this.
    Asked {
        ask: String,
        #[serde(flatten)]
        question: Question,
    },
    /// An ask is no longer open: answered, by any client, or withdrawn.
    AskClosed {
        ask: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<Reply>,
    },
    Plan {
        source: PlanSource,
        items: Vec<PlanItem>,
    },
    Queued {
        id: String,
        delivery: Delivery,
        text: String,
    },
    /// A queued prompt reached the agent, or was taken back.
    Dequeued {
        id: String,
    },
    /// What the agent says of itself: its model, permission mode, commands.
    Meta {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        permission_mode: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commands: Option<Vec<String>>,
        /// The agent's own id for the conversation, which its TUI and a later
        /// start resume.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        conversation: Option<String>,
    },
    /// What fits no common type, as the agent said it, so a client shows it
    /// rather than drops it.
    Other {
        agent: String,
        raw: Value,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Content {
    Text { text: String },
    Thinking { text: String },
    Image { media_type: String, data: String },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_read_tokens: u64,
    #[serde(default)]
    pub cache_write_tokens: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// How much of the context window the conversation holds now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_limit: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiff {
    pub path: String,
    /// A unified diff; empty for a file only created or deleted.
    pub patch: String,
    #[serde(default)]
    pub created: bool,
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "question", rename_all = "snake_case")]
pub enum Question {
    /// May the agent run this tool?
    Permission {
        tool: String,
        summary: String,
    },
    Choice {
        prompt: String,
        options: Vec<String>,
        #[serde(default)]
        multiple: bool,
    },
    Input {
        prompt: String,
    },
}

/// How a client answers an ask.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Reply {
    Allow {
        #[serde(default)]
        always: bool,
    },
    Deny {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    Chosen {
        indices: Vec<usize>,
    },
    Text {
        text: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanSource {
    /// The agent's own plan: Codex's plan, Claude Code's todos.
    Agent,
    /// Adroit's task tree, `timeline_tasks`.
    Timeline,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanItem {
    pub title: String,
    pub status: PlanStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Pending,
    InProgress,
    Completed,
}

/// When a prompt reaches the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    /// Into the turn in flight.
    Steer,
    /// Once the turn in flight ends.
    FollowUp,
}

/// An image that goes with a prompt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptImage {
    /// Its type, such as `image/png`.
    pub mime: String,
    /// Its bytes, in base64.
    pub data: String,
}

/// What a client asks of a session on its stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum SessionRequest {
    /// Starts the session the stream is named for, its agent driven through
    /// the agent's own protocol, in `dir` on the server. A session that runs
    /// already is left as it is, so a resend after a lost answer starts none.
    Start {
        id: String,
        agent: String,
        dir: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The agent's conversation to go on with; the one the session's meta
        /// last named when none is given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<String>,
        /// What the session is called; kept from the last start without one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// The agent's own permission mode, in its own words, such as Claude
        /// Code's `default` or `acceptEdits`, in place of the one the user's
        /// settings give; refused for an agent that takes none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        permission_mode: Option<String>,
        /// The profile of the user's settings it runs under, with that
        /// profile's own login; the agent's default profile when none is named.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
        /// What the agent may do without asking, as the user's settings say
        /// it, which the server turns into each agent's own terms; the
        /// profile's when none is given. A `permission_mode` takes its place.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        permissions: Option<adroit_model::AgentPermissions>,
        /// Runs in a folder of its own the server makes under its scratch
        /// folder, in place of `dir`, which may then be empty.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        scratch: bool,
    },
    /// Ends the session; its agent keeps its conversation.
    Stop {
        id: String,
    },
    /// Calls the session `name` from now on.
    Rename {
        id: String,
        name: String,
    },
    /// Lets go of a session whose driver ended: it is listed no longer, and
    /// its log is gone. Refused while its driver runs.
    Forget {
        id: String,
    },
    /// The log from `from` on, then each event as it happens.
    Subscribe {
        from: u64,
    },
    /// Sends a prompt, sent once under `id` so a resend after a lost answer
    /// changes nothing.
    Prompt {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        delivery: Option<Delivery>,
        /// Images that go with the text, in the order they were attached.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<PromptImage>,
    },
    Interrupt {
        id: String,
    },
    Answer {
        id: String,
        ask: String,
        reply: Reply,
    },
    /// Stops the idle session's driver and asks for the command that opens
    /// its conversation in the agent's own TUI; a start resumes it after.
    Tui {
        id: String,
    },
}

/// What the server says on a session's stream.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum SessionReply {
    Event(SessionEvent),
    /// The log no longer holds events before `first`: the client starts over
    /// from there.
    Truncated {
        first: u64,
    },
    /// Every event the log held when the subscription began has been sent,
    /// up to `last` (0 for none); what follows arrives as it happens.
    CaughtUp {
        last: u64,
    },
    Done {
        id: String,
    },
    Failed {
        id: String,
        error: String,
    },
    /// The command, run in `dir` in a terminal, that opens the session's
    /// conversation in its agent's own TUI.
    Tui {
        id: String,
        dir: String,
        command: Vec<String>,
    },
}

/// A session the server drives, as the sessions stream lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub agent: String,
    pub dir: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    /// The code other sessions and the user's commands name it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The code of the session that started it; none for one the user started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// The profile it runs under, as the user's settings name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Its driver runs; a session whose driver ended is listed until the
    /// server forgets it, and a start brings it back.
    pub running: bool,
    /// A turn is in flight.
    pub working: bool,
    /// An ask is open.
    pub waiting: bool,
    /// The number of its last event.
    pub last: u64,
}

/// What the server says on the sessions stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum SessionsReply {
    /// Every session, first.
    Listed { sessions: Vec<SessionSummary> },
    /// One session started, or changed how it stands.
    Changed { session: SessionSummary },
    /// The session `id` was let go of: it is listed no longer.
    Removed { id: String },
}

/// A session as its events leave it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionState {
    /// The last event applied.
    pub seq: u64,
    pub turn: Option<String>,
    pub asks: BTreeMap<String, Question>,
    pub queued: Vec<String>,
}

impl SessionState {
    /// Applies `event`, which must be the next in the log; an event already
    /// applied changes nothing.
    pub fn apply(&mut self, event: &SessionEvent) -> bool {
        if event.seq <= self.seq {
            return false;
        }
        self.seq = event.seq;
        match &event.kind {
            EventKind::TurnStarted { turn } => self.turn = Some(turn.clone()),
            EventKind::TurnEnded { turn, .. }
            | EventKind::TurnInterrupted { turn }
            | EventKind::TurnFailed { turn, .. } => {
                if self.turn.as_ref() == Some(turn) {
                    self.turn = None;
                }
            }
            EventKind::Asked { ask, question } => {
                self.asks.insert(ask.clone(), question.clone());
            }
            EventKind::AskClosed { ask, .. } => {
                self.asks.remove(ask);
            }
            EventKind::Queued { id, .. } => self.queued.push(id.clone()),
            EventKind::Dequeued { id } => self.queued.retain(|queued| queued != id),
            _ => {}
        }
        true
    }

    pub fn waits_on_the_user(&self) -> bool {
        !self.asks.is_empty()
    }

    pub fn is_working(&self) -> bool {
        self.turn.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(seq: u64, kind: EventKind) -> SessionEvent {
        SessionEvent { seq, at: 0, kind }
    }

    #[test]
    fn a_session_waits_on_the_user_while_an_ask_is_open_and_only_then() {
        let mut state = SessionState::default();
        state.apply(&event(1, EventKind::TurnStarted { turn: "t".into() }));
        assert!(state.is_working());
        assert!(!state.waits_on_the_user());
        state.apply(&event(
            2,
            EventKind::Asked {
                ask: "a".into(),
                question: Question::Permission {
                    tool: "Bash".into(),
                    summary: "rm -rf target".into(),
                },
            },
        ));
        assert!(state.waits_on_the_user());
        state.apply(&event(
            3,
            EventKind::AskClosed {
                ask: "a".into(),
                answer: Some(Reply::Allow { always: false }),
            },
        ));
        assert!(!state.waits_on_the_user());
        state.apply(&event(
            4,
            EventKind::TurnEnded {
                turn: "t".into(),
                usage: None,
            },
        ));
        assert!(!state.is_working());
    }

    #[test]
    fn an_event_already_applied_changes_nothing() {
        let mut state = SessionState::default();
        let ask = event(
            5,
            EventKind::Asked {
                ask: "a".into(),
                question: Question::Input {
                    prompt: "name?".into(),
                },
            },
        );
        assert!(state.apply(&ask));
        assert!(state.apply(&event(
            6,
            EventKind::AskClosed {
                ask: "a".into(),
                answer: None
            }
        )));
        assert!(!state.apply(&ask));
        assert!(!state.waits_on_the_user());
        assert_eq!(state.seq, 6);
    }

    #[test]
    fn a_queued_prompt_leaves_the_queue_once_dequeued() {
        let mut state = SessionState::default();
        state.apply(&event(
            1,
            EventKind::Queued {
                id: "q".into(),
                delivery: Delivery::FollowUp,
                text: "next".into(),
            },
        ));
        assert_eq!(state.queued, ["q"]);
        state.apply(&event(2, EventKind::Dequeued { id: "q".into() }));
        assert!(state.queued.is_empty());
    }

    #[test]
    fn events_are_written_flat_with_their_type() {
        let written = serde_json::to_value(event(
            7,
            EventKind::MessageDelta {
                message: "m".into(),
                content: Content::Text { text: "hi".into() },
            },
        ))
        .unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "seq": 7, "at": 0, "type": "message_delta", "message": "m",
                "content": { "kind": "text", "text": "hi" }
            })
        );
    }

    #[test]
    fn an_ask_is_written_flat_with_its_question_and_reads_back() {
        let asked = event(
            3,
            EventKind::Asked {
                ask: "a".into(),
                question: Question::Choice {
                    prompt: "Which?".into(),
                    options: vec!["one".into(), "two".into()],
                    multiple: false,
                },
            },
        );
        let written = serde_json::to_value(&asked).unwrap();
        assert_eq!(written["type"], "asked");
        assert_eq!(written["question"], "choice");
        assert_eq!(written["options"][1], "two");
        assert_eq!(
            serde_json::from_value::<SessionEvent>(written).unwrap(),
            asked
        );
    }

    #[test]
    fn what_fits_no_common_type_reads_back_as_the_agent_said_it() {
        let other = event(
            9,
            EventKind::Other {
                agent: "codex".into(),
                raw: serde_json::json!({ "method": "thread/compacted" }),
            },
        );
        let text = serde_json::to_string(&other).unwrap();
        assert_eq!(serde_json::from_str::<SessionEvent>(&text).unwrap(), other);
    }
}
