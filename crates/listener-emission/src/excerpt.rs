//! Reads one failed live span again from the recording which originally held it.
//!
//! Span coordinates are mono samples at the rate used by the first live
//! provider.  They deliberately describe the unpadded audio; padding is a
//! property of a provider adapter and must never enter a retry.
use crate::{SamplePosition, SampleSpan, Sound};
use listener_library::{Channels, LiveFormat, SampleRate};
use listener_place::{AudioLocating, LiveLocating};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

impl SamplePosition {
    /// A position is an absolute boundary on the unpadded recording timeline.
    /// Preserve its zero origin when a later backend has a different sample rate.
    pub fn preceding(&self, rate: SampleRate) -> Option<u64> {
        let first = u128::try_from(self.first.0).ok()?;
        let from = u128::try_from(self.sample_rate.0).ok().filter(|n| *n > 0)?;
        let to = u128::try_from(rate.0).ok().filter(|n| *n > 0)?;
        u64::try_from(first * to / from).ok()
    }
}

pub async fn pcm16(
    sound: &Sound,
    span: &SampleSpan,
    output_rate: SampleRate,
) -> Result<Vec<i16>, ()> {
    let first = u64::try_from(span.first.0).map_err(|_| ())?;
    let count = u64::try_from(span.count.0).map_err(|_| ())?;
    let coordinate_rate = positive_rate(&span.sample_rate)?;
    let output_rate = positive_rate(&output_rate)?;
    if count == 0 {
        return Err(());
    }

    match sound {
        Sound::Live(live) => {
            let input_rate = positive_rate(&live.live_format.sample_rate)?;
            let (begin, end) = input_bounds(first, count, input_rate, coordinate_rate)?;
            let channels = channel_count(&live.live_format);
            let frame_bytes = channels.checked_mul(4).ok_or(())?;
            let frames = usize::try_from(end.checked_sub(begin).ok_or(())?).map_err(|_| ())?;
            let mut bytes = vec![0; frames.checked_mul(frame_bytes).ok_or(())?];
            let mut file = tokio::fs::File::open(live.live_location.pcm_path())
                .await
                .map_err(|_| ())?;
            file.seek(std::io::SeekFrom::Start(
                begin
                    .checked_mul(u64::try_from(frame_bytes).map_err(|_| ())?)
                    .ok_or(())?,
            ))
            .await
            .map_err(|_| ())?;
            file.read_exact(&mut bytes).await.map_err(|_| ())?;
            let mono = bytes
                .chunks_exact(frame_bytes)
                .map(|frame| {
                    frame
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|sample| f32::from_le_bytes(*sample))
                        .sum::<f32>()
                        / channels as f32
                })
                .collect::<Vec<_>>();
            resample(
                &mono,
                begin,
                input_rate,
                first,
                count,
                coordinate_rate,
                output_rate,
            )
        }
        Sound::AudioLocation(location) => {
            let mut replay = crate::opus::open(location.audio_path()).await?;
            let format = replay.format.clone();
            let input_rate = positive_rate(&format.sample_rate)?;
            let (begin, end) = input_bounds(first, count, input_rate, coordinate_rate)?;
            let channels = channel_count(&format);
            let wanted = usize::try_from(end.checked_sub(begin).ok_or(())?).map_err(|_| ())?;
            let mut mono = Vec::with_capacity(wanted);
            let mut position = 0_u64;
            while position < end {
                let samples = replay.receiver.recv().await.ok_or(())??;
                let frame_count = samples.len() / channels;
                let next = position
                    .checked_add(u64::try_from(frame_count).map_err(|_| ())?)
                    .ok_or(())?;
                let take_begin = begin.max(position);
                let take_end = end.min(next);
                for frame in take_begin..take_end {
                    let local = usize::try_from(frame - position).map_err(|_| ())?;
                    let offset = local.checked_mul(channels).ok_or(())?;
                    mono.push(
                        samples[offset..offset + channels].iter().sum::<f32>() / channels as f32,
                    );
                }
                position = next;
            }
            if mono.len() != wanted {
                return Err(());
            }
            resample(
                &mono,
                begin,
                input_rate,
                first,
                count,
                coordinate_rate,
                output_rate,
            )
        }
    }
}

