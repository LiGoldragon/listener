//! The Listener's Nexus: what it keeps, and what it has its translator do. It
//! runs in its place, the directory it is started in.
mod answering;
mod effects;
mod journal;
mod owner;

use answering::{Answering, Asked};
use listener_memory::{MemoryDefinition, OpeningMemory, STORE};
use owner::{Owner, Running};
use std::{error::Error, path, process::ExitCode};
use tokio::{
    runtime::{Handle, Runtime},
    sync::mpsc,
};
use translator_contract::{CLASSIC_STOCK_LIMITS, NEXUS, NEXUS_META, Serving};

/// It ends when its store cannot be written, and waits for no outcome then but
/// that of its notices.
fn main() -> Result<ExitCode, Box<dyn Error + Send + Sync>> {
    let runtime = Runtime::new()?;
    let ended = runtime.block_on(run());
    runtime.shutdown_background();
    ended
}

async fn run() -> Result<ExitCode, Box<dyn Error + Send + Sync>> {
    let memory = match (MemoryDefinition {
        path: path::absolute(STORE)?,
    })
    .open()
    {
        Ok(memory) => memory,
        Err(ref error @ listener_memory::Error::TruncatedStore { ref path, .. }) => {
            let store = listener_emission::StorePath(path.display().to_string());
            eprintln!("{error}");
            let _ =
                effects::emitted(listener_emission::Emission::NotifyTruncatedStore(store)).await;
            // EX_CONFIG: the service must wait for the owner to restore the store.
            return Ok(ExitCode::from(78));
        }
        Err(error) => return Err(error.into()),
    };
    let (events, inbox) = mpsc::unbounded_channel();
    let asked = Asked {
        events: events.clone(),
        runtime: Handle::current(),
    };
    let by_meta = asked.clone();
    NEXUS_META
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(move |stream| by_meta.meta(stream))?;
    NEXUS
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(move |stream| asked.ordinary(stream))?;
    // It claims the text that is next, so nothing may fail after it.
    let (owner, recovery) = Owner::recover(memory, events)?;
    owner.run(recovery, inbox).await?;
    Ok(ExitCode::SUCCESS)
}
