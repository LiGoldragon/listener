use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use listener_library::Detail;
use listener_nexus_engine::{StartingNexus, report};
use listener_place::{StartFailure, Startup};
use nexus_serving::{BootstrapReading, NexusBootstrap};
use signal::{Restorable, Signal};
use std::{io, process::ExitCode};

/// The Nexus started from its encoded Startup and the bootstrap on standard
/// input; a failure is printed as its datom.
#[tokio::main]
async fn main() -> ExitCode {
    match started().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            report(&failure);
            ExitCode::FAILURE
        }
    }
}

async fn started() -> Result<(), StartFailure> {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(startup), None) = (arguments.next(), arguments.next()) else {
        return Err(StartFailure::StartupUnreadable);
    };
    let payload = STANDARD_NO_PAD
        .decode(startup.as_encoded_bytes())
        .map_err(|error| StartFailure::StartupInvalid(Detail(error.to_string())))?;
    let bootstrap = NexusBootstrap::read_bootstrap(io::stdin().lock())
        .map_err(|error| StartFailure::BootstrapUnreadable(Detail(error.to_string())))?;
    Signal::<Startup>::from(payload)
        .restore()
        .map_err(|error| StartFailure::StartupInvalid(Detail(format!("{error:?}"))))?
        .start(bootstrap)
        .await
}
