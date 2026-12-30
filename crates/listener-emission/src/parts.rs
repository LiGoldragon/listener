//! A recording cut into parts that no service refuses. A part ends in the
//! quietest moment near its longest, between two words, and the next begins
//! with the sample that follows: nothing is left out, and nothing is in two.
use listener_library::{Failure, Milliseconds, Seconds};
use meta_signal_listener::{Continuity, HearingRules};
use std::{collections::VecDeque, time::Duration};

use crate::emitting::Bounding;

/// One packet of the recording, and its sound in mono: what it holds of the
/// recording, without what stands before the start or after the end.
pub struct Frame {
    pub packet: Vec<u8>,
    pub samples: Vec<i16>,
    /// How far the packet reaches, in the positions of its file.
    pub positions: u64,
    /// How much of that comes after the end of the recording.
    pub beyond: u64,
}

/// Whether a part has sound that can be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Audible(pub bool);

/// What is done with a recording's sound, in order.
pub trait Taking {
    /// The headers of the file it is kept in, before any sound.
    fn headers(&mut self, _head: &[u8], _tags: &[u8]) {}
    fn sound(&mut self, frame: Frame) -> Result<(), Failure>;
    /// The part ends here, and another begins.
    fn part(&mut self, audible: Audible) -> Result<(), Failure>;
    /// The last part ends here.
    fn end(&mut self, audible: Audible) -> Result<(), Failure>;
}

/// The longest one part may be: as long as one session of a service is used,
/// where that is shorter.
pub trait Parting {
    fn longest(&self) -> Option<Seconds>;
}
impl Parting for Continuity {
    fn longest(&self) -> Option<Seconds> {
        let limits = [self.piece_limit.0, self.session_length.0];
        limits.into_iter().flatten().min_by_key(|limit| limit.0)
    }
}

/// The samples a time holds at a rate.
pub fn samples(time: Duration, rate: u64) -> usize {
    let samples = time.as_millis() * u128::from(rate) / 1000;
    usize::try_from(samples).unwrap_or(usize::MAX)
}

/// How loud some sound is: the mean of its samples squared.
fn loudness(samples: &[i16]) -> f64 {
    let squared = |sample: &i16| u64::from(sample.unsigned_abs()).pow(2);
    samples.iter().map(squared).sum::<u64>() as f64 / samples.len().max(1) as f64
}

pub struct Cutter {
    /// The samples of the longest part.
    longest: Option<usize>,
    /// The samples before that, where the quietest moment is looked for.
    search: usize,
    /// The samples of that moment.
    pause: usize,
    /// The loudness above which sound can be heard.
    loud: f64,
    /// The samples louder than that in a part with something to hear.
    heard: usize,
    /// The samples of this part.
    length: usize,
    /// Those that were passed on and can be heard.
    audible: usize,
    /// What follows the quietest moment so far: the next part, if none is quieter.
    held: VecDeque<Frame>,
    /// How loud the quietest moment was.
    quietest: Option<f64>,
    /// The frames of the moment that ends now: their samples, and how loud each
    /// is as it is heard, by its logarithm.
    moment: VecDeque<(usize, f64)>,
}

impl Cutter {
    pub fn new(continuity: &Continuity, rules: &HearingRules, rate: u64) -> Self {
        let time = |Milliseconds(time)| Duration::from_millis(u64::try_from(time).unwrap_or(0));
        let longest = (continuity.longest()).map(|limit| samples(limit.bound(), rate).max(1));
        Self {
            longest,
            search: samples(rules.pause_search.0.bound(), rate).min(longest.unwrap_or(0) / 2),
            pause: samples(time(rules.pause_length.0), rate).max(1),
            loud: f64::from(i16::MIN).powi(2) * 10f64.powf(rules.loudness.0 as f64 / 10.0),
            heard: samples(time(rules.audible_time.0), rate).max(1),
            length: 0,
            audible: 0,
            held: VecDeque::new(),
            quietest: None,
            moment: VecDeque::new(),
        }
    }

