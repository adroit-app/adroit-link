//! The asking side of the work host's conversation, as a client reaches it on
//! any byte stream, such as a link's control stream: what the host says
//! first, a connection to send requests on and read events from, and asking
//! the host to stop.

use std::time::Duration;

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

/// What the conversation reads from.
pub type ReadHalf = Box<dyn AsyncRead + Send + Unpin>;

/// What the conversation writes to.
pub type WriteHalf = Box<dyn AsyncWrite + Send + Unpin>;

/// Any byte stream the conversation runs over, such as
/// `adroit_link::pipe(link.open("control")?)`.
pub trait ByteStream: AsyncRead + AsyncWrite + Send + 'static {}

impl<S: AsyncRead + AsyncWrite + Send + 'static> ByteStream for S {}

fn connect(stream: impl ByteStream) -> std::io::Result<(ReadHalf, WriteHalf)> {
    let (read, write) = tokio::io::split(stream);
    Ok((Box::new(read), Box::new(write)))
}

use crate::{Event, Hello, Request, decode, encode};

/// How long a work host is given to say hello.
const HELLO: Duration = Duration::from_secs(2);
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

/// A bounded frame reader whose partial input survives cancellation.
pub struct Frames<R> {
    reader: R,
    bytes: Vec<u8>,
}

impl<R: AsyncBufRead + Unpin> Frames<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            bytes: Vec::new(),
        }
    }
    pub async fn next(&mut self) -> std::io::Result<Option<String>> {
        read_frame(&mut self.reader, &mut self.bytes).await
    }
}

pub async fn read_line(
    reader: &mut (impl AsyncBufRead + Unpin),
) -> std::io::Result<Option<String>> {
    let mut bytes = Vec::new();
    read_frame(reader, &mut bytes).await
}

async fn read_frame(
    reader: &mut (impl AsyncBufRead + Unpin),
    bytes: &mut Vec<u8>,
) -> std::io::Result<Option<String>> {
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return if bytes.is_empty() {
                Ok(None)
            } else {
                Err(std::io::Error::other("truncated work protocol frame"))
            };
        }
        let n = available
            .iter()
            .position(|b| *b == b'\n')
            .map_or(available.len(), |p| p + 1);
        let ended = available[n - 1] == b'\n';
        if bytes.len() + n > MAX_FRAME {
            return Err(std::io::Error::other(
                "work protocol frame exceeds its limit",
            ));
        }
        bytes.extend_from_slice(&available[..n]);
        reader.consume(n);
        if ended {
            return String::from_utf8(std::mem::take(bytes))
                .map(Some)
                .map_err(|e| std::io::Error::other(e.to_string()));
        }
    }
}

/// What the work host at the other end of `stream` says: `None` where it
/// hangs up at once, and `Some(None)` where it says nothing it can be judged
/// by.
pub async fn hello(stream: impl ByteStream) -> Option<Option<Hello>> {
    let (read, _write) = connect(stream).ok()?;
    let said = tokio::time::timeout(HELLO, async {
        let line = read_line(&mut BufReader::new(read)).await.ok()??;
        decode::<Hello>(&line).ok()
    })
    .await;
    Some(said.ok().flatten())
}

/// Ask the work host at the other end of `stream` to stop, returning once it has taken the
/// request.
pub async fn ask_stop(stream: impl ByteStream) -> std::io::Result<()> {
    let (read, mut write) = connect(stream)?;
    write.write_all(b"{\"op\":\"stop\"}\n").await?;
    let mut lines = BufReader::new(read);
    // Its hello, then its word that it stops, or its hanging up.
    while read_line(&mut lines)
        .await?
        .is_some_and(|line| !line.contains("stopping"))
    {}
    Ok(())
}

/// The environments the work host at the other end of `stream` serves, which a window may
/// join.
pub async fn environments(
    stream: impl ByteStream,
) -> std::io::Result<Vec<crate::ServedEnvironment>> {
    let (read, mut write) = connect(stream)?;
    write.write_all(b"{\"op\":\"environments\"}\n").await?;
    let mut lines = Frames::new(BufReader::new(read));
    tokio::time::timeout(HELLO * 5, async {
        while let Some(line) = lines.next().await? {
            #[derive(serde::Deserialize)]
            struct Listed {
                environments: Vec<crate::ServedEnvironment>,
            }
            if let Ok(listed) = serde_json::from_str::<Listed>(&line) {
                return Ok(listed.environments);
            }
        }
        Err(std::io::Error::other(
            "the work host does not list its environments",
        ))
    })
    .await
    .map_err(|_| std::io::Error::other("the work host did not list its environments"))?
}

/// Ask the work host at the other end of `stream` to forget the environment `id` it serves,
/// with everything kept in it; an error says why it would not.
pub async fn forget_environment(stream: impl ByteStream, id: &str) -> std::io::Result<()> {
    let (read, mut write) = connect(stream)?;
    let asked = serde_json::json!({"op": "forget_environment", "id": id});
    write.write_all(format!("{asked}\n").as_bytes()).await?;
    let mut lines = Frames::new(BufReader::new(read));
    tokio::time::timeout(HELLO * 5, async {
        while let Some(line) = lines.next().await? {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "snake_case")]
            enum Reply {
                Forgotten(serde::de::IgnoredAny),
                Error(String),
            }
            match serde_json::from_str::<Reply>(&line) {
                Ok(Reply::Forgotten(_)) => return Ok(()),
                Ok(Reply::Error(why)) => return Err(std::io::Error::other(why)),
                Err(_) => continue,
            }
        }
        Err(std::io::Error::other(
            "the work host does not forget environments",
        ))
    })
    .await
    .map_err(|_| std::io::Error::other("the work host did not answer"))?
}

