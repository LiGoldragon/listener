//! A recording's sound, read from the Opus file it is kept in: to its end, or,
//! while it is still recorded, as the file grows.
use crate::{Hear_Data, Sound, emitting::Bounding};
use listener_library::{Failure, Milliseconds, SampleRate, Streaming};
use listener_recording::AudioLocating;
use listener_recording::OpusDecoder;
use ogg::{OggReadError, reading::PacketReader};
use std::{
    fs::File,
    io::{self, ErrorKind, Read, Seek, SeekFrom},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

/// The rate every Ogg Opus position is counted at.
const POSITION_RATE: usize = 48_000;
/// The longest an Opus packet can be.
const LONGEST_PACKET: Milliseconds = Milliseconds(120);

/// A file read as it is, or waited for where it grows.
struct Tail {
    file: File,
    growth: Option<Growth>,
}
struct Growth {
    /// The file has stopped growing after this long.
    stall: Duration,
    /// How long it is left before it is looked at again.
    pause: Duration,
}
impl Read for Tail {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let since = Instant::now();
        loop {
            match (self.file.read(bytes)?, &self.growth) {
                (0, Some(growth)) if since.elapsed() < growth.stall => {
                    std::thread::sleep(growth.pause)
                }
                (0, Some(_)) => return Err(ErrorKind::TimedOut.into()),
                (count, _) => return Ok(count),
            }
        }
    }
}
impl Seek for Tail {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.file.seek(position)
    }
}

trait Sampling {
    /// The samples a time holds at the rate.
    fn samples(self, rate: SampleRate) -> usize;
}
impl Sampling for Milliseconds {
    fn samples(self, rate: SampleRate) -> usize {
        usize::try_from(self.0.saturating_mul(rate.0) / 1000).unwrap_or_default()
    }
}

pub type Chunks = mpsc::Receiver<Result<Vec<i16>, Failure>>;

impl Hear_Data {
    /// The sound in mono at the service's rate, a chunk at a time.
    pub fn chunks(&self, streaming: &Streaming) -> Result<Chunks, Failure> {
        let unreadable = |_| Failure::AudioUnreadable;
        let pause = Duration::from_millis(streaming.chunk.0.0.unsigned_abs());
        let tail = Tail {
            file: File::open(self.audio_location.audio_path()).map_err(unreadable)?,
            growth: match &self.sound {
                Sound::Growing(stall) => Some(Growth {
                    stall: stall.0.bound(),
                    pause,
                }),
                Sound::Whole => None,
            },
        };
        let (sender, chunks) = mpsc::channel(1);
        let decoding = Decoding {
            packets: PacketReader::new(tail),
            rate: streaming.sample_rate,
            length: streaming.chunk.0.samples(streaming.sample_rate).max(1),
            sender,
        };
        std::thread::spawn(move || decoding.run());
        Ok(chunks)
    }
}

struct Decoding {
    packets: PacketReader<Tail>,
    rate: SampleRate,
    /// The samples of one chunk.
    length: usize,
    sender: mpsc::Sender<Result<Vec<i16>, Failure>>,
}
impl Decoding {
    fn run(mut self) {
        if let Err(error) = self.decode() {
            let _ = self.sender.blocking_send(Err(match error {
                OggReadError::ReadError(error) if error.kind() == ErrorKind::TimedOut => {
                    Failure::StreamStalled
                }
                _ => Failure::AudioUnreadable,
            }));
        }
    }

    /// Reads to the page that ends the recording, or to the end of the file.
    fn decode(&mut self) -> Result<(), OggReadError> {
        let head = self.packets.read_packet_expected()?.data;
        let [
            b'O',
            b'p',
            b'u',
            b's',
            b'H',
            b'e',
            b'a',
            b'd',
            _,
            _,
            low,
            high,
            ..,
        ] = head[..]
        else {
            return Err(OggReadError::InvalidData);
        };
        let start = usize::from(u16::from_le_bytes([low, high]));
        let _tags = self.packets.read_packet_expected()?;
        let mut decoder = OpusDecoder::new(self.rate)?;
        // The positions one sample takes.
        let step = POSITION_RATE / Milliseconds(1000).samples(self.rate);
        let mut samples = vec![0; LONGEST_PACKET.samples(self.rate)];
        let mut position = 0;
        let mut chunk = Vec::new();
        loop {
            let packet = match self.packets.read_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => break,
                // A partially written next page contributes no packet, but
                // the decoded tail of the complete pages must still go out.
                Err(OggReadError::ReadError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                    break;
                }
                Err(error) => return Err(error),
            };
            let decoded = decoder.decode(&packet.data, &mut samples)?;
            let end = position + decoded * step;
            let ended = packet.last_in_stream();
            let kept = match usize::try_from(packet.absgp_page()) {
                Ok(last) if ended => end.min(last),
                _ => end,
            };
            let first = start.clamp(position, end);
            if kept > first {
                chunk.extend_from_slice(
                    &samples[(first - position) / step..(kept - position) / step],
                );
            }
            while chunk.len() >= self.length {
                let rest = chunk.split_off(self.length);
                if self.sender.blocking_send(Ok(chunk)).is_err() {
                    return Ok(());
                }
                chunk = rest;
            }
            position = end;
            if ended {
                break;
            }
        }
        if !chunk.is_empty() {
            let _ = self.sender.blocking_send(Ok(chunk));
        }
        Ok(())
    }
}
