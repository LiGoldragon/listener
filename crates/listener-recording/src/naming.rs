//! A recording's name, and the file it is kept in.
use listener_library::{AudioLocation, Milliseconds};
use ogg::reading::PacketReader;
use std::{
    fs::File,
    io::{self, SeekFrom},
    path::{Path, PathBuf},
};

pub trait AudioLocating {
    fn audio_path(&self) -> PathBuf;
    fn audio_length(&self) -> Option<Milliseconds>;
}
impl AudioLocating for AudioLocation {
    fn audio_path(&self) -> PathBuf {
        Path::new(&self.directory.0).join(format!("{}.opus", self.job_id.0))
    }

    fn audio_length(&self) -> Option<Milliseconds> {
        // Ogg Opus granules count per-channel at 48 kHz. The largest Ogg page
        // is a 27-byte header, 255 laces and 255·255 payload bytes.
        const GRANULES_PER_MILLISECOND: u64 = 48;
        const TWO_PAGES: u64 = 2 * (27 + 255 + 255 * 255);
        let file = File::open(self.audio_path()).ok()?;
        let size = file.metadata().ok()?.len();
        let mut packets = PacketReader::new(file);
        let head = packets.read_packet_expected().ok()?;
        if !head.data.starts_with(b"OpusHead") {
            return None;
        }
        let skipped = u64::from(u16::from_le_bytes(head.data.get(10..12)?.try_into().ok()?));
        let serial = head.stream_serial();
        packets
            .seek_bytes(SeekFrom::Start(size.saturating_sub(TWO_PAGES)))
            .ok()?;
        while let Some(packet) = packets.read_packet().ok()? {
            if packet.last_in_stream() && packet.stream_serial() == serial {
                return Some(Milliseconds(
                    i64::try_from(
                        packet.absgp_page().saturating_sub(skipped) / GRANULES_PER_MILLISECOND,
                    )
                    .ok()?,
                ));
            }
        }
        None
    }
}

/// Bytes of the kernel's, for a name nothing else has.
pub fn random_bytes<const SIZE: usize>() -> io::Result<[u8; SIZE]> {
    let mut bytes = [0; SIZE];
    rustix::rand::getrandom(&mut bytes, rustix::rand::GetRandomFlags::empty())?;
    Ok(bytes)
}
