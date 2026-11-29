//! Adroit Link: the one connection between an Adroit server and a client.
//!
//! A transport ([`wire`]) carries a Noise handshake ([`noise`]) that checks
//! both sides' keys by fingerprint, and the encrypted channel it leaves
//! carries any number of named streams ([`mux`]). A server admits a client
//! whose key it knows ([`admit`]); one it does not know yet pairs with a short
//! code ([`pair`]), and on the server's own machine a client of the same user
//! is registered without one ([`local`]).

pub mod admit;
mod error;
mod key;
pub mod local;
pub mod mux;
pub mod noise;
pub mod pair;
mod peers;
pub mod pipe;
pub mod wire;

pub use admit::*;
pub use error::*;
pub use key::*;
pub use mux::*;
pub use noise::*;
pub use pair::*;
pub use peers::*;
pub use pipe::*;
pub use wire::*;
