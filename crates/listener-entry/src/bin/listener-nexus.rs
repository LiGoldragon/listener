use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use listener_place::{ENGINE, Startup, read_datom};
use signal::{ByteViewable, Signalizable};
use std::{env, error::Error, os::unix::process::CommandExt, path::Path, process::Command};

/// Reads the Startup from its one argument and becomes the engine beside this
/// binary.
fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args();
    let binary = arguments.next().unwrap_or_default();
    let startup: Startup = read_datom(arguments.next().unwrap_or_default())?;
    let encoded = STANDARD_NO_PAD.encode(startup.signalize()?.bytes());
    Err(Command::new(Path::new(&binary).with_file_name(ENGINE))
        .arg(encoded)
        .exec()
        .into())
}
