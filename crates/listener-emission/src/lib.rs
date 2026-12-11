//! Generated local Listener vocabulary: the emissions the Nexus sends its
//! translator and the outcomes it is answered with, and the rendering of a
//! notice from the Nexus's Wording into the words it sends. With `emitting`, the
//! translator's end: how each emission is carried out, which the Nexus, using
//! the vocabulary alone, does not link.
#![forbid(unsafe_code)]
#[cfg(feature = "emitting")]
mod desktop;
#[cfg(feature = "emitting")]
mod emitting;
#[cfg(feature = "emitting")]
mod excerpt;
#[rustfmt::skip]
#[path = "generated.rs"]
mod generated;
#[cfg(feature = "emitting")]
mod live;
#[cfg(feature = "emitting")]
mod opus;
#[cfg(feature = "emitting")]
mod transcription;
mod wording;
pub use generated::*;
pub use wording::{CheckingWording, Rendering};

/// A position is an absolute boundary on the unpadded recording timeline.
/// Preserve its zero origin when a later backend has a different sample rate.
pub trait OnSampleClock {
    fn preceding(&self, rate: listener_library::SampleRate) -> Option<u64>;
}
impl OnSampleClock for SamplePosition {
    fn preceding(&self, rate: listener_library::SampleRate) -> Option<u64> {
        let first = u128::try_from(self.first.0).ok()?;
        let from = u128::try_from(self.sample_rate.0).ok().filter(|n| *n > 0)?;
        let to = u128::try_from(rate.0).ok().filter(|n| *n > 0)?;
        u64::try_from(first * to / from).ok()
    }
}
