//! Listener's typed runtime. Its words are the Wording it keeps; what it
//! cannot start for is a typed `StartFailure`, which its `main` prints as a
//! datom.
#![forbid(unsafe_code)]
mod effects;
mod journal;
mod owner;
mod readiness;
mod serving;

use effects::Effects;
use listener_library::Detail;
use listener_memory::{CreatingMemory, InspectingMemory, MemoryDefinition, OpeningMemory};
use listener_place::{Preparing, STORE_FILE, StartFailure, Startup};
use listener_wire::ListenerNexus;
use nexus::Capacity;
use nexus_exchange::ValidAdmission;
use nexus_serving::{
    ConnectionServing, EmissionLane, Listeners, Listening, MetaConnection, MetaServing,
    NexusBootstrap, PublicConnection,
};
use owner::{Owner, Running};
use readiness::TranslatorWatch;
use serving::{Bounds, Dispatcher};
use signal::{Capacious, FrameCapacity};
use std::{os::unix::fs::DirBuilderExt, os::unix::net::UnixStream, path::Path, sync::Arc};
use tokio::sync::{Mutex, mpsc, watch};

/// A refusal of the store, as the failure to start it is.
pub(crate) trait Refusing {
    fn refused(self) -> StartFailure;
}
impl Refusing for listener_memory::Error {
    fn refused(self) -> StartFailure {
        StartFailure::StoreRefused(Detail(format!("{self:?}")))
    }
}

pub trait StartingNexus {
    /// Starts the Nexus the pair launcher bootstrapped: its place, its admission
    /// and the translator it is paired with. The bootstrap's place is the place.
    fn start(
        self,
        bootstrap: NexusBootstrap,
    ) -> impl std::future::Future<Output = Result<(), StartFailure>> + Send;
}
impl StartingNexus for Startup {
    async fn start(self, bootstrap: NexusBootstrap) -> Result<(), StartFailure> {
        let place = bootstrap.place.clone();
        let backlog = match &self {
            Self::Create(create) => &create.publication_capacity,
            Self::Open(capacity) => capacity,
        };
        if usize::try_from(backlog.0).ok().is_none_or(|size| size == 0) {
            return Err(StartFailure::StartupUnreadable);
        }
        let capacity = Capacity(backlog.0);
        let admission = ValidAdmission::try_from(&bootstrap.admission)
            .map_err(|message| StartFailure::AdmissionInvalid(Detail(message.to_owned())))?;
        place.prepare()?;
        let definition = MemoryDefinition {
            path: Path::new(&place.state.0).join(STORE_FILE),
        };
        let memory = match self {
            Startup::Create(create) => {
                std::fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(&place.state.0)?;
                definition
                    .create(create.configuration)
                    .map_err(Refusing::refused)?
            }
            Startup::Open(_) => definition.open().map_err(Refusing::refused)?,
        };
        // The words the next notice is said in: the Wording kept, as the owner
        // changes it.
        let wording = watch::Sender::new(
            memory
                .inspect()
                .map_err(Refusing::refused)?
                .configuration
                .wording,
        );
        let translator = bootstrap.peer_identity.process_id;
        let listeners = Arc::new(Listeners::<ListenerNexus>::bind(
            &place,
            admission,
            bootstrap.peer_identity,
        )?);
        listeners.publish_public(listeners.stage_public()?);
        // Nothing begins before the paired translator listens: recovery would
        // otherwise claim a delivery and send emissions no translator takes.
        TranslatorWatch::arm(&listeners.paths().translator, translator)?
            .listening()
            .await?;
        let (failed, mut failure) = mpsc::unbounded_channel();
        let effects = Effects {
            emission: Arc::new(EmissionLane::from(listeners.paths().translator.clone())),
            frame_capacity: FrameCapacity::from(admission.frame_capacity).capacity_bytes(),
            frame_deadline: admission.deadline,
            desktop: Mutex::new(()),
            wording,
        };
        let (events, inbox) = mpsc::unbounded_channel();
        let (owner, recovery) = Owner::recover(memory, capacity, events.clone(), effects)?;
        let dispatcher = Dispatcher::new(
            events,
            Bounds {
                transport_timeout: admission.deadline,
                frame_capacity: FrameCapacity::from(admission.frame_capacity),
            },
        );
        let runtime = tokio::runtime::Handle::current();
        let meta = Arc::new(dispatcher.clone());
        let meta_listeners = Arc::clone(&listeners);
        let meta_runtime = runtime.clone();
        let meta_failed = failed.clone();
        std::thread::spawn(move || {
            loop {
                match meta_listeners.accept_meta() {
                    Ok(stream) => {
                        if !stream_is_own(&stream) {
                            continue;
                        }
                        meta_runtime.spawn(MetaConnection::<Dispatcher>::serve(
                            stream,
                            Arc::clone(&meta),
                            admission,
                        ));
                    }
                    Err(error) => {
                        let _ = meta_failed.send(StartFailure::from(error));
                        return;
                    }
                }
            }
        });
        std::thread::spawn(move || {
            loop {
                match listeners.accept_public(&dispatcher) {
                    Ok(accepted) => {
                        runtime.spawn(PublicConnection::<Dispatcher>::serve(
                            accepted.stream,
                            accepted.authority,
                            dispatcher.clone(),
                            dispatcher.bounds(),
                        ));
                    }
                    Err(error) => {
                        let _ = failed.send(StartFailure::from(error));
                        return;
                    }
                }
            }
        });
        tokio::select! {
            Some(error) = failure.recv() => Err(error),
            () = owner.run(recovery, inbox) => Ok(()),
        }
    }
}

/// Whether the peer connected to a meta stream is this Nexus's own user, as the
/// kernel records it at connect; any other peer's stream is closed unserved.
fn stream_is_own(stream: &UnixStream) -> bool {
    match rustix::net::sockopt::socket_peercred(stream) {
        Ok(peer) => peer.uid == rustix::process::geteuid(),
        Err(error) => {
            report(&StartFailure::PeerCredentialsUnreadable(Detail(
                error.to_string(),
            )));
            false
        }
    }
}

/// A failure printed on standard error as its datom.
pub fn report(failure: &StartFailure) {
    use listener_place::Reporting;
    eprintln!("{}", failure.datom());
}