    pub fn sound(&mut self, frame: Frame, taking: &mut impl Taking) -> Result<(), Failure> {
        let count = frame.samples.len();
        if (self.longest).is_some_and(|longest| self.length != 0 && self.length + count > longest) {
            self.cut(taking)?;
        }
        self.length += count;
        if (self.longest).is_none_or(|longest| self.length <= longest - self.search) {
            return self.pass(frame, taking);
        }
        (self.moment).push_back((count, loudness(&frame.samples).ln_1p()));
        self.held.push_back(frame);
        let mut length: usize = self.moment.iter().map(|(count, _)| count).sum();
        while let Some((first, _)) = self.moment.front()
            && length - first >= self.pause
        {
            length -= first;
            self.moment.pop_front();
        }
        // A frame weighs less the farther it is from the middle: where he speaks
        // without a pause, the short gap between two words is quieter than a
        // word said softly.
        let frames = self.moment.len();
        let loudness = (self.moment.iter().enumerate())
            .map(|(index, (_, loudness))| loudness / (1 + index.abs_diff(frames / 2)) as f64)
            .sum();
        // Of two as quiet, the later: a part is as long as it can be.
        if length >= self.pause && self.quietest.is_none_or(|quietest| loudness <= quietest) {
            self.quietest = Some(loudness);
            let next = frames.div_ceil(2) - 1;
            while self.held.len() > next
                && let Some(frame) = self.held.pop_front()
            {
                self.pass(frame, taking)?;
            }
        }
        Ok(())
    }

    pub fn end(&mut self, taking: &mut impl Taking) -> Result<(), Failure> {
        self.release(taking)?;
        taking.end(self.audible())
    }

    /// Ends the part in its quietest moment; what follows begins the next. A
    /// part in which no whole moment was looked at ends where it is longest.
    fn cut(&mut self, taking: &mut impl Taking) -> Result<(), Failure> {
        if self.quietest.take().is_none() {
            self.release(taking)?;
        }
        taking.part(self.audible())?;
        self.audible = 0;
        self.moment.clear();
        self.length = self.held.iter().map(|frame| frame.samples.len()).sum();
        self.release(taking)
    }

    fn release(&mut self, taking: &mut impl Taking) -> Result<(), Failure> {
        while let Some(frame) = self.held.pop_front() {
            self.pass(frame, taking)?;
        }
        Ok(())
    }

    fn pass(&mut self, frame: Frame, taking: &mut impl Taking) -> Result<(), Failure> {
        let count = frame.samples.len();
        if loudness(&frame.samples) > self.loud {
            self.audible += count;
        }
        taking.sound(frame)
    }

    fn audible(&self) -> Audible {
        Audible(self.audible >= self.heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meta_signal_listener::*;

    /// One frame is 20 milliseconds at this rate, and ten samples.
    const RATE: u64 = 500;
    const FRAME: usize = 10;

    #[derive(Default)]
    struct Taken {
        parts: Vec<(Vec<i16>, Audible)>,
        part: Vec<i16>,
        ended: bool,
    }
    impl Taking for Taken {
        fn sound(&mut self, frame: Frame) -> Result<(), Failure> {
            self.part.extend(frame.samples);
            Ok(())
        }
        fn part(&mut self, audible: Audible) -> Result<(), Failure> {
            self.parts.push((std::mem::take(&mut self.part), audible));
            Ok(())
        }
        fn end(&mut self, audible: Audible) -> Result<(), Failure> {
            self.ended = true;
            self.part(audible)
        }
    }

    fn cutter(piece: Option<i64>, session: Option<i64>, search: i64) -> Cutter {
        Cutter::new(
            &Continuity {
                piece_limit: PieceLimit(piece.map(Seconds)),
                long_notice: LongNotice(None),
                session_length: SessionLength(session.map(Seconds)),
            },
            &HearingRules {
                pause_search: PauseSearch(Seconds(search)),
                pause_length: PauseLength(Milliseconds(300)),
                loudness: Loudness(-55),
                audible_time: AudibleTime(Milliseconds(1000)),
                broken_answer: BrokenAnswer(Vec::new()),
            },
            RATE,
        )
    }

    /// The parts of the sound, which joined are the sound, whatever the cuts.
    fn cut(mut cutter: Cutter, sound: &[i16]) -> Vec<(Vec<i16>, Audible)> {
        let mut taken = Taken::default();
        for samples in sound.chunks(FRAME) {
            let frame = Frame {
                packet: Vec::new(),
                samples: samples.to_vec(),
                positions: 960,
                beyond: 0,
            };
            cutter.sound(frame, &mut taken).unwrap();
        }
        cutter.end(&mut taken).unwrap();
        assert!(taken.ended);
        let joined: Vec<i16> = (taken.parts.iter())
            .flat_map(|(part, _)| part.iter().copied())
            .collect();
        assert_eq!(joined, sound);
        taken.parts
    }

    /// So many seconds of sound, each sample its own.
    fn loud(seconds: usize) -> Vec<i16> {
        (0..seconds * RATE as usize)
            .map(|index| 2000 + (index % 7919) as i16)
            .collect()
    }

    fn quiet(sound: &mut [i16], from: usize, frames: usize, level: i16) {
        sound[from..from + frames * FRAME].fill(level);
    }

    #[test]
    fn a_part_ends_in_the_quietest_moment_near_its_longest() {
        let mut sound = loud(95);
        quiet(&mut sound, 20 * 500, 40, 0); // before the search: not looked at
        quiet(&mut sound, 52 * 500, 20, 9);
        quiet(&mut sound, 55 * 500, 15, 3); // the quietest of the first part
        quiet(&mut sound, 58 * 500, 3, 0); // a gap between two words, not a pause
        let parts = cut(cutter(Some(60), None, 10), &sound);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].0.len(), 55 * 500 + 8 * FRAME);
    }

