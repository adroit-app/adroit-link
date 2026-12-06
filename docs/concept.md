# Concept

This document describes what Adroit Link is for and the ideas every design
decision rests on. It is rewritten in place as the concept evolves; decisions
built on it are recorded as ADRs.

## What it is

The connection between an Adroit server, which runs where the agents run, and
the clients that drive it: Desktop, the CLI, and later iOS and the Web. It is
one library: the transports, the handshake, the streams a link carries and
pairing.

## Who it is for

The authors of Adroit's server and clients. Through its wire spec, also the
author of a client in another language who never reads this code.

## Principles

- **One connection.** A client reaches everything a server offers through one
  link: the work, each session, each terminal, the files. Nothing else listens.
- **Trust is a key.** Each side is known by the fingerprint of its key and
  nothing else, over every transport. No certificates, no accounts, no
  passwords.
- **Local and remote are the same link.** A client on the server's machine
  speaks the same handshake and streams as one across the world. The only
  difference is that the server's own user needs no pairing.
- **The wire is written down.** Every byte a side sends is specified, with
  vectors to check against, so an implementation in another language is
  possible.

## What it does not do

- Say what goes on the streams. Each program names its streams and defines
  their messages; the link carries them as bytes.
- Reach a server from outside its network. Tailscale and the like do that.
- Decide what the server does with what a client asks.
- Keep anything a client shows. Each client keeps its own state.
