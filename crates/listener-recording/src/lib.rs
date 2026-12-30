//! The Nexus-owned recording session and its local typed vocabulary.
#[rustfmt::skip]
#[path = "generated.rs"]
mod generated;
pub use generated::*;

mod capturing;
mod naming;
#[allow(unsafe_code)]
mod native;

pub use capturing::{ControllingRecording, End, Recording, Refusal, Sign, StartingRecording};

pub use naming::{AudioLocating, random_bytes};

#[allow(unsafe_code)]
mod decoding;
pub use decoding::OpusDecoder;
