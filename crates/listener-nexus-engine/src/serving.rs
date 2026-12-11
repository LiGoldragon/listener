//! The Listener Nexus's bodies for `nexus-serving`: who is admitted, how a
//! call reaches the owner, and what its answer is. Every call carries the
//! translator's caller evidence, and each exchange is answered once or with a
//! subscription's frames.
use crate::owner::{Event, Reply};
use listener_wire::{ListenerNexus, meta_call, public_call};
use meta_signal_listener as meta;
use nexus_serving::{
    MetaAnswering, PeerAdmitting, PublicServing, Reply as Serving, SubscriptionClosing,
    TransportBounded,
};
use shared_translator::Caller;
use signal::FrameCapacity;
use signal_listener as ordinary;
use std::{sync::Arc, time::Duration};
use tokio::sync::{mpsc, oneshot};

/// The bounds the public socket is served within: the bootstrap admission's.
pub struct Bounds {
    pub transport_timeout: Duration,
    pub frame_capacity: FrameCapacity,
}
impl TransportBounded for Bounds {
    fn transport_timeout(&self) -> Duration {
        self.transport_timeout
    }
    fn frame_capacity(&self) -> FrameCapacity {
        self.frame_capacity
    }
}

/// What a public connection was admitted as when it was accepted.
pub enum Authority {
    Translator,
    Own,
    Foreign,
}

/// The Nexus's bodies: each call is sent to the owner and answered with what
/// the owner replies.
#[derive(Clone)]
pub struct Dispatcher {
    events: mpsc::UnboundedSender<Event>,
    bounds: Arc<Bounds>,
}
impl Dispatcher {
    pub fn new(events: mpsc::UnboundedSender<Event>, bounds: Bounds) -> Self {
        Self {
            events,
            bounds: Arc::new(bounds),
        }
    }
    pub fn bounds(&self) -> Arc<Bounds> {
        Arc::clone(&self.bounds)
    }
}

/// Whether a caller is the user the Nexus runs as.
trait SharingLogin {
    fn is_own(&self) -> bool;
}
impl SharingLogin for Caller {
    fn is_own(&self) -> bool {
        self.user_id.0 == i64::from(rustix::process::geteuid().as_raw())
    }
}

impl PeerAdmitting for Dispatcher {
    type Authority = Authority;

    fn translator() -> Authority {
        Authority::Translator
    }

    fn peer(&self, caller: &Caller) -> Authority {
        if caller.is_own() {
            Authority::Own
        } else {
            Authority::Foreign
        }
    }
}

/// What the owner is asked, and how it answers.
trait Asking {
    /// Sends the owner the event made with the channel it answers on, and
    /// waits for the reply: the exchange's attempt runs on the blocking pool.
    fn ask<Answer>(&self, event: impl FnOnce(oneshot::Sender<Answer>) -> Event) -> Option<Answer>;
}
impl Asking for Dispatcher {
    fn ask<Answer>(&self, event: impl FnOnce(oneshot::Sender<Answer>) -> Event) -> Option<Answer> {
        let (answer, wait) = oneshot::channel();
        self.events.send(event(answer)).ok()?;
        wait.blocking_recv().ok()
    }
}

impl PublicServing for Dispatcher {
    type Component = ListenerNexus;
    type Query = public_call::Input;
    type Response = public_call::Output;
    type Output = ordinary::Output;
    type State = Vec<listener_library::JobState>;
    type Change = ordinary::JobChange;
    type Configuration = Bounds;
    type Authority = Authority;
    type Grant = ();
    type Input = ordinary::Input;

    fn configuration(&self) -> Option<Arc<Bounds>> {
        Some(self.bounds())
    }

    /// A call is admitted from the translator or from the Nexus's own user,
    /// and only when the caller it carries is that user.
    fn admitted(
        &self,
        authority: &Authority,
        _caller: &Caller,
        query: public_call::Input,
    ) -> Option<((), ordinary::Input)> {
        let public_call::Input::Call(call) = query;
        match authority {
            Authority::Translator | Authority::Own if call.caller.is_own() => {
                Some(((), call.public_input))
            }
            _ => None,
        }
    }

    fn answer(
        &self,
        (): (),
        input: ordinary::Input,
        _configuration: Arc<Bounds>,
    ) -> Serving<ordinary::Output, Self::State, Self::Change> {
        let Some(Reply { answer, after }) = self.ask(|reply| Event::Ordinary(input, reply)) else {
            return Serving::Once(ordinary::Output::Refused(
                ordinary::Refused_Data::Unwritable,
            ));
        };
        match answer {
            ordinary::Answer::Once(output) => {
                let _ = self.events.send(Event::Replied(after));
                Serving::Once(output)
            }
            ordinary::Answer::Subscribed(subscription) => Serving::Subscribed(subscription),
        }
    }

    fn carried(&self, _: &(), _: &Arc<SubscriptionClosing>) -> bool {
        true
    }

    fn answered(output: ordinary::Output) -> public_call::Output {
        public_call::Output::Answered(output)
    }

    fn subscribed(frame: signal::Frame<Self::State, Self::Change>) -> ordinary::Output {
        ordinary::Output::Subscribed(frame)
    }
}

impl MetaAnswering for Dispatcher {
    type Component = ListenerNexus;
    type Query = meta_call::Input;
    type Response = meta_call::Output;
    type State = listener_library::Configuration;
    type Change = meta::Set;

    fn answer(
        &self,
        query: meta_call::Input,
    ) -> Serving<meta_call::Output, Self::State, Self::Change> {
        let meta_call::Input::Call(call) = query;
        if !call.caller.is_own() {
            return Serving::Once(meta_call::Output::Failed(format!(
                "caller {:?} is not the user of this Nexus",
                call.caller.user_id
            )));
        }
        let Some(crate::owner::MetaReply { answer, after }) =
            self.ask(|reply| Event::Meta(call.meta_input, reply))
        else {
            return Serving::Once(meta_call::Output::Failed(
                "the Nexus has no owner".to_owned(),
            ));
        };
        match answer {
            meta::Answer::Once(output) => {
                let _ = self.events.send(Event::Replied(after));
                Serving::Once(meta_call::Output::Answered(output))
            }
            meta::Answer::Subscribed(subscription) => Serving::Subscribed(subscription),
        }
    }

    fn subscribed(frame: signal::Frame<Self::State, Self::Change>) -> meta_call::Output {
        meta_call::Output::Answered(meta::Output::Subscribed(frame))
    }
}
