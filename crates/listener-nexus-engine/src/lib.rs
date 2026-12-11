//! Listener's typed runtime, without a dependency on a text codec.
#![forbid(unsafe_code)]
mod effects;
mod journal;
mod owner;
mod readiness;
mod serving;

use effects::Effects;
use listener_memory::{CreatingMemory, MemoryDefinition, OpeningMemory};
use listener_place::{Preparing, STORE_FILE, Startup};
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
use std::{io, os::unix::fs::DirBuilderExt, os::unix::net::UnixStream, path::Path, sync::Arc};
use tokio::sync::{Mutex, mpsc};

pub trait StartingNexus {
    /// Starts the Nexus the pair launcher bootstrapped: its place, its admission
    /// and the translator it is paired with. The bootstrap's place is the place.
    fn start(
        self,
        bootstrap: NexusBootstrap,
    ) -> impl std::future::Future<Output = Result<(), Box<dyn std::error::Error>>> + Send;
}
impl StartingNexus for Startup {
    async fn start(self, bootstrap: NexusBootstrap) -> Result<(), Box<dyn std::error::Error>> {
        let place = bootstrap.place.clone();
        let backlog = match &self {
            Self::Create(create) => &create.publication_capacity,
            Self::Open(capacity) => capacity,
        };
        if usize::try_from(backlog.0).ok().is_none_or(|size| size == 0) {
            return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
        }
        let capacity = Capacity(backlog.0);
        let admission = ValidAdmission::try_from(&bootstrap.admission)
            .map_err(|message| format!("invalid bootstrap admission: {message}"))?;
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
                definition.create(create.configuration)?
            }
            Startup::Open(_) => definition.open()?,
        };
        let listeners = Arc::new(Listeners::<ListenerNexus>::bind(
            &place,
            admission,
            bootstrap.peer_identity,
        )?);
        listeners.publish_public(listeners.stage_public()?);
        let (failed, mut failure) = mpsc::unbounded_channel();
        let translator = TranslatorWatch::arm(&listeners.paths().translator)?.spawn(failed.clone());
        let effects = Effects {
            emission: Arc::new(EmissionLane::from(listeners.paths().translator.clone())),
            translator,
            frame_capacity: FrameCapacity::from(admission.frame_capacity).capacity_bytes(),
            frame_deadline: admission.deadline,
            desktop: Mutex::new(()),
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
                        let _ = meta_failed.send(error);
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
                        let _ = failed.send(error);
                        return;
                    }
                }
            }
        });
        tokio::select! {
            Some(error) = failure.recv() => Err(error.into()),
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
            eprintln!("listener meta peer credentials unreadable: {error}");
            false
        }
    }
}
