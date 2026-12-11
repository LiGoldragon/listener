use super::{Failure, Source};
use listener_library::{Channels, LiveFormat};
use std::time::Duration;
use tokio::{fs::File, io::AsyncReadExt, time::Instant};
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
