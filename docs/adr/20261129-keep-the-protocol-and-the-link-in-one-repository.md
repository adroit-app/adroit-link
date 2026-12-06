# Keep the protocol and the link in one repository

Status: Superseded by 20261206-carry-the-link-alone-and-leave-the-streams-to-each-product.md.

## Context

Adroit splits into a server and clients in repositories of their own, which
must all speak the same messages over the same connection.

## Decision

The link, the protocol carried on it and the data model the protocol
describes live in one repository, released together, and every server and
client depends on it alone for what they say to each other.

## Alternatives considered

- A repository for the protocol and another for the link. A protocol change
  and a link change are released together anyway, and the two would be kept in
  step by hand.
- Each repository keeping its own copy. The copies would drift, which is what
  a shared contract is to prevent.

## Consequences

- Servers and clients depend on tagged releases of this repository.
- The wire format is specified here, with the vectors that check it.
