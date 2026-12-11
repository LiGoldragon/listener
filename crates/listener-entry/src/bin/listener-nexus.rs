use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use listener_entry::ReadingLaunch;
use listener_library::Detail;
use listener_place::{ENGINE, Reporting, StartFailure, Startup};
use signal::{ByteViewable, Signalizable};
use std::{
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

/// Reads the launch and becomes the engine beside this binary; a launch that
/// fails is printed as its datom.
fn main() -> ExitCode {
    let failure = launched();
    eprintln!("{}", failure.datom());
    ExitCode::FAILURE
}

/// What stopped the launch: on success the engine has replaced this process.
fn launched() -> StartFailure {
    let startup = match Startup::read_launch() {
        Ok(startup) => startup,
        Err(failure) => return failure,
    };
    let binary = std::env::args_os()
        .next()
        .map(PathBuf::from)
        .as_deref()
        .and_then(Path::parent)
        .filter(|path| !path.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from(ENGINE), |parent| parent.join(ENGINE));
    let signalized = match startup.signalize() {
        Ok(signalized) => signalized,
        Err(error) => return StartFailure::StartupInvalid(Detail(format!("{error:?}"))),
    };
    let encoded = STANDARD_NO_PAD.encode(signalized.bytes());
    StartFailure::from(Command::new(binary).arg(encoded).exec())
}
