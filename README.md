# Adroit Link

The connection every Adroit server and client speaks: Noise over Unix sockets,
TCP and WebSocket, multiplexed streams and pairing. Which streams a program
opens, and what it sends on them, is the program's own.

```rust
use adroit_link::{Identity, byte_stream, connect};

let identity = Identity::load_or_create(state.join("client.key"))?;
let server = adroit_link::local::server_in(&server_state)?;
let socket = tokio::net::UnixStream::connect(server_state.join("link.sock")).await?;
let (read, write) = byte_stream(socket);
let link = connect(read, write, &identity, server).await?;

let mut stream = link.open("sessions")?;
stream.send(br#"{"op":"list"}"#.to_vec()).await?;
while let Some(message) = stream.recv().await? {
    // one whole message, as the server sent it
}
```

## Install

A library for Adroit's own servers and clients. Depend on a tagged release:

```toml
adroit-link = { git = "https://github.com/adroit-app/adroit-link", tag = "v0.1.0" }
```

## What is here

`adroit-link`: keys and fingerprints, byte-stream and WebSocket transports,
the Noise handshake, multiplexed streams with flow control, admission,
pairing by a six-digit code, and local registration of the server's own user.

It also builds for `wasm32-unknown-unknown` without the `native` feature, for
a browser client, with the browser's WebSocket as the transport
(`browser_web_socket`). Such a build sets `--cfg getrandom_backend="wasm_js"`,
as `.cargo/config.toml` does here.

The wire format is written out in [docs/spec/wire.md](docs/spec/wire.md), with
fixed vectors to check another implementation against.

## Development

Enter the development shell with `nix develop` (or copy `.envrc.sample` to
`.envrc` and `direnv allow`), then:

```sh
just fmt   # format every source
just ci    # everything CI runs: format check, lint, tests
```

The design lives in [docs/concept.md](docs/concept.md), the decisions behind it
in [docs/adr/](docs/adr/), and the behaviour it promises in
[docs/spec/](docs/spec/).

## License

MIT. See [LICENSE](LICENSE).
