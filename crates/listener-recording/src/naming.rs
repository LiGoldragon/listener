//! A recording's name, and the file it is kept in.
use listener_library::AudioLocation;
use std::{
    io,
    path::{Path, PathBuf},
};

pub trait AudioLocating {
    fn audio_path(&self) -> PathBuf;
}
impl AudioLocating for AudioLocation {
    fn audio_path(&self) -> PathBuf {
        Path::new(&self.directory.0).join(format!("{}.opus", self.job_id.0))
    }
}

/// Bytes of the kernel's, for a name nothing else has.
pub fn random_bytes<const SIZE: usize>() -> io::Result<[u8; SIZE]> {
    let mut bytes = [0; SIZE];
    rustix::rand::getrandom(&mut bytes, rustix::rand::GetRandomFlags::empty())?;
    Ok(bytes)
}
