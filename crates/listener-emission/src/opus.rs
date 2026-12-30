//! A recording's sound, read from the Opus file it is kept in: to its end, or,
//! while it is still recorded, as the file grows. It is read a packet at a
//! time, and cut into parts as it is read, so no recording is held whole.
use crate::{
    Hear_Data, Sound,
    emitting::Bounding,
    parts::{Audible, Cutter, Frame, Taking},
};
use listener_library::{Failure, Milliseconds, SampleRate, Streaming};
use listener_recording::AudioLocating;
use listener_recording::OpusDecoder;
use ogg::{OggReadError, Packet, reading::PacketReader};
use std::{
    fs::File,
    io::{self, ErrorKind, Read, Seek, SeekFrom},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

/// The rate every Ogg Opus position is counted at.
pub const POSITION_RATE: SampleRate = SampleRate(48_000);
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

/// What a service that listens is given, in order.
pub enum Step {
    /// A chunk in mono at the service's rate.
    Sound(Vec<i16>),
    /// The part ends here, and another begins.
    Part(Audible),
    /// The last part ends here.
    End(Audible),
}
pub type Steps = mpsc::Receiver<Result<Step, Failure>>;

/// Gives what is read to a session, a chunk at a time.
struct Stepping {
    sender: mpsc::Sender<Result<Step, Failure>>,
    /// The samples of one chunk.
    length: usize,
    chunk: Vec<i16>,
}
impl Stepping {
    /// One who no longer listens ends the reading.
    fn step(&self, step: Result<Step, Failure>) -> Result<(), Failure> {
        (self.sender.blocking_send(step)).map_err(|_| Failure::AudioUnreadable)
    }

    fn rest(&mut self) -> Result<(), Failure> {
        match std::mem::take(&mut self.chunk) {
            rest if rest.is_empty() => Ok(()),
            rest => self.step(Ok(Step::Sound(rest))),
        }
    }
}
impl Taking for Stepping {
    fn sound(&mut self, frame: Frame) -> Result<(), Failure> {
        self.chunk.extend(frame.samples);
        while self.chunk.len() >= self.length {
            let rest = self.chunk.split_off(self.length);
            let chunk = std::mem::replace(&mut self.chunk, rest);
            self.step(Ok(Step::Sound(chunk)))?;
        }
        Ok(())
    }
    fn part(&mut self, audible: Audible) -> Result<(), Failure> {
        self.rest()?;
        self.step(Ok(Step::Part(audible)))
    }
    fn end(&mut self, audible: Audible) -> Result<(), Failure> {
        self.rest()?;
        self.step(Ok(Step::End(audible)))
    }
}

impl Hear_Data {
    /// The sound at the service's rate, read on a thread of its own.
    pub fn steps(&self, streaming: &Streaming) -> Result<Steps, Failure> {
        let pause = Duration::from_millis(streaming.chunk.0.0.unsigned_abs());
        let mut decoding = self.decoding(streaming.sample_rate, pause)?;
        let (sender, steps) = mpsc::channel(1);
        let mut stepping = Stepping {
            sender,
            length: streaming.chunk.0.samples(streaming.sample_rate).max(1),
            chunk: Vec::new(),
        };
        std::thread::spawn(move || {
            if let Err(failure) = decoding.run(&mut stepping) {
                let _ = stepping.step(Err(failure));
            }
        });
        Ok(steps)
    }

    /// The recording, to be read at a rate; one that grows is looked at again
    /// after each pause.
    pub fn decoding(&self, rate: SampleRate, pause: Duration) -> Result<Decoding, Failure> {
        let file =
            File::open(self.audio_location.audio_path()).map_err(|_| Failure::AudioUnreadable)?;
        let growth = match &self.sound {
            Sound::Growing(stall) => Some(Growth {
                stall: stall.0.bound(),
                pause,
            }),
            Sound::Whole => None,
        };
        let samples = u64::try_from(rate.0).unwrap_or_default();
        Ok(Decoding {
            packets: PacketReader::new(Tail { file, growth }),
            cutter: Cutter::new(&self.continuity, &self.hearing_rules, samples),
            rate,
        })
    }
}

pub struct Decoding {
    packets: PacketReader<Tail>,
    cutter: Cutter,
    rate: SampleRate,
}
impl Decoding {
    /// Reads to the page that ends the recording, or to the end of the file.
    pub fn run(&mut self, taking: &mut impl Taking) -> Result<(), Failure> {
        let start = self.start(taking).map_err(unreadable)?;
        let mut decoder = OpusDecoder::new(self.rate).map_err(|_| Failure::AudioUnreadable)?;
        // The positions one sample takes.
        let step =
            Milliseconds(1000).samples(POSITION_RATE) / Milliseconds(1000).samples(self.rate);
        let mut samples = vec![0; LONGEST_PACKET.samples(self.rate)];
        let mut position = 0;
        while let Some(packet) = self.packet().map_err(unreadable)? {
            let decoded = (decoder.decode(&packet.data, &mut samples))
                .map_err(|_| Failure::AudioUnreadable)?;
            let end = position + decoded * step;
            let ended = packet.last_in_stream();
            let kept = match usize::try_from(packet.absgp_page()) {
                Ok(last) if ended => last.clamp(position, end),
                _ => end,
            };
            let first = start.clamp(position, kept);
            let frame = Frame {
                samples: samples[(first - position) / step..(kept - position) / step].to_vec(),
                positions: (end - position) as u64,
                beyond: (end - kept) as u64,
                packet: packet.data,
            };
            self.cutter.sound(frame, taking)?;
            position = end;
            if ended {
                break;
            }
        }
        self.cutter.end(taking)
    }

    /// The next packet, until the last that is whole. A partially written next
    /// page contributes no packet, but the pages before it still go out.
    fn packet(&mut self) -> Result<Option<Packet>, OggReadError> {
        match self.packets.read_packet() {
            Err(OggReadError::ReadError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                Ok(None)
            }
            packet => packet,
        }
    }

    /// The positions that stand before the sound, from the first header.
    fn start(&mut self, taking: &mut impl Taking) -> Result<usize, OggReadError> {
        let head = self.packets.read_packet_expected()?.data;
        let tags = self.packets.read_packet_expected()?.data;
        taking.headers(&head, &tags);
        match head[..] {
            [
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
            ] => Ok(usize::from(u16::from_le_bytes([low, high]))),
            _ => Err(OggReadError::InvalidData),
        }
    }
}

fn unreadable(error: OggReadError) -> Failure {
    match error {
        OggReadError::ReadError(error) if error.kind() == ErrorKind::TimedOut => {
            Failure::StreamStalled
        }
        _ => Failure::AudioUnreadable,
    }
}
