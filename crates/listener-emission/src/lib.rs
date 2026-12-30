//! The Listener's emissions: what its Nexus wants done in the world, typed, and
//! the outcome of each. With `emitting`, the translator's end: how each is done
//! and the words of a notice, which the Nexus, taking the types alone, does not
//! link.
#![forbid(unsafe_code)]
#[cfg(feature = "emitting")]
mod asking;
#[cfg(feature = "emitting")]
mod desktop;
#[cfg(feature = "emitting")]
mod emitting;
// An emission is moved once, onto the wire.
#[allow(clippy::large_enum_variant)]
#[rustfmt::skip]
#[path = "generated/emission.rs"]
mod generated;
#[cfg(feature = "emitting")]
mod hearing;
#[cfg(feature = "emitting")]
mod live;
#[cfg(feature = "emitting")]
mod opus;
#[cfg(feature = "emitting")]
mod parts;
#[cfg(feature = "emitting")]
#[rustfmt::skip]
#[path = "generated/programs.rs"]
mod programs;
mod progress;
#[cfg(feature = "emitting")]
mod quality;
#[cfg(feature = "emitting")]
mod words;
pub use generated::*;
#[cfg(feature = "emitting")]
pub use {programs::Programs, words::Words};
