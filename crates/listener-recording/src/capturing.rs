use crate::AudioLocating;
use crate::{Capture, native::NativeRecording};
use listener_library::{AudioLocation, Level};
use std::{
    fs::{File, OpenOptions},
    os::unix::{
        fs::OpenOptionsExt,
        net::{UnixDatagram as LevelSocket, UnixStream as ControlStream},
    },
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{
    io::AsyncReadExt,
    net::{UnixDatagram, UnixStream},
    sync::{oneshot, watch},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Stopped,
    MicrophoneLost,
    Unwritable,
    Gap,
    /// The disk was behind for longer than is allowed to wait for it.
    DiskSlow,
}
/// What the recorder says while it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Level(Level),
    /// The disk is behind; nothing is lost.
    Waiting,
    /// It has stopped listening, and writes what it still holds.
    DiskSlow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoMicrophone,
    Unwritable,
}

pub struct Recording {
    control: UnixStream,
    end: watch::Receiver<Option<End>>,
    levels: UnixDatagram,
}

trait PreparingAudio {
    fn fresh_file(&self) -> std::io::Result<File>;
}
impl PreparingAudio for AudioLocation {
    fn fresh_file(&self) -> std::io::Result<File> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(self.audio_path())
    }
}

// A timed-out begin drops its control endpoint. The last participant
// unlinks the refused job only after the native writer has stopped.
struct NewFile {
    audio: PathBuf,
    kept: AtomicBool,
}
impl Drop for NewFile {
    fn drop(&mut self) {
        if !self.kept.load(Ordering::Acquire) {
            let _ = std::fs::remove_file(&self.audio);
        }
    }
}

pub trait StartingRecording {
    fn begin(self) -> impl std::future::Future<Output = Result<Recording, Refusal>> + Send;
}
impl StartingRecording for Capture {
    async fn begin(self) -> Result<Recording, Refusal> {
        let (control, worker) = ControlStream::pair().map_err(|_| Refusal::Unwritable)?;
        control
            .set_nonblocking(true)
            .map_err(|_| Refusal::Unwritable)?;
        let mut control = UnixStream::from_std(control).map_err(|_| Refusal::Unwritable)?;
        let (levels, level_worker) = LevelSocket::pair().map_err(|_| Refusal::Unwritable)?;
        levels
            .set_nonblocking(true)
            .map_err(|_| Refusal::Unwritable)?;
        let levels = UnixDatagram::from_std(levels).map_err(|_| Refusal::Unwritable)?;
        let (prepared, preparation) = oneshot::channel();
        let (ended, mut end) = watch::channel(None);
        std::thread::Builder::new()
            .spawn(move || {
                let Ok(file) = self.audio_location.fresh_file() else {
                    return;
                };
                let new = Arc::new(NewFile {
                    audio: self.audio_location.audio_path(),
                    kept: AtomicBool::new(false),
                });
                if prepared.send(new.clone()).is_err() {
                    return;
                }
                let result = self.record(&worker, &file, &level_worker);
                drop(file);
                ended.send_replace(Some(result));
            })
            .map_err(|_| Refusal::Unwritable)?;
        let new = preparation.await.map_err(|_| Refusal::Unwritable)?;
        match control.read_u8().await {
            Ok(0) => (),
            Ok(1) => return Err(Refusal::NoMicrophone),
            Err(_) if *end.borrow_and_update() == Some(End::MicrophoneLost) => {
                return Err(Refusal::NoMicrophone);
            }
            _ => return Err(Refusal::Unwritable),
        }
        new.kept.store(true, Ordering::Release);
        Ok(Recording {
            control,
            end,
            levels,
        })
    }
}
pub trait ControllingRecording {
    fn ending(&self) -> watch::Receiver<Option<End>>;
    /// The next thing the recorder says; it never resolves once the recorder
    /// can say no more.
    fn sign(&mut self) -> impl std::future::Future<Output = Sign> + Send;
    fn stop(self) -> impl std::future::Future<Output = End> + Send;
}
impl ControllingRecording for Recording {
    fn ending(&self) -> watch::Receiver<Option<End>> {
        self.end.clone()
    }
    async fn sign(&mut self) -> Sign {
        let mut bytes = [0u8; 4];
        loop {
            tokio::select! {
                level = self.levels.recv(&mut bytes) => match level {
                    Ok(4) => return Sign::Level(Level(i64::from(i32::from_le_bytes(bytes)))),
                    Ok(_) => {}
                    Err(_) => std::future::pending::<()>().await,
                },
                said = self.control.read_u8() => match said {
                    Ok(5) => return Sign::Waiting,
                    Ok(6) => return Sign::DiskSlow,
                    Ok(_) => {}
                    Err(_) => std::future::pending::<()>().await,
                },
            }
        }
    }
    async fn stop(mut self) -> End {
        // A byte, or closing the control endpoint, is an event in the Pulse mainloop.
        drop(self.control);
        self.end
            .wait_for(Option::is_some)
            .await
            .ok()
            .and_then(|end| *end)
            .unwrap_or(End::Unwritable)
    }
}
