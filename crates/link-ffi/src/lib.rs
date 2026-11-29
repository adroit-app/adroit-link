//! Adroit Link for Swift. A client keeps its [`Key`] in the Keychain, pairs
//! once with a server by the code the server's operator types, then
//! [`connect`]s and opens streams on the [`Link`].

use std::sync::Arc;

use adroit_link::{Connection, Fingerprint, Identity, PairingCode, StreamReceiver, StreamSender};

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum LinkError {
    #[error("{0}")]
    Failed(String),
}

fn failed(error: impl std::fmt::Display) -> LinkError {
    LinkError::Failed(error.to_string())
}

/// This client's key.
#[derive(uniffi::Object)]
pub struct Key(Identity);

#[uniffi::export]
impl Key {
    #[uniffi::constructor]
    pub fn generate() -> Arc<Self> {
        Arc::new(Self(Identity::generate()))
    }

    /// The key whose secret the Keychain kept.
    #[uniffi::constructor]
    pub fn from_secret(secret: Vec<u8>) -> Result<Arc<Self>, LinkError> {
        let secret: [u8; 32] = secret
            .try_into()
            .map_err(|_| failed("a key's secret is 32 bytes"))?;
        Ok(Arc::new(Self(Identity::from_secret(secret))))
    }

    /// The secret, for the Keychain to keep.
    pub fn secret(&self) -> Vec<u8> {
        self.0.secret().to_vec()
    }

    pub fn fingerprint(&self) -> String {
        self.0.fingerprint().to_string()
    }
}

/// Pairs with the server at `address` (`host:port`) under `name`, proving
/// `code`, and returns the server's fingerprint to keep.
#[uniffi::export(async_runtime = "tokio")]
pub async fn pair(
    address: String,
    key: Arc<Key>,
    name: String,
    code: String,
) -> Result<String, LinkError> {
    let code: PairingCode = code.parse().map_err(failed)?;
    let stream = tokio::net::TcpStream::connect(&address)
        .await
        .map_err(failed)?;
    let (read, write) = adroit_link::byte_stream(stream);
    let server = adroit_link::pair(read, write, &key.0, &name, &code, || {})
        .await
        .map_err(failed)?;
    Ok(server.to_string())
}

/// A link to the server at `address`, known by `server`'s fingerprint.
#[uniffi::export(async_runtime = "tokio")]
pub async fn connect(
    address: String,
    key: Arc<Key>,
    server: String,
) -> Result<Arc<Link>, LinkError> {
    let server: Fingerprint = server.parse().map_err(failed)?;
    let stream = tokio::net::TcpStream::connect(&address)
        .await
        .map_err(failed)?;
    let (read, write) = adroit_link::byte_stream(stream);
    let connection = adroit_link::connect(read, write, &key.0, server)
        .await
        .map_err(failed)?;
    Ok(Arc::new(Link(connection)))
}

/// One link to a server; dropping it closes the link.
#[derive(uniffi::Object)]
pub struct Link(Connection);

#[uniffi::export]
impl Link {
    /// A stream the server knows by `name`, such as `control` or
    /// `session/<id>`.
    pub fn open(&self, name: String) -> Result<Arc<LinkStream>, LinkError> {
        let (sender, receiver) = self.0.open(name).map_err(failed)?.split();
        Ok(Arc::new(LinkStream {
            sender,
            receiver: tokio::sync::Mutex::new(receiver),
        }))
    }

    pub fn server(&self) -> String {
        self.0.remote().to_string()
    }
}

/// Messages in both directions under one name.
#[derive(uniffi::Object)]
pub struct LinkStream {
    sender: StreamSender,
    receiver: tokio::sync::Mutex<StreamReceiver>,
}

#[uniffi::export(async_runtime = "tokio")]
impl LinkStream {
    pub async fn send(&self, message: Vec<u8>) -> Result<(), LinkError> {
        self.sender.send(message).await.map_err(failed)
    }

    /// The next message, or `None` once the server ended the stream.
    pub async fn recv(&self) -> Result<Option<Vec<u8>>, LinkError> {
        self.receiver.lock().await.recv().await.map_err(failed)
    }

    /// Sends nothing more.
    pub fn finish(&self) {
        self.sender.finish();
    }
}

#[cfg(test)]
mod tests;
