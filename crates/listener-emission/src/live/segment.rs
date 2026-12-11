use super::Failure;
use listener_library::{Channels, LiveFormat, Segmenting, Streaming};
pub(super) struct Segmenter {
    in_rate: u64,
    out_rate: u64,
    channels: usize,
    phase: u64,
    quiet: f32,
    pause: usize,
    longest: usize,
    append_samples: usize,
    audio: Vec<i16>,
    length: usize,
    first: u64,
    skip: u64,
    sound: bool,
    trailing: usize,
}
impl Segmenter {
    pub(super) fn new(
        format: &LiveFormat,
        stream: &Streaming,
        s: &Segmenting,
        first: u64,
    ) -> Result<Self, Failure> {
        let in_rate = u64::try_from(format.sample_rate.0)
            .ok()
            .filter(|v| *v > 0)
            .ok_or(Failure::LiveAudioUnreadable)?;
        let out_rate = u64::try_from(stream.sample_rate.0)
            .ok()
            .filter(|v| *v > 0)
            .ok_or(Failure::LiveAudioUnreadable)?;
        let output_rate_usize =
            usize::try_from(out_rate).map_err(|_| Failure::LiveAudioUnreadable)?;
        let pause_ms = usize::try_from(s.pause.0.0).map_err(|_| Failure::LiveAudioUnreadable)?;
        let longest_seconds =
            usize::try_from(s.longest.0.0).map_err(|_| Failure::LiveAudioUnreadable)?;

        Ok(Self {
            in_rate,
            out_rate,
            channels: match format.channels {
                Channels::Mono => 1,
                Channels::Stereo => 2,
            },
            phase: 0,
            quiet: 10f32.powf(s.quiet.0.0 as f32 / 20.),
            pause: pause_ms
                .checked_mul(output_rate_usize)
                .ok_or(Failure::LiveAudioUnreadable)?
                / 1000,
            longest: longest_seconds
                .checked_mul(output_rate_usize)
                .ok_or(Failure::LiveAudioUnreadable)?,
            append_samples: chunk_samples(stream)?,
            audio: vec![],
            length: 0,
            first,
            skip: first,
            sound: false,
            trailing: 0,
        })
    }
    fn append(&mut self, actions: &mut Vec<SegmentAction>) {
        if !self.audio.is_empty() {
            actions.push(SegmentAction::Append(std::mem::take(&mut self.audio)));
        }
    }
    fn commit(&mut self, actions: &mut Vec<SegmentAction>) {
        self.append(actions);
        actions.push(SegmentAction::Commit(self.first));
        self.first += self.length as u64;
        self.length = 0;
        self.trailing = 0;
        self.sound = false;
    }
    pub(super) fn accept(&mut self, input: &[f32]) -> Vec<SegmentAction> {
        let mut actions = Vec::new();
        for frame in input.chunks_exact(self.channels) {
            let mono = frame.iter().sum::<f32>() / self.channels as f32;
            self.phase += self.out_rate;
            while self.phase >= self.in_rate {
                self.phase -= self.in_rate;
                if self.skip != 0 {
                    self.skip -= 1;
                    continue;
                }
                self.length += 1;
                self.audio
                    .push((mono.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16);
                if mono.abs() <= self.quiet {
                    self.trailing += 1;
                } else {
                    self.trailing = 0;
                    self.sound = true;
                }
                if self.sound && self.audio.len() >= self.append_samples.max(1) {
                    self.append(&mut actions);
                }
                if self.sound && (self.trailing >= self.pause.max(1) || self.length >= self.longest)
                {
                    self.commit(&mut actions);
                } else if !self.sound && self.length >= self.longest {
                    // A span quiet for its whole maximum length is never uploaded.
                    self.audio.clear();
                    self.first += self.length as u64;
                    self.trailing = 0;
                    self.length = 0;
                }
            }
        }
        actions
    }
    pub(super) fn finish(self) -> Option<(u64, Vec<i16>)> {
        self.sound.then_some((self.first, self.audio))
    }
    pub(super) fn chunk(&self) -> usize {
        self.append_samples.max(1)
    }
}
pub(super) enum SegmentAction {
    Append(Vec<i16>),
    Commit(u64),
}

pub(super) fn chunk_samples(stream: &Streaming) -> Result<usize, Failure> {
    let ms = usize::try_from(stream.chunk.0.0).map_err(|_| Failure::LiveAudioUnreadable)?;
    let rate = usize::try_from(stream.sample_rate.0).map_err(|_| Failure::LiveAudioUnreadable)?;
    if ms == 0 || rate == 0 {
        return Err(Failure::LiveAudioUnreadable);
    }
    Ok((ms.checked_mul(rate).ok_or(Failure::LiveAudioUnreadable)? / 1000).max(1))
}
