use translator_serving::{LaunchFailure, PairReading, PairRunning, Pairing};

fn main() -> Result<(), LaunchFailure> {
    let pairing = Pairing::from_arguments(std::env::args().skip(1).collect())?;
    match Pairing::launch(pairing)? {}
}
