//! Bounded kept-audio replay without an external decoder.
use listener_library::{Channels, LiveFormat, SampleRate};
use listener_recording::OpusDecoder;
use ogg::reading::PacketReader;
use std::{fs::File, path::PathBuf};
use tokio::sync::{mpsc, oneshot};

pub struct Replay {
    pub format: LiveFormat,
    pub receiver: mpsc::Receiver<Result<Vec<f32>, ()>>,
}

pub async fn open(path: PathBuf) -> Result<Replay, ()> {
    let (format_sender, format_receiver) = oneshot::channel();
    let (sender, receiver) = mpsc::channel(2);
    tokio::task::spawn_blocking(move || {
        let result = (|| {
            let mut packets = PacketReader::new(File::open(path).map_err(|_| ())?);
            let head = packets.read_packet_expected().map_err(|_| ())?;
            if head.data.len() < 19 || &head.data[..8] != b"OpusHead" {
                return Err(());
            }
            let channels = match head.data[9] {
                1 => Channels::Mono,
                2 => Channels::Stereo,
                _ => return Err(()),
            };
            let width = match channels {
                Channels::Mono => 1,
                Channels::Stereo => 2,
            };
            let preskip = u64::from(u16::from_le_bytes([head.data[10], head.data[11]]));
            format_sender
                .send(LiveFormat {
                    sample_rate: SampleRate(48_000),
                    channels: channels.clone(),
                })
                .map_err(|_| ())?;
            let _tags = packets.read_packet_expected().map_err(|_| ())?;
            let mut decoder = OpusDecoder::new(&channels).map_err(|_| ())?;
            let mut scratch = vec![0f32; 5760 * width];
            let mut decoded = 0u64;
            while let Some(packet) = packets.read_packet().map_err(|_| ())? {
                let frames = decoder.decode(&packet.data, &mut scratch).map_err(|_| ())?;
                let begin = decoded;
                let end = decoded.checked_add(frames as u64).ok_or(())?;
                decoded = end;
                let keep_begin = begin.max(preskip);
                let keep_end = if packet.last_in_stream() {
                    end.min(packet.absgp_page())
                } else {
                    end
                };
                if keep_end > keep_begin {
                    let first = usize::try_from(keep_begin - begin)
                        .map_err(|_| ())?
                        .checked_mul(width)
                        .ok_or(())?;
                    let last = usize::try_from(keep_end - begin)
                        .map_err(|_| ())?
                        .checked_mul(width)
                        .ok_or(())?;
                    if sender
                        .blocking_send(Ok(scratch[first..last].to_vec()))
                        .is_err()
                    {
                        return Ok(());
                    }
                }
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = sender.blocking_send(Err(()));
        }
    });
    let format = format_receiver.await.map_err(|_| ())?;
    Ok(Replay { format, receiver })
}
