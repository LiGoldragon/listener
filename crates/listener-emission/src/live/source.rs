use super::{Failure, Source};
use listener_library::{Channels, LiveFormat};
use rustix::{fs::inotify, io::Errno};
use std::{
    ffi::OsString,
    future::Future,
    io,
    mem::MaybeUninit,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{fs::File, io::AsyncReadExt, io::unix::AsyncFd, time::Instant};

/// Room for at least one event with the longest file name (a 16-byte header
/// and 256 bytes of name), after the reader aligns the buffer.
const EVENT_BUFFER_BYTES: usize = 4096;

/// A job's sound is made before its Listen is sent, and erased only when the
/// job is heard or cancelled. While the job is being heard, then, a sound that
/// is gone means the job was withdrawn.
pub struct Withdrawal {
    pcm: PathBuf,
}
impl Withdrawal {
    pub fn new(pcm: PathBuf) -> Self {
        Self { pcm }
    }
    /// Seen when it happens, whatever the stream's cadence: the sound's
    /// directory is watched for the sound's name leaving it, erased or moved,
    /// and for the directory's own end. The sound is looked for once the
    /// watch is armed, so an erasure before the watch is seen too. A watch
    /// that cannot be made or read sees no withdrawal, and the work runs to
    /// its own end.
    async fn withdrawn(&self) {
        if let Ok(watch) = SoundWatch::arm(&self.pcm) {
            if matches!(tokio::fs::try_exists(&self.pcm).await, Ok(false)) {
                return;
            }
            if watch.gone().await.is_ok() {
                return;
            }
        }
        std::future::pending().await
    }
    /// The work runs until it ends or the job is withdrawn. A withdrawn job's
    /// work is dropped wherever it stands: its credential call, the service's
    /// handshake, a write or a reconnection. Its connection closes with it,
    /// and nothing more is sent.
    pub async fn guarding<T>(
        &self,
        work: impl Future<Output = Result<T, Failure>>,
    ) -> Result<T, Failure> {
        tokio::select! {
            outcome = work => outcome,
            () = self.withdrawn() => Err(Failure::LiveAudioUnreadable),
        }
    }
}

/// The kernel's word that a sound left its directory.
struct SoundWatch {
    events: AsyncFd<OwnedFd>,
    name: OsString,
}
impl SoundWatch {
    fn arm(pcm: &Path) -> io::Result<Self> {
        let unwatchable = || io::Error::from(io::ErrorKind::InvalidInput);
        let directory = pcm.parent().ok_or_else(unwatchable)?;
        let name = pcm.file_name().ok_or_else(unwatchable)?.to_owned();
        let events = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK)
            .map_err(io::Error::from)?;
        inotify::add_watch(
            &events,
            directory,
            inotify::WatchFlags::DELETE
                | inotify::WatchFlags::MOVED_FROM
                | inotify::WatchFlags::DELETE_SELF
                | inotify::WatchFlags::MOVE_SELF
                | inotify::WatchFlags::ONLYDIR,
        )
        .map_err(io::Error::from)?;
        Ok(Self {
            events: AsyncFd::new(events)?,
            name,
        })
    }
    /// Ends when the sound's name leaves the directory, or the directory ends.
    async fn gone(&self) -> io::Result<()> {
        let leaving = inotify::ReadFlags::DELETE | inotify::ReadFlags::MOVED_FROM;
        let ending = inotify::ReadFlags::DELETE_SELF
            | inotify::ReadFlags::MOVE_SELF
            | inotify::ReadFlags::IGNORED
            | inotify::ReadFlags::UNMOUNT;
        let mut buffer = [MaybeUninit::uninit(); EVENT_BUFFER_BYTES];
        loop {
            let mut ready = self.events.readable().await?;
            let mut events = inotify::Reader::new(self.events.get_ref(), &mut buffer);
            loop {
                match events.next() {
                    Ok(event) => {
                        let flags = event.events();
                        let ours = event
                            .file_name()
                            .is_some_and(|name| name.to_bytes() == self.name.as_bytes());
                        if flags.intersects(ending) || (flags.intersects(leaving) && ours) {
                            return Ok(());
                        }
                    }
                    Err(error) if error == Errno::AGAIN => {
                        ready.clear_ready();
                        break;
                    }
                    Err(error) => return Err(error.into()),
                }
            }
        }
    }
}
pub(super) struct Reader {
    source: Source,
    file: Option<File>,
    partial: Vec<u8>,
    frame_partial: Vec<f32>,
    growth: Instant,
}
enum Reading {
    Samples(Vec<f32>),
    Waiting(Duration),
    End,
}
impl Reader {
    pub(super) fn new(source: Source) -> Self {
        Self {
            source,
            file: None,
            partial: vec![],
            frame_partial: vec![],
            growth: Instant::now(),
        }
    }
    pub(super) fn format(&self) -> &LiveFormat {
        match &self.source {
            Source::Growing { format, .. } => format,
            Source::Replay(replay) => &replay.format,
        }
    }
    async fn next(&mut self) -> Result<Reading, Failure> {
        match &mut self.source {
            Source::Replay(replay) => match replay.receiver.recv().await {
                Some(Ok(samples)) => Ok(Reading::Samples(samples)),
                Some(Err(())) => Err(Failure::LiveAudioUnreadable),
                None => Ok(Reading::End),
            },
            Source::Growing {
                pcm,
                end,
                format,
                stall,
                read_bytes,
            } => {
                let ended = tokio::fs::try_exists(end)
                    .await
                    .map_err(|_| Failure::LiveAudioUnreadable)?;
                if self.file.is_none() {
                    match File::open(pcm).await {
                        Ok(f) => self.file = Some(f),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(_) => return Err(Failure::LiveAudioUnreadable),
                    }
                }
                if let Some(file) = &mut self.file {
                    let mut bytes = vec![0; (*read_bytes).max(4)];
                    let n = file
                        .read(&mut bytes)
                        .await
                        .map_err(|_| Failure::LiveAudioUnreadable)?;
                    if n > 0 {
                        self.growth = Instant::now();
                        self.partial.extend_from_slice(&bytes[..n]);
                        let n = self.partial.len() / 4 * 4;
                        let bytes = self.partial.drain(..n).collect::<Vec<_>>();
                        let mut out = bytes
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|b| f32::from_le_bytes(*b))
                            .collect::<Vec<_>>();
                        self.frame_partial.append(&mut out);
                        let channels = match format.channels {
                            Channels::Mono => 1,
                            Channels::Stereo => 2,
                        };
                        let complete = self.frame_partial.len() / channels * channels;
                        let framed = self.frame_partial.drain(..complete).collect();
                        return Ok(Reading::Samples(framed));
                    }
                }
                if ended {
                    if self.file.is_some()
                        && self.partial.is_empty()
                        && self.frame_partial.is_empty()
                    {
                        Ok(Reading::End)
                    } else {
                        Err(Failure::LiveAudioUnreadable)
                    }
                } else if self.growth.elapsed() >= *stall {
                    Err(Failure::StreamStalled)
                } else {
                    Ok(Reading::Waiting(
                        stall.saturating_sub(self.growth.elapsed()),
                    ))
                }
            }
        }
    }
}

