use super::{Failure, Source};
use crate::{WatchLoss, WatchUnarmed_Data, WatchUnread_Data};
use listener_library::{Channels, Detail, JobId, LiveFormat};
use rustix::{fs::inotify, io::Errno};
use std::{
    ffi::OsString,
    future::Future,
    io,
    mem::MaybeUninit,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::PathBuf,
    time::Duration,
};
use tokio::{fs::File, io::AsyncReadExt, io::unix::AsyncFd, time::Instant};

/// Room for at least one event with the longest file name (a 16-byte header
/// and 256 bytes of name), after the reader aligns the buffer.
const EVENT_BUFFER_BYTES: usize = 4096;

/// A job's sound is made before the job is sent to be heard, and erased only when
/// the job is heard or cancelled. While the job is being heard, then, a sound that
/// is gone means the job was withdrawn.
pub struct Withdrawal {
    sound: Sound,
    job: JobId,
    cadence: Duration,
}
impl Withdrawal {
    /// The cadence is the stream's own, once a chunk: how often the sound is
    /// looked for when it cannot be watched.
    pub fn new(pcm: PathBuf, job: JobId, cadence: Duration) -> Self {
        Self {
            sound: Sound(pcm),
            job,
            cadence,
        }
    }
    /// Before any work: the watch is armed, then the sound is looked for.
    /// A sound already gone, its directory with it, is a withdrawal before the
    /// work begins, so nothing of it is started: no credential call and no
    /// connection. A watch that cannot be armed leaves the sound to be looked
    /// for.
    async fn watch(&self) -> Option<Watching<'_>> {
        let watching = match SoundWatch::arm(&self.sound) {
            Ok(watch) => Watching::Watched(watch),
            Err(error) => Watching::Looking(WatchLoss::WatchUnarmed(WatchUnarmed_Data {
                job_id: self.job.clone(),
                detail: Detail(error.to_string()),
            })),
        };
        if self.sound.vanished().await {
            None
        } else {
            Some(watching)
        }
    }
    /// Seen when it happens, whatever the stream's cadence: the sound's
    /// directory is watched for the sound's name leaving it, erased or moved,
    /// and for the directory's own end, and the sound is looked for again
    /// whenever the kernel's queue of events overflowed, so an erasure the
    /// watch did not see is seen too.
    ///
    /// A watch that cannot be armed or read is reported on standard error as
    /// a `WatchLoss`, unless the sound is found gone, and the sound is then
    /// looked for once a chunk.
    async fn withdrawn(&self, watching: Watching<'_>) {
        let loss = match watching {
            Watching::Watched(watch) => match watch.gone().await {
                Ok(()) => return,
                Err(error) => WatchLoss::WatchUnread(WatchUnread_Data {
                    job_id: self.job.clone(),
                    detail: Detail(error.to_string()),
                }),
            },
            Watching::Looking(loss) => loss,
        };
        if self.sound.vanished().await {
            return;
        }
        loss.report();
        loop {
            tokio::time::sleep(self.cadence).await;
            if self.sound.vanished().await {
                return;
            }
        }
    }
    /// The work runs until it ends or the job is withdrawn. A job already
    /// withdrawn begins no work. A job withdrawn while its work runs has the
    /// work dropped wherever it stands: its credential call, the service's
    /// handshake, a write or a reconnection. Its connection closes with it,
    /// and nothing more is sent.
    pub async fn guarding<T>(
        &self,
        work: impl Future<Output = Result<T, Failure>>,
    ) -> Result<T, Failure> {
        let Some(watching) = self.watch().await else {
            return Err(Failure::LiveAudioUnreadable);
        };
        tokio::select! {
            outcome = work => outcome,
            () = self.withdrawn(watching) => Err(Failure::LiveAudioUnreadable),
        }
    }
}

/// What tells a running job's work that the job was withdrawn.
enum Watching<'a> {
    /// The kernel's word.
    Watched(SoundWatch<'a>),
    /// No watch could be armed: the sound is looked for once a chunk.
    Looking(WatchLoss),
}

/// A job's sound on disk.
struct Sound(PathBuf);
impl Sound {
    /// Known to be gone: its name, or a directory on its path, is not there.
    /// A look that fails in any other way, refused or broken, knows nothing.
    async fn vanished(&self) -> bool {
        match tokio::fs::metadata(&self.0).await {
            Ok(_) => false,
            Err(error) => matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ),
        }
    }
}

/// The loss of a withdrawal's watch, printed on standard error as its datom.
impl WatchLoss {
    fn report(&self) {
        use datom_codec::Datomizable;
        use protos::{Protosizable, Textualizable};
        eprintln!("{}", self.datomize(Vec::new()).protosize().textualize());
    }
}