/// A connection to a work host, its hello read: the events it tells, and
/// the requests sent to it, to be used apart.
pub struct Connection {
    pub hello: Hello,
    pub events: Events,
    pub requests: Requests,
}

impl Connection {
    /// Connect to the work host at the other end of `stream` and read its hello, as a command
    /// does: in the environment `$ADROIT_ENVIRONMENT` names, which the host
    /// must already serve.
    pub async fn open(stream: impl ByteStream) -> std::io::Result<Self> {
        let environment = std::env::var("ADROIT_ENVIRONMENT").ok();
        Self::open_selecting(stream, environment.as_deref(), true).await
    }

    /// Discover a service without selecting or creating a working environment.
    pub async fn open_unscoped(stream: impl ByteStream) -> std::io::Result<Self> {
        Self::open_in(stream, None).await
    }

    /// Connect to the work host at the other end of `stream` in `environment`, as a window
    /// does, which creates it where the host serves none of that name.
    pub async fn open_in(
        stream: impl ByteStream,
        environment: Option<&str>,
    ) -> std::io::Result<Self> {
        Self::open_selecting(stream, environment, false).await
    }

    async fn open_selecting(
        stream: impl ByteStream,
        environment: Option<&str>,
        existing: bool,
    ) -> std::io::Result<Self> {
        let (read, mut write) = connect(stream)?;
        let mut lines = Frames::new(BufReader::new(read));
        let line = tokio::time::timeout(HELLO, lines.next())
            .await
            .map_err(|_| std::io::Error::other("the work host said no hello"))??
            .ok_or_else(|| std::io::Error::other("the work host hung up"))?;
        let mut hello: Hello = decode(line).map_err(std::io::Error::other)?;
        if let Some(id) = environment {
            if !adroit_model::paths::is_instance(id) {
                return Err(std::io::Error::other("Invalid work environment"));
            }
            let select = if existing {
                serde_json::json!({"op": "environment", "id": id, "existing": true})
            } else {
                serde_json::json!({"op": "environment", "id": id})
            };
            write.write_all(format!("{select}\n").as_bytes()).await?;
            let line = tokio::time::timeout(HELLO, lines.next())
                .await
                .map_err(|_| std::io::Error::other("work host does not support environments"))??
                .ok_or_else(|| std::io::Error::other("work host refused the environment"))?;
            let reply: serde_json::Value =
                serde_json::from_str(&line).map_err(std::io::Error::other)?;
            if reply.get("environment").and_then(|v| v.as_str()) != Some(id) {
                let error = reply.get("error").and_then(|v| v.as_str());
                return Err(std::io::Error::other(
                    error.unwrap_or("work host refused the environment"),
                ));
            }
            hello.mutation_epoch = Some(
                serde_json::from_value(reply["epoch"].clone()).map_err(std::io::Error::other)?,
            );
        }
        Ok(Self {
            hello,
            events: Events { lines },
            requests: Requests { write },
        })
    }
}

/// What a work host tells on a [`Connection`].
pub struct Events {
    lines: Frames<BufReader<ReadHalf>>,
}

impl Events {
    /// The next event the host tells; none once it hangs up.
    pub async fn next(&mut self) -> std::io::Result<Option<Event>> {
        while let Some(line) = self.lines.next().await? {
            if let Ok(event) = decode(&line) {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }
}

/// What is asked of a work host on a [`Connection`].
pub struct Requests {
    write: WriteHalf,
}

impl Requests {
    pub async fn send(&mut self, request: &Request) -> std::io::Result<()> {
        let bytes = encode(request);
        if bytes.len() > MAX_FRAME {
            return Err(std::io::Error::other("work request exceeds its limit"));
        }
        tokio::time::timeout(
            Duration::from_secs(5),
            self.write.write_all(bytes.as_bytes()),
        )
        .await
        .map_err(|_| std::io::Error::other("writing the work request timed out"))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancelling_a_partial_read_keeps_its_bytes_for_the_next_poll() {
        let (mut sent, read) = tokio::io::duplex(64);
        let mut frames = Frames::new(BufReader::with_capacity(2, read));
        sent.write_all("日".as_bytes()).await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(20), frames.next())
                .await
                .is_err()
        );
        sent.write_all("本語\nnext\n".as_bytes()).await.unwrap();
        assert_eq!(frames.next().await.unwrap().as_deref(), Some("日本語\n"));
        assert_eq!(frames.next().await.unwrap().as_deref(), Some("next\n"));
    }

    #[tokio::test]
    async fn frames_preserve_utf8_and_reject_partial_or_oversized_input() {
        let mut input = BufReader::with_capacity(2, "日本語\nnext\n".as_bytes());
        assert_eq!(
            read_line(&mut input).await.unwrap(),
            Some("日本語\n".into())
        );
        assert_eq!(read_line(&mut input).await.unwrap(), Some("next\n".into()));
        assert_eq!(read_line(&mut input).await.unwrap(), None);
        assert!(
            read_line(&mut BufReader::new(&b"unfinished"[..]))
                .await
                .is_err()
        );
        assert!(
            read_line(&mut BufReader::new(&b"\xff\n"[..]))
                .await
                .is_err()
        );
        let oversized = vec![b'x'; MAX_FRAME + 1];
        assert!(
            read_line(&mut BufReader::new(oversized.as_slice()))
                .await
                .is_err()
        );
    }
}