impl Reader {
    // unfold owns the in-progress read across selections on provider events;
    // abandoning one select arm must not restart or skip a disk read.
    pub(super) fn samples(
        self,
        cadence: Duration,
    ) -> impl futures_util::Stream<Item = Result<Vec<f32>, Failure>> {
        futures_util::stream::try_unfold(self, move |mut reader| async move {
            loop {
                match reader.next().await? {
                    Reading::Samples(samples) => return Ok(Some((samples, reader))),
                    Reading::End => return Ok(None),
                    Reading::Waiting(until_stall) => {
                        tokio::time::sleep(cadence.min(until_stall)).await
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use listener_library::{Channels, SampleRate};
    use std::{io::Write, path::PathBuf};

    fn growing(name: &str, stall: Duration) -> (PathBuf, Source) {
        let directory = std::env::temp_dir().join(format!("source-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let source = Source::Growing {
            pcm: directory.join("job.pcm"),
            end: directory.join("job.end"),
            format: LiveFormat {
                sample_rate: SampleRate(16000),
                channels: Channels::Mono,
            },
            stall,
            read_bytes: 64,
        };
        (directory, source)
    }

    fn samples(reading: Result<Reading, Failure>) -> usize {
        match reading {
            Ok(Reading::Samples(samples)) => samples.len(),
            Ok(Reading::Waiting(_)) => 0,
            Ok(Reading::End) => panic!("ended"),
            Err(failure) => panic!("{failure:?}"),
        }
    }

    #[tokio::test]
    async fn a_withdrawal_is_seen_at_once_while_the_writer_still_grows_the_erased_sound() {
        let (directory, _) = growing("erased", Duration::from_secs(60));
        let pcm = directory.join("job.pcm");
        let mut writer = std::fs::File::create(&pcm).unwrap();
        writer.write_all(&[0; 16]).unwrap();
        let withdrawal = Withdrawal::new(pcm.clone());
        let work = withdrawal.guarding(std::future::pending::<Result<(), Failure>>());
        tokio::pin!(work);
        assert!(
            tokio::time::timeout(Duration::from_millis(200), &mut work)
                .await
                .is_err(),
            "a sound that stays is no withdrawal"
        );
        std::fs::remove_file(&pcm).unwrap();
        // The writer still holds the erased file and is still growing it.
        writer.write_all(&[0; 16]).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(1), work)
            .await
            .expect("the withdrawal ended the work at once");
        assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn work_that_ends_before_a_withdrawal_keeps_its_outcome() {
        let (directory, _) = growing("kept", Duration::from_secs(60));
        let pcm = directory.join("job.pcm");
        std::fs::write(&pcm, [0; 8]).unwrap();
        let withdrawal = Withdrawal::new(pcm);
        assert!(matches!(withdrawal.guarding(async { Ok(7) }).await, Ok(7)));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn a_sound_erased_before_the_watch_is_a_withdrawal_at_once() {
        let (directory, _) = growing("before", Duration::from_secs(60));
        let withdrawal = Withdrawal::new(directory.join("job.pcm"));
        let ended = tokio::time::timeout(
            Duration::from_secs(1),
            withdrawal.guarding(std::future::pending::<Result<(), Failure>>()),
        )
        .await
        .expect("a sound already gone is a withdrawal");
        assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn a_sound_whose_directory_is_removed_is_withdrawn() {
        let (directory, _) = growing("removed", Duration::from_secs(60));
        let pcm = directory.join("job.pcm");
        std::fs::write(&pcm, [0; 8]).unwrap();
        let withdrawal = Withdrawal::new(pcm);
        let work = withdrawal.guarding(std::future::pending::<Result<(), Failure>>());
        tokio::pin!(work);
        assert!(
            tokio::time::timeout(Duration::from_millis(200), &mut work)
                .await
                .is_err()
        );
        std::fs::remove_dir_all(&directory).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(1), work)
            .await
            .expect("the directory's end is the sound's");
        assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
    }

    #[tokio::test]
    async fn a_stream_not_yet_begun_is_waited_for() {
        let (directory, source) = growing("unbegun", Duration::from_secs(60));
        let mut reader = Reader::new(source);
        assert!(matches!(reader.next().await, Ok(Reading::Waiting(_))));
        std::fs::write(directory.join("job.pcm"), [0; 8]).unwrap();
        assert_eq!(samples(reader.next().await), 2);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn a_stream_that_stays_and_ends_is_read_to_its_end() {
        let (directory, source) = growing("ended", Duration::from_secs(60));
        std::fs::write(directory.join("job.pcm"), [0; 8]).unwrap();
        let mut reader = Reader::new(source);
        assert_eq!(samples(reader.next().await), 2);
        std::fs::write(directory.join("job.end"), []).unwrap();
        assert!(matches!(reader.next().await, Ok(Reading::End)));
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