    #[test]
    fn where_he_speaks_without_a_pause_it_is_cut_between_two_words() {
        // Words of 200 to 440 milliseconds, with gaps of 60 between them.
        let (mut sound, mut gaps) = (Vec::new(), Vec::new());
        let mut word = 0;
        while sound.len() < 200 * RATE as usize {
            let loudness = 300 + 500 * (word % 5) as i16;
            sound.extend(vec![loudness; (10 + word * 7 % 13) * FRAME]);
            gaps.push(sound.len() + FRAME..sound.len() + 3 * FRAME);
            sound.extend([7; 3 * FRAME]);
            word += 1;
        }
        let parts = cut(cutter(Some(60), None, 10), &sound);
        assert_eq!(parts.len(), 4);
        let mut end = 0;
        for (part, _) in &parts[..3] {
            end += part.len();
            assert!(gaps.iter().any(|gap| gap.contains(&end)), "cut at {end}");
        }
    }

    #[test]
    fn of_moments_as_quiet_the_latest_is_taken() {
        let parts = cut(cutter(Some(60), None, 10), &vec![0; 130 * 500]);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].0.len(), 60 * 500 - 7 * FRAME);
    }

    #[test]
    fn no_part_is_longer_than_the_shorter_limit() {
        let mut sound = loud(400);
        for at in (0..390).step_by(7) {
            quiet(&mut sound, at * 500, 16, (at % 11) as i16);
        }
        for (piece, session, longest) in [
            (Some(60), None, 60),
            (Some(60), Some(30), 30),
            (None, Some(45), 45),
        ] {
            let parts = cut(cutter(piece, session, 10), &sound);
            assert!(parts.len() > 1);
            assert!(parts.iter().all(|(part, _)| part.len() <= longest * 500));
        }
        assert_eq!(cut(cutter(None, None, 10), &sound).len(), 1);
    }

    #[test]
    fn where_no_moment_is_looked_for_a_part_ends_at_its_longest() {
        let parts = cut(cutter(Some(30), None, 0), &loud(70));
        let lengths: Vec<_> = parts.iter().map(|(part, _)| part.len()).collect();
        assert_eq!(lengths, [30 * 500, 30 * 500, 10 * 500]);
    }

    #[test]
    fn each_part_says_of_itself_whether_there_was_something_to_hear() {
        let mut sound = vec![2; 90 * 500];
        sound[70 * 500..71 * 500].fill(400);
        let parts = cut(cutter(Some(30), None, 5), &sound);
        let audible: Vec<_> = parts.iter().map(|(_, audible)| audible.0).collect();
        assert_eq!(audible, [false, false, true, false]);
    }
}