/// A raw stream can stall before the recording ends. Its still-open suffix
/// therefore comes from the finalized Opus, including samples which never
/// made it to the raw file. No earlier decoded sample is sent to the backend.
pub async fn remaining_wave(
    path: std::path::PathBuf,
    start: &SamplePosition,
) -> Result<Option<Vec<u8>>, ()> {
    let mut replay = crate::opus::open(path).await?;
    let width = channel_count(&replay.format);
    let rate = replay.format.sample_rate;
    let mut skip = start.preceding(rate).ok_or(())?;
    let mut suffix = Vec::new();
    while let Some(block) = replay.receiver.recv().await {
        let samples = block?;
        let frames = samples.len() / width;
        let skipped = usize::try_from(skip.min(frames as u64)).map_err(|_| ())?;
        skip -= skipped as u64;
        for frame in samples[skipped * width..].chunks_exact(width) {
            let mono = frame.iter().sum::<f32>() / width as f32;
            suffix.push((mono.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16);
        }
    }
    if skip != 0 {
        return Err(());
    }
    if suffix.is_empty() {
        Ok(None)
    } else {
        wave(&suffix, rate).map(Some)
    }
}

pub fn wave(samples: &[i16], rate: SampleRate) -> Result<Vec<u8>, ()> {
    let rate = u32::try_from(positive_rate(&rate)?).map_err(|_| ())?;
    let data_bytes = u32::try_from(samples.len().checked_mul(2).ok_or(())?).map_err(|_| ())?;
    let file_bytes = 36_u32.checked_add(data_bytes).ok_or(())?;
    let byte_rate = rate.checked_mul(2).ok_or(())?;
    let total_bytes = file_bytes.checked_add(8).ok_or(())?;
    let mut out = Vec::with_capacity(usize::try_from(total_bytes).map_err(|_| ())?);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_bytes.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(out)
}

fn channel_count(format: &LiveFormat) -> usize {
    match format.channels {
        Channels::Mono => 1,
        Channels::Stereo => 2,
    }
}

fn positive_rate(rate: &SampleRate) -> Result<u64, ()> {
    u64::try_from(rate.0)
        .ok()
        .filter(|rate| *rate != 0)
        .ok_or(())
}

fn source_frame(sample: u64, input_rate: u64, output_rate: u64) -> Result<u64, ()> {
    // The live segmenter emits output sample n from this source frame.
    let numerator = u128::from(sample)
        .checked_add(1)
        .and_then(|n| n.checked_mul(u128::from(input_rate)))
        .and_then(|n| n.checked_sub(1))
        .ok_or(())?;
    u64::try_from(numerator / u128::from(output_rate)).map_err(|_| ())
}

fn input_bounds(
    first: u64,
    count: u64,
    input_rate: u64,
    coordinate_rate: u64,
) -> Result<(u64, u64), ()> {
    let last = first
        .checked_add(count)
        .and_then(|end| end.checked_sub(1))
        .ok_or(())?;
    let begin = source_frame(first, input_rate, coordinate_rate)?;
    let end = source_frame(last, input_rate, coordinate_rate)?
        .checked_add(1)
        .ok_or(())?;
    Ok((begin, end))
}

fn resample(
    source: &[f32],
    source_begin: u64,
    input_rate: u64,
    first: u64,
    count: u64,
    coordinate_rate: u64,
    output_rate: u64,
) -> Result<Vec<i16>, ()> {
    let count_usize = usize::try_from(count).map_err(|_| ())?;
    let mut primary = Vec::with_capacity(count_usize);
    for offset in 0..count {
        let sample = first.checked_add(offset).ok_or(())?;
        let frame = source_frame(sample, input_rate, coordinate_rate)?;
        let local = usize::try_from(frame.checked_sub(source_begin).ok_or(())?).map_err(|_| ())?;
        primary.push(*source.get(local).ok_or(())?);
    }
    let output_count = u128::from(count)
        .checked_mul(u128::from(output_rate))
        .ok_or(())?
        / u128::from(coordinate_rate);
    let output_count = usize::try_from(output_count).map_err(|_| ())?;
    if output_count == 0 {
        return Err(());
    }
    let mut result = Vec::with_capacity(output_count);
    for offset in 0..output_count {
        let coordinate_sample = source_frame(
            u64::try_from(offset).map_err(|_| ())?,
            coordinate_rate,
            output_rate,
        )?;
        let sample = *primary
            .get(usize::try_from(coordinate_sample).map_err(|_| ())?)
            .ok_or(())?;
        result.push((sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16);
    }
    Ok(result)
}
