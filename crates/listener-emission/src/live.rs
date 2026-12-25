//! One per-job session. The provider connection may die; its ledger does not.
mod ledger;
mod provider;
use ledger::Ledger;
mod segment;
mod source;
#[cfg(test)]
mod tests;

use crate::{
    Hearing_Data as Hearing, Hearing_Data_Heard_Data as Heard, SamplePosition, emitting::Bounding,
};
use futures_util::StreamExt;
use listener_library::{Backend, Failure, LiveFormat, Segmenting, Streaming, Term};
use provider::{Event, Provider};
use segment::{SegmentAction, Segmenter};
use source::Reader;
pub use source::Withdrawal;
use std::{path::PathBuf, time::Duration};
use tokio::time::Instant;

/// A backend that hears in a session, and what it is told of the sound.
pub struct Service<'a> {
    pub backend: &'a Backend,
    pub streaming: &'a Streaming,
    pub terms: &'a [Term],
    pub reopenings: usize,
    pub key: &'a str,
}
/// How often a growing stream is looked at: once a chunk.
pub trait Cadence {
    fn cadence(&self) -> Result<Duration, Failure>;
}
impl Cadence for Streaming {
    fn cadence(&self) -> Result<Duration, Failure> {
        u64::try_from(self.chunk.0.0)
            .ok()
            .filter(|milliseconds| *milliseconds > 0)
            .map(Duration::from_millis)
            .ok_or(Failure::LiveAudioUnreadable)
    }
}
pub enum Source {
    Growing {
        pcm: PathBuf,
        end: PathBuf,
        format: LiveFormat,
        stall: Duration,
        read_bytes: usize,
    },
    Replay(crate::opus::Replay),
}
#[derive(Clone, Copy)]
enum CommitKind {
    Boundary,
    Final,
}

struct Session<'a> {
    service: &'a Service<'a>,
    provider: Provider,
    ledger: Ledger,
    remaining_reopenings: usize,
    chunk: usize,
}
impl Session<'_> {
    async fn recover(&mut self, mut failure: Failure) -> Result<(), Failure> {
        // A connection that broke, or that the service closed, is opened again.
        while matches!(
            failure,
            Failure::Network(_) | Failure::ServiceClosedOpening | Failure::ServiceClosedSegments
        ) && self.remaining_reopenings > 0
        {
            self.remaining_reopenings -= 1;
            match Provider::open(self.service).await {
                Ok(mut connection) => match self.ledger.replay(&mut connection, self.chunk).await {
                    Ok(()) => {
                        self.provider = connection;
                        return Ok(());
                    }
                    Err(error) => failure = error,
                },
                Err(error) => failure = error,
            }
        }
        Err(failure)
    }
    async fn write(&mut self, actions: Vec<SegmentAction>) -> Result<(), Failure> {
        for action in actions {
            let result = match action {
                SegmentAction::Append(samples) => {
                    self.ledger.tail.extend_from_slice(&samples);
                    self.provider.append(&samples, self.chunk).await
                }
                SegmentAction::Commit(first) => {
                    let len = self.ledger.tail.len();
                    let index = self.ledger.close(
                        first,
                        self.service.streaming.sample_rate,
                        CommitKind::Boundary,
                    )?;
                    self.provider
                        .commit(index, len, CommitKind::Boundary, self.chunk)
                        .await
                }
            };
            if let Err(error) = result {
                self.recover(error).await?;
            }
        }
        Ok(())
    }
    async fn received(&mut self, event: Result<Option<Event>, Failure>) -> Result<(), Failure> {
        match event {
            Ok(Some(event)) => self.ledger.observe(event),
            Ok(None) => Ok(()),
            Err(error) => self.recover(error).await,
        }
    }
    async fn finish(
        mut self,
        last: Option<(u64, Vec<i16>)>,
        joiner: &str,
    ) -> Result<Hearing, Failure> {
        // Describe the entire tail before touching the socket. Even a failure
        // during its first append must yield the unpadded source interval.
        let final_commit = if let Some((first, samples)) = last {
            self.ledger.tail.extend_from_slice(&samples);
            let len = self.ledger.tail.len();
            let index =
                self.ledger
                    .close(first, self.service.streaming.sample_rate, CommitKind::Final)?;
            Some((index, samples, len))
        } else {
            None
        };
        let deadline = Instant::now() + self.service.backend.timeout.0.bound();
        let outcome = tokio::time::timeout_at(deadline, async {
            if let Some((index, samples, len)) = final_commit
                && let Err(error) = async {
                    self.provider.append(&samples, self.chunk).await?;
                    self.provider
                        .commit(index, len, CommitKind::Final, self.chunk)
                        .await
                }
                .await
            {
                self.recover(error).await?;
            }
            while self.ledger.pending != 0 {
                let event = self.provider.event().await;
                self.received(event).await?;
            }
            Ok(())
        })
        .await
        .unwrap_or(Err(Failure::LiveDeadlineReached));
        self.ledger.finish(joiner, outcome.err())
    }
}
impl Service<'_> {
    async fn open(&self, chunk: usize) -> Result<Session<'_>, Failure> {
        Ok(Session {
            provider: Provider::open(self).await?,
            service: self,
            chunk,
            remaining_reopenings: self.reopenings,
            ledger: Ledger::default(),
        })
    }

    /// The sound from the position to its end, cut at its pauses.
    pub async fn rest(
        &self,
        source: Source,
        segmenting: &Segmenting,
        position: &SamplePosition,
    ) -> Result<Hearing, Failure> {
        let reader = Reader::new(source);
        let first = position
            .preceding(self.streaming.sample_rate)
            .ok_or(Failure::LiveAudioUnreadable)?;
        let mut segmenter = Segmenter::new(reader.format(), self.streaming, segmenting, first)?;
        let input = reader.samples(self.streaming.cadence()?);
        tokio::pin!(input);
        let mut session = self.open(segmenter.chunk()).await?;
        loop {
            let step = tokio::select! {
                audio = input.next() => match audio {
                    Some(Ok(samples)) => session.write(segmenter.accept(&samples)).await,
                    // The sound stalled or could not be read: the service has no
                    // more to hear, and its connection closes with the session.
                    Some(Err(error)) => Err(error),
                    None => break,
                },
                event = session.provider.event() => session.received(event).await,
            };
            if let Err(error) = step {
                return session.ledger.interrupted(error);
            }
        }
        session
            .finish(segmenter.finish(), &segmenting.joiner.0.0)
            .await
    }

    /// One interval heard again as one commit; there is no pause detector here.
    pub async fn span(&self, samples: Vec<i16>) -> Result<Heard, Failure> {
        if samples.is_empty() {
            return Err(Failure::LiveAudioUnreadable);
        }
        let session = self.open(segment::chunk_samples(self.streaming)?).await?;
        match session.finish(Some((0, samples)), "").await? {
            Hearing::Heard(heard) => Ok(heard),
            Hearing::Incomplete(partial) => Err(partial.failure),
            Hearing::Failure(failure) => Err(failure),
        }
    }
}
