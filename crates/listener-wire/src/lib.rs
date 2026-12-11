//! The Listener Nexus's own wire: its two call contracts and its name. The
//! exchange layer, the lanes and the admission they share are every Nexus's,
//! in `nexus-exchange`, and the bootstrap a Nexus starts with is every
//! Nexus's, in `nexus-serving`.
#![forbid(unsafe_code)]

pub mod exchange;
// Generated wire variants carry complete answers and must retain their layout.
#[allow(clippy::large_enum_variant)]
pub mod meta_call;
#[allow(clippy::large_enum_variant)]
pub mod public_call;

use nexus_exchange::{ComponentName, ComponentTitle, Named};

/// The Listener Nexus, which its sockets are named after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListenerNexus;

impl Named for ListenerNexus {
    fn name() -> ComponentName {
        ComponentName(listener_place::COMPONENT.into())
    }

    fn title() -> ComponentTitle {
        ComponentTitle("Listener Nexus".into())
    }
}
