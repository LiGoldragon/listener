//! A retry's small, replaceable Signal snapshot. It is not part of its audio
//! or durable Matrix record, and there is no open socket for progress.
use crate::ProgressPath;
use signal::{ByteViewable, Restorable, Signal, Signalizable};
use signal_listener::RetryProgress;
use std::{fs, io, path::Path};

impl ProgressPath {
    pub fn publish(&self, progress: &RetryProgress) -> io::Result<()> {
        let bytes = progress.signalize().map_err(io::Error::other)?;
        let next = Path::new(&self.0).with_extension("next");
        fs::write(&next, bytes.bytes())?;
        fs::rename(next, &self.0)
    }

    pub fn read(&self) -> Option<RetryProgress> {
        Signal::from(fs::read(&self.0).ok()?).restore().ok()
    }

    pub fn clear(&self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_file(Path::new(&self.0).with_extension("next"));
    }
}
