use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use listener_nexus_engine::StartingNexus;
use listener_place::Startup;
use nexus_serving::{BootstrapReading, NexusBootstrap};
use signal::{Restorable, Signal};
use std::{error::Error, io};

/// The Nexus started from its encoded Startup and the bootstrap on standard
/// input.
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let startup = std::env::args_os().nth(1).unwrap_or_default();
    let bootstrap = NexusBootstrap::read_bootstrap(io::stdin().lock())?;
    Signal::<Startup>::from(STANDARD_NO_PAD.decode(startup.as_encoded_bytes())?)
        .restore()?
        .start(bootstrap)
        .await
}
