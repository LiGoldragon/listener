//! The Listener the shared translator serves.
#![forbid(unsafe_code)]

use listener_wire::ListenerNexus;
use translator_serving::{Translating, Translator};

/// The shared translator serves Listener's two calls and its native
/// emissions; this names them.
pub struct ListenerTranslator;

impl Translator for ListenerTranslator {
    type Component = ListenerNexus;
}

impl Translating for ListenerTranslator {
    type PublicCall = listener_wire::public_call::Input;
    type MetaCall = listener_wire::meta_call::Input;
    type Emission = listener_emission::Emission;
}
