# Carry the link alone and leave the streams to each product

Status: Accepted. Supersedes 20261129-keep-the-protocol-and-the-link-in-one-repository.md.

## Context

Adroit is being rebuilt on the Agent Client Protocol. A conversation crosses
the link as ACP, which is not this repository's to define, and the rest of
what the new Adroit says lives in its own repository, which changes with its
server and its windows at once. The protocol and model here describe the
Adroit being replaced, and nothing else depends on the link through them.

## Decision

This repository carries the link alone: keys, transports, the handshake,
multiplexed streams, admission and pairing. Which streams a product opens and
what goes on them is the product's own, defined where the product is.

## Alternatives considered

- Keep a protocol here for the new Adroit. Every change to what a window and
  a server say would need a release of this repository first, for messages
  no other product reads.
- Keep the old protocol and model beside the link until nothing uses them.
  They would go on looking like a contract the new Adroit keeps.

## Consequences

- Programs that took the protocol or the model from here keep the revision
  they pinned, or carry their own copy.
- The wire specification ends at streams and their messages as bytes.
