//! Both Listener Nexus sockets speak `signal`'s exchange layer, which
//! `nexus-exchange` frames and `nexus-serving` serves.
//!
//! The query of every exchange is the Call with its Caller: `public_call::Input`
//! on the public socket, `meta_call::Input` on the meta socket. Each greets
//! with its `signal::Greeting::GREETING`: the digest of its `Input` composed with
//! that of its `Output`, each of which composes the digests of the Caller and
//! the carried Signal's own `Input` and `Output` it names.
//!
//! A call the Nexus refuses before it reaches its contract is a typed
//! refusal, `Refused`; the translator hands it on as its datom, which the
//! client prints as it prints any answer. Enveloping a call and reading its
//! answer are the translator's end of the wire, built with `datom`.

#[cfg(feature = "datom")]
use {
    crate::{meta_call, public_call},
    shared_translator::Caller,
    translator_contract::{Answered, Enveloping, NexusFailure},
};

/// The authored source of the public call contract (not its composed greeting).
pub const PUBLIC_CALL_ETHOS: &str = include_str!("../ethos/public-call.ethos");

/// The authored source of the meta call contract (not its composed greeting).
pub const META_CALL_ETHOS: &str = include_str!("../ethos/meta-call.ethos");

#[cfg(feature = "datom")]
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

/// A refusal, as the datom it is written as.
#[cfg(feature = "datom")]
trait Datom {
    fn datom(&self) -> String;
}
#[cfg(feature = "datom")]
impl<Refusal: datom_codec::Datomizable> Datom for Refusal {
    fn datom(&self) -> String {
        use protos::{Protosizable, Textualizable};
        self.datomize(Vec::new()).protosize().textualize()
    }
}

#[cfg(feature = "datom")]
impl Answered for public_call::Output {
    type Output = signal_listener::Output;

    fn answered(response: Self) -> Result<Self::Output, NexusFailure> {
        match response {
            Self::Answered(output) => Ok(output),
            Self::Refused(refusal) => Err(NexusFailure(refusal.datom())),
        }
    }
}

#[cfg(feature = "datom")]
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

#[cfg(feature = "datom")]
impl Answered for meta_call::Output {
    type Output = meta_signal_listener::Output;

    fn answered(response: Self) -> Result<Self::Output, NexusFailure> {
        match response {
            Self::Answered(output) => Ok(output),
            Self::Refused(refusal) => Err(NexusFailure(refusal.datom())),
        }
    }
}