/// The kernel's word that a sound left its directory.
struct SoundWatch<'a> {
    events: AsyncFd<OwnedFd>,
    sound: &'a Sound,
    name: OsString,
}
impl<'a> SoundWatch<'a> {
    fn arm(sound: &'a Sound) -> io::Result<Self> {
        let unwatchable = || io::Error::from(io::ErrorKind::InvalidInput);
        let directory = sound.0.parent().ok_or_else(unwatchable)?;
        let name = sound.0.file_name().ok_or_else(unwatchable)?.to_owned();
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
            sound,
            name,
        })
    }
    /// Ends when the sound's name leaves the directory, or the directory
    /// ends, or a look after the kernel's queue overflowed, and events were
    /// lost, finds the sound gone.
    async fn gone(&self) -> io::Result<()> {
        let leaving = inotify::ReadFlags::DELETE | inotify::ReadFlags::MOVED_FROM;
        let ending = inotify::ReadFlags::DELETE_SELF
            | inotify::ReadFlags::MOVE_SELF
            | inotify::ReadFlags::IGNORED
            | inotify::ReadFlags::UNMOUNT;
        let mut buffer = [MaybeUninit::uninit(); EVENT_BUFFER_BYTES];
        loop {
            let overflowed = {
                let mut overflowed = false;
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
                            overflowed |= flags.contains(inotify::ReadFlags::QUEUE_OVERFLOW);
                        }
                        Err(error) if error == Errno::AGAIN => {
                            ready.clear_ready();
                            break overflowed;
                        }
                        Err(error) => return Err(error.into()),
                    }
                }
            };
            if overflowed && self.sound.vanished().await {
                return Ok(());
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

    /// A withdrawal whose fallback look is too slow to end any test: what
    /// ends one is the watch, or the look made when the watch cannot be armed.
    fn watching(pcm: PathBuf) -> Withdrawal {
        Withdrawal::new(pcm, JobId("job".into()), Duration::from_secs(60))
    }

    async fn ended_within(withdrawal: &Withdrawal, limit: Duration) -> Option<Result<(), Failure>> {
        tokio::time::timeout(
            limit,
            withdrawal.guarding(std::future::pending::<Result<(), Failure>>()),
        )
        .await
        .ok()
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
        let withdrawal = watching(pcm.clone());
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
        let withdrawal = watching(pcm);
        assert!(matches!(withdrawal.guarding(async { Ok(7) }).await, Ok(7)));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn a_sound_erased_before_the_watch_is_a_withdrawal_at_once() {
        let (directory, _) = growing("before", Duration::from_secs(60));
        let withdrawal = watching(directory.join("job.pcm"));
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
        let withdrawal = watching(pcm);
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
    async fn a_sound_whose_directory_is_gone_before_the_watch_is_a_withdrawal_at_once() {
        let (directory, _) = growing("parentless", Duration::from_secs(60));
        std::fs::remove_dir_all(&directory).unwrap();
        let withdrawal = watching(directory.join("job.pcm"));
        let ended = ended_within(&withdrawal, Duration::from_secs(1))
            .await
            .expect("a sound whose directory is gone is a withdrawal");
        assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
    }

    #[tokio::test]
    async fn a_job_already_withdrawn_begins_no_work() {
        let (directory, _) = growing("unbegun-work", Duration::from_secs(60));
        let begun = std::cell::Cell::new(false);
        for pcm in [
            directory.join("job.pcm"),
            directory.join("absent").join("job.pcm"),
        ] {
            let ended = watching(pcm)
                .guarding(async {
                    begun.set(true);
                    Ok(())
                })
                .await;
            assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
        }
        assert!(!begun.get(), "a withdrawn job's work never began");
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn a_sound_whose_directory_is_moved_is_withdrawn() {
        let (directory, _) = growing("moved", Duration::from_secs(60));
        let pcm = directory.join("job.pcm");
        std::fs::write(&pcm, [0; 8]).unwrap();
        let withdrawal = watching(pcm);
        let work = withdrawal.guarding(std::future::pending::<Result<(), Failure>>());
        tokio::pin!(work);
        assert!(
            tokio::time::timeout(Duration::from_millis(200), &mut work)
                .await
                .is_err()
        );
        let moved = directory.with_extension("moved");
        let _ = std::fs::remove_dir_all(&moved);
        std::fs::rename(&directory, &moved).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(1), work)
            .await
            .expect("the directory's move is the sound's");
        assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
        std::fs::remove_dir_all(&moved).unwrap();
    }

    #[tokio::test]
    async fn an_erasure_lost_in_an_overflowed_queue_is_seen_by_looking() {
        let (directory, _) = growing("overflow", Duration::from_secs(60));
        let pcm = directory.join("job.pcm");
        std::fs::write(&pcm, [0; 8]).unwrap();
        let sound = Sound(pcm.clone());
        let watch = SoundWatch::arm(&sound).unwrap();
        let gone = watch.gone();
        tokio::pin!(gone);
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut gone)
                .await
                .is_err(),
            "the watch waits on the kernel"
        );
        // More erasures than the kernel queues, then the sound's own: its
        // event is lost behind the overflow.
        let queued: usize = std::fs::read_to_string("/proc/sys/fs/inotify/max_queued_events")
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        for index in 0..=queued {
            let other = directory.join(format!("other-{index}"));
            std::fs::write(&other, []).unwrap();
            std::fs::remove_file(&other).unwrap();
        }
        std::fs::remove_file(&pcm).unwrap();
        tokio::time::timeout(Duration::from_secs(5), gone)
            .await
            .expect("the overflow is followed by a look")
            .unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test]
    async fn an_unwatchable_sound_is_looked_for_once_a_chunk() {
        let (directory, _) = growing("unwatchable", Duration::from_secs(60));
        let below = directory.join("below");
        std::fs::create_dir(&below).unwrap();
        // A path that names no file in a directory cannot be watched, and
        // stands while `below` does.
        let withdrawal = Withdrawal::new(
            below.join(".."),
            JobId("job".into()),
            Duration::from_millis(50),
        );
        let work = withdrawal.guarding(std::future::pending::<Result<(), Failure>>());
        tokio::pin!(work);
        assert!(
            tokio::time::timeout(Duration::from_millis(200), &mut work)
                .await
                .is_err(),
            "a sound that stands is no withdrawal"
        );
        std::fs::remove_dir(&below).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(1), work)
            .await
            .expect("the look once a chunk saw the sound gone");
        assert!(matches!(ended, Err(Failure::LiveAudioUnreadable)));
        std::fs::remove_dir_all(&directory).unwrap();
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
