//! Local launch types and paths, shared by entry points and the Nexus.
#![forbid(unsafe_code)]
#[rustfmt::skip]
#[allow(clippy::large_enum_variant)] // Create carries the complete initial configuration.
mod generated;
pub use generated::*;

use listener_library::{AudioLocation, JobId, LiveDirectory, LiveLocation};
use std::{
    fs::{self, DirBuilder},
    io,
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};
use translator::Place;

pub const COMPONENT: &str = "listener";
pub const ENGINE: &str = "listener-nexus-engine";
pub const STORE_FILE: &str = "listener.matrix";

pub trait AudioLocating {
    fn audio_path(&self) -> PathBuf;
}
impl AudioLocating for AudioLocation {
    fn audio_path(&self) -> PathBuf {
        Path::new(&self.directory.0).join(format!("{}.opus", self.job_id.0))
    }
}

const PCM: &str = "pcm";
const END: &str = "end";
pub trait ListingLive {
    fn live_locations(&self) -> io::Result<Vec<LiveLocation>>;
}
impl ListingLive for LiveDirectory {
    fn live_locations(&self) -> io::Result<Vec<LiveLocation>> {
        let mut jobs = std::collections::BTreeSet::new();
        for entry in fs::read_dir(&self.0.0)? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let path = entry.path();
            if matches!(path.extension().and_then(|s| s.to_str()), Some(PCM | END))
                && let Some(id) = path.file_stem().and_then(|s| s.to_str())
                && id.len() == 2 * std::mem::size_of::<u128>()
                && id.bytes().all(|b| b.is_ascii_hexdigit())
            {
                jobs.insert(JobId(id.to_owned()));
            }
        }
        Ok(jobs
            .into_iter()
            .map(|job_id| LiveLocation {
                directory: self.0.clone(),
                job_id,
            })
            .collect())
    }
}

pub trait LiveLocating {
    fn pcm_path(&self) -> PathBuf;
    fn end_path(&self) -> PathBuf;
}
impl LiveLocating for LiveLocation {
    fn pcm_path(&self) -> PathBuf {
        Path::new(&self.directory.0)
            .join(&self.job_id.0)
            .with_extension(PCM)
    }
    fn end_path(&self) -> PathBuf {
        Path::new(&self.directory.0)
            .join(&self.job_id.0)
            .with_extension(END)
    }
}

/// What a process does to its place before it binds its sockets.
/// The launcher has made the directories. Binding is the serving's: it refuses
/// a socket that still answers and replaces one a dead instance left behind.
/// A second Nexus is kept out by the store's lock, taken before binding. What
/// neither does is kept here: the runtime directory private to its user.
pub trait Preparing {
    /// Makes the runtime directory private to its user; a runtime directory
    /// another user owns refuses.
    fn prepare(&self) -> io::Result<()>;
}
impl Preparing for Place {
    fn prepare(&self) -> io::Result<()> {
        let runtime = Path::new(&self.runtime.0);
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(runtime)?;
        let metadata = fs::metadata(runtime)?;
        if metadata.uid() != rustix::process::geteuid().as_raw() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if metadata.permissions().mode() & 0o077 != 0 {
            fs::set_permissions(runtime, fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }
}

/// A value read from its datom text, within a budget of the text's own length.
#[cfg(feature = "datom")]
pub fn read_datom<T: datom_codec::Composing>(
    text: String,
) -> Result<T, Box<dyn std::error::Error>> {
    use datom_codec::{Actualizing, Budget, Potential};
    let steps = text.len().saturating_add(1);
    let mut budget = Budget {
        remaining: i64::try_from(steps)?,
        reader: protos::ReaderBudget::try_from(steps).map_err(|error| format!("{error:?}"))?,
        depth: 0,
        maximum_depth: signal::MAXIMUM_SIGNAL_DEPTH as i64,
    };
    Ok(Potential::<T>::from(text)
        .actualize(&mut budget)
        .map_err(|error| format!("{error:?}"))?)
}

/// Get a kernel-generated identity without sharing state between places.
pub fn random_bytes<const SIZE: usize>() -> io::Result<[u8; SIZE]> {
    let mut bytes = [0; SIZE];
    let mut position = 0;
    while position < SIZE {
        match rustix::rand::getrandom(
            &mut bytes[position..],
            rustix::rand::GetRandomFlags::empty(),
        ) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(count) => position += count,
            Err(rustix::io::Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(bytes)
}
