//! The Listener's Nexus: what it keeps, and what it has its translator do.
#![forbid(unsafe_code)]
mod effects;
mod journal;
mod owner;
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
use rustix::{net::sockopt::socket_peercred, process::geteuid};
use serving::{Bounds, Dispatcher};
use shared_translator::ProcessId;
use signal::{Capacious, FrameCapacity};
use std::{
    error::Error,
    os::unix::{fs::DirBuilderExt, net::UnixStream},
    path::Path,
    sync::Arc,
    time::Duration,
};
use tokio::sync::{Mutex, mpsc};

pub trait StartingNexus {
    /// Starts the Nexus the pair launcher bootstrapped: its place, its admission
    /// and the translator it is paired with. The bootstrap's place is the place.
    fn start(
        self,
        bootstrap: NexusBootstrap,
    ) -> impl Future<Output = Result<(), Box<dyn Error + Send + Sync>>> + Send;
}
impl StartingNexus for Startup {
    async fn start(self, bootstrap: NexusBootstrap) -> Result<(), Box<dyn Error + Send + Sync>> {
        let place = bootstrap.place.clone();
        let backlog = match &self {
            Self::Create(create) => &create.publication_capacity,
            Self::Open(capacity) => capacity,
        };
        let capacity = Capacity(backlog.0);
        let admission = ValidAdmission::try_from(&bootstrap.admission)?;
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
        let translator = bootstrap.peer_identity.process_id;
        let listeners = Arc::new(Listeners::<ListenerNexus>::bind(
            &place,
            admission,
            bootstrap.peer_identity,
        )?);
        listeners.publish_public(listeners.stage_public()?);
        // Nothing begins before the paired translator listens: recovery would
        // otherwise claim a delivery and send emissions no translator takes.
        listening(
            &listeners.paths().translator,
            translator,
            admission.retry_delay,
        )
        .await;
        let (failed, mut failure) = mpsc::unbounded_channel();
        let effects = Effects {
            emission: Arc::new(EmissionLane::from(listeners.paths().translator.clone())),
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
            ended = owner.run(recovery, inbox) => Ok(ended?),
        }
    }
}

/// Ends when the paired translator listens at its socket, as the kernel names
/// the process that does.
async fn listening(socket: &Path, translator: ProcessId, retry_delay: Duration) {
    while !UnixStream::connect(socket)
        .and_then(|stream| Ok(socket_peercred(&stream)?))
        .is_ok_and(|peer| i64::from(peer.pid.as_raw_nonzero().get()) == translator.0)
    {
        tokio::time::sleep(retry_delay).await;
    }
}

/// Whether the peer connected to a meta stream is this Nexus's own user, as the
/// kernel records it at connect; any other peer's stream is closed unserved.
fn stream_is_own(stream: &UnixStream) -> bool {
    socket_peercred(stream).is_ok_and(|peer| peer.uid == geteuid())
}
