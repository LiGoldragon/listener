//! Generated local Listener vocabulary; effect bodies are a later stage.
#![forbid(unsafe_code)]
#[rustfmt::skip]
#[path = "generated.rs"]
mod generated;
pub use generated::*;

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
