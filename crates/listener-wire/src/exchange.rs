//! Both Listener Nexus sockets speak `signal`'s exchange layer, which
//! `nexus-exchange` frames and `nexus-serving` serves.
//!
//! The query of every exchange is the Call with its Caller: `public_call::Input`
//! on the public socket, `meta_call::Input` on the meta socket. Each greets
//! with the generated digest of its contract and its imports.

use crate::{meta_call, public_call};
use shared_translator::Caller;
use translator_contract::{Answered, Enveloping, NexusFailure};

/// The authored source of the public call contract (not its composed greeting).
pub const PUBLIC_CALL_ETHOS: &str = include_str!("../ethos/public-call.ethos");

/// The authored source of the meta call contract (not its composed greeting).
pub const META_CALL_ETHOS: &str = include_str!("../ethos/meta-call.ethos");

impl Enveloping for public_call::Input {
    type Caller = Caller;
    type Input = signal_listener::Input;
    type Response = public_call::Output;

    fn enveloped(caller: Caller, input: Self::Input) -> Self {
        Self::Call(public_call::Call_Data {
            caller,
            public_input: input,
        })
    }
}

impl Answered for public_call::Output {
    type Output = signal_listener::Output;

    fn answered(response: Self) -> Result<Self::Output, NexusFailure> {
        match response {
            Self::Answered(output) => Ok(output),
            Self::Failed(message) => Err(NexusFailure(message)),
        }
    }
}

impl Enveloping for meta_call::Input {
    type Caller = Caller;
    type Input = meta_signal_listener::Input;
    type Response = meta_call::Output;

    fn enveloped(caller: Caller, input: Self::Input) -> Self {
        Self::Call(meta_call::Call_Data {
            caller,
            meta_input: input,
        })
    }
}

impl Answered for meta_call::Output {
    type Output = meta_signal_listener::Output;

    fn answered(response: Self) -> Result<Self::Output, NexusFailure> {
        match response {
            Self::Answered(output) => Ok(output),
            Self::Failed(message) => Err(NexusFailure(message)),
        }
    }
}
