use std::time::Duration;

use super::*;
use adroit_link::{Accepted, Origin, PeerFile, Peers, Server, byte_stream};

#[tokio::test]
async fn a_key_kept_as_its_secret_is_the_same_key() {
    let key = Key::generate();
    let again = Key::from_secret(key.secret()).unwrap();
    assert_eq!(again.fingerprint(), key.fingerprint());
    assert!(Key::from_secret(vec![0; 3]).is_err());
}

#[tokio::test]
async fn a_paired_key_links_and_its_streams_carry_messages() {
    let dir = tempfile::tempdir().unwrap();
    let peers = Arc::new(PeerFile::open(dir.path().join("peers.json")).unwrap());
    let server = Arc::new(Server::new(Identity::generate(), peers.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let serving = {
        let server = server.clone();
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let (read, write) = byte_stream(stream);
                if let Ok(Accepted::Link(mut connection)) =
                    server.accept(read, write, Origin::Elsewhere).await
                {
                    let mut stream = connection.accept().await.unwrap();
                    while let Ok(Some(message)) = stream.recv().await {
                        stream.send(message).await.unwrap();
                    }
                    return;
                }
            }
        })
    };
    let key = Key::generate();
    let fingerprint: Fingerprint = key.fingerprint().parse().unwrap();
    peers.enroll(fingerprint, "phone").unwrap();
    let link = connect(address, key, server.identity().fingerprint().to_string())
        .await
        .unwrap();
    let stream = link.open("control".into()).unwrap();
    stream.send(b"hello".to_vec()).await.unwrap();
    let echoed = tokio::time::timeout(Duration::from_secs(10), stream.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(echoed.as_deref(), Some(&b"hello"[..]));
    stream.finish();
    drop(link);
    let _ = tokio::time::timeout(Duration::from_secs(5), serving).await;
}
