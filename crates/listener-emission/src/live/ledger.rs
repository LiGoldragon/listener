//! Span offsets refer to real, unpadded mono samples at the first provider's
//! rate. Text and failures survive a change of connection or of provider.
use super::{CommitKind, Event, Failure, Heard, Hearing, Provider};
use crate::{Count, First, Incomplete, SamplePosition, SampleSpan, SegmentResult};
use listener_library::{ProviderId, SampleRate, Text};
use std::collections::HashMap;

enum Answer {
    Pending(Vec<i16>),
    Completed { id: String, text: String },
    Rejected(Failure),
}
struct Span {
    range: SampleSpan,
    kind: CommitKind,
    answer: Answer,
}
#[derive(Default)]
pub(super) struct Ledger {
    spans: Vec<Span>,
    pub tail: Vec<i16>,
    acknowledged: HashMap<String, usize>,
    pub pending: usize,
}
impl Ledger {
    pub fn close(
        &mut self,
        first: u64,
        rate: SampleRate,
        kind: CommitKind,
    ) -> Result<usize, Failure> {
        let index = self.spans.len();
        let count = i64::try_from(self.tail.len()).map_err(|_| Failure::LiveAudioUnreadable)?;
        self.spans.push(Span {
            range: SampleSpan {
                sample_rate: rate,
                first: First(i64::try_from(first).map_err(|_| Failure::LiveAudioUnreadable)?),
                count: Count(count),
            },
            kind,
            answer: Answer::Pending(std::mem::take(&mut self.tail)),
        });
        self.pending += 1;
        Ok(index)
    }

    fn answer(&mut self, index: usize, answer: Answer) -> Result<(), Failure> {
        let span = self
            .spans
            .get_mut(index)
            .ok_or(Failure::LiveEventMalformed)?;
        if !matches!(span.answer, Answer::Pending(_)) {
            return Err(Failure::LiveEventMalformed);
        }
        span.answer = answer;
        self.pending -= 1;
        Ok(())
    }
    pub fn observe(&mut self, event: Event) -> Result<(), Failure> {
        match event {
            Event::Committed(index, id) => {
                if self.acknowledged.insert(id, index).is_some() {
                    return Err(Failure::LiveEventMalformed);
                }
                Ok(())
            }
            Event::Text(id, text) => {
                let index = self
                    .acknowledged
                    .remove(&id)
                    .ok_or(Failure::LiveEventMalformed)?;
                self.answer(index, Answer::Completed { id, text })
            }
            Event::ItemFailed(id, reason) => {
                let index = self
                    .acknowledged
                    .remove(&id)
                    .ok_or(Failure::LiveEventMalformed)?;
                self.answer(index, Answer::Rejected(reason))
            }
            Event::CommitFailed(index, reason) => self.answer(index, Answer::Rejected(reason)),
        }
    }
    pub async fn replay(&mut self, provider: &mut Provider, chunk: usize) -> Result<(), Failure> {
        self.acknowledged.clear();
        for (index, span) in self.spans.iter().enumerate() {
            if let Answer::Pending(samples) = &span.answer {
                provider.append(samples, chunk).await?;
                provider
                    .commit(index, samples.len(), span.kind, chunk)
                    .await?;
            }
        }
        provider.append(&self.tail, chunk).await
    }
    fn segments(self) -> Vec<SegmentResult> {
        self.spans
            .into_iter()
            .map(|s| match s.answer {
                Answer::Completed { text, .. } => SegmentResult::Text(Text(text)),
                Answer::Pending(_) | Answer::Rejected(_) => SegmentResult::Missing(s.range),
            })
            .collect()
    }

    /// The reader has NOT reached its end. Known commits are finite spans;
    /// the tail (including audio not yet recorded) must remain open-ended.
    pub fn interrupted(self, reason: Failure) -> Result<Hearing, Failure> {
        if !self
            .spans
            .iter()
            .any(|s| matches!(s.answer, Answer::Completed { .. } | Answer::Rejected(_)))
        {
            return Err(reason);
        }
        let last = &self.spans.last().ok_or(Failure::LiveEventMalformed)?.range;
        let remaining = SamplePosition {
            sample_rate: last.sample_rate,
            first: First(
                last.first
                    .0
                    .checked_add(last.count.0)
                    .ok_or(Failure::LiveAudioUnreadable)?,
            ),
        };
        let mut segments = self.segments();
        segments.push(SegmentResult::Remaining(remaining));
        Ok(Hearing::Incomplete(Incomplete {
            failure: reason,
            segment_result_vector: segments,
        }))
    }
    pub fn finish(self, joiner: &str, interruption: Option<Failure>) -> Result<Hearing, Failure> {
        let rejected = self.spans.iter().find_map(|s| match &s.answer {
            Answer::Rejected(why) => Some(why.clone()),
            _ => None,
        });
        let incomplete = self.pending != 0 || rejected.is_some();
        if incomplete {
            // An unheard session with no attributable span failure remains a
            // backend failure. Otherwise preserve every completed position.
            if rejected.is_none()
                && !self
                    .spans
                    .iter()
                    .any(|s| matches!(s.answer, Answer::Completed { .. }))
            {
                return Err(interruption.unwrap_or(Failure::LiveEventMalformed));
            }
            let why = rejected
                .or(interruption)
                .ok_or(Failure::LiveEventMalformed)?;
            return Ok(Hearing::Incomplete(Incomplete {
                failure: why,
                segment_result_vector: self.segments(),
            }));
        }
        if let Some(error) = interruption {
            return Err(error);
        }
        let provider_id_option = match &self.spans[..] {
            [
                Span {
                    answer: Answer::Completed { id, .. },
                    ..
                },
            ] => Some(ProviderId(id.clone())),
            _ => None,
        };
        let mut texts = self
            .spans
            .into_iter()
            .map(|s| match s.answer {
                Answer::Completed { text, .. } => Ok(text),
                _ => Err(Failure::LiveEventMalformed),
            })
            .collect::<Result<Vec<_>, _>>()?;
        texts.retain(|text| !text.is_empty());
        Ok(Hearing::Heard(Heard {
            text: Text(texts.join(joiner)),
            provider_id_option,
        }))
    }
}
