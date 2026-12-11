//! One per-job session. The provider connection may die; its ledger does not.
mod ledger;
mod provider;
use ledger::Ledger;
mod segment;
mod source;

use futures_util::StreamExt;
use listener_emission::{OnSampleClock, SamplePosition};
use listener_library::{Backend, LiveFormat, Segmenting, Streaming, Term};
use provider::{Event, Provider};
use segment::{SegmentAction, Segmenter};
use source::Reader;
use std::{path::PathBuf, time::Duration};
use tokio::time::Instant;

#[derive(Debug)]
pub enum Failure {
    Audio,
    Address,
    Network(String),
    Service(String),
    Malformed,
    Stall,
    Timeout,
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Audio => f.write_str("The audio could not be read."),
            Self::Address => f.write_str("The realtime service address is not allowed."),
            Self::Network(s) | Self::Service(s) => f.write_str(s),
            Self::Malformed => f.write_str("The realtime service returned a malformed event."),
            Self::Stall => f.write_str("The live stream stopped growing before its end mark."),
            Self::Timeout => f.write_str("The realtime transcription deadline was reached."),
        }
    }
}

#[derive(Clone)]
pub struct Configuration {
    pub backend: Backend,
    pub streaming: Streaming,
    pub terms: Vec<Term>,
    pub segmenting: Segmenting,
    pub reopenings: usize,
    pub start: Option<SamplePosition>,
}
struct Service<'a> {
    backend: &'a Backend,
    streaming: &'a Streaming,
    terms: &'a [Term],
}
impl Service<'_> {
    fn backend_timeout(&self) -> Result<Duration, Failure> {
        u64::try_from(self.backend.timeout.0.0)
            .ok()
            .filter(|seconds| *seconds > 0)
            .map(Duration::from_secs)
            .ok_or(Failure::Timeout)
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
pub struct Heard {
    pub text: String,
    pub provider_id: Option<String>,
}

pub enum Hearing {
    Whole(Heard),
    Partial(listener_emission::Incomplete),
}
#[derive(Clone, Copy)]
enum CommitKind {
    Boundary,
    Final,
}

struct Session<'a> {
    configuration: Service<'a>,
    key: &'a str,
    provider: Provider,
    ledger: Ledger,
    remaining_reopenings: usize,
    chunk: usize,
}
impl Session<'_> {
    async fn recover(&mut self, mut failure: Failure) -> Result<(), Failure> {
        while matches!(failure, Failure::Network(_)) && self.remaining_reopenings > 0 {
            self.remaining_reopenings -= 1;
            match Provider::open(&self.configuration, self.key).await {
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
                        self.configuration.streaming.sample_rate,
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
            let index = self.ledger.close(
                first,
                self.configuration.streaming.sample_rate,
                CommitKind::Final,
            )?;
            Some((index, samples, len))
        } else {
            None
        };
        let deadline = Instant::now()
            .checked_add(self.configuration.backend_timeout()?)
            .ok_or(Failure::Timeout)?;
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
        .unwrap_or(Err(Failure::Timeout));
        self.ledger.finish(joiner, outcome.err())
    }
}
impl<'a> Session<'a> {
    async fn open(
        configuration: Service<'a>,
        key: &'a str,
        remaining_reopenings: usize,
        chunk: usize,
    ) -> Result<Self, Failure> {
        Ok(Self {
            provider: Provider::open(&configuration, key).await?,
            configuration,
            key,
            chunk,
            remaining_reopenings,
            ledger: Ledger::default(),
        })
    }
}
pub async fn run(source: Source, c: Configuration, key: String) -> Result<Hearing, Failure> {
    let reader = Reader::new(source);
    let first = match &c.start {
        Some(position) => position
            .preceding(c.streaming.sample_rate)
            .ok_or(Failure::Audio)?,
        None => 0,
    };
    let mut segmenter = Segmenter::new(reader.format(), &c.streaming, &c.segmenting, first)?;
    let cadence =
        Duration::from_millis(u64::try_from(c.streaming.chunk.0.0).map_err(|_| Failure::Audio)?);
    let input = reader.samples(cadence);
    tokio::pin!(input);
    let service = Service {
        backend: &c.backend,
        terms: &c.terms,
        streaming: &c.streaming,
    };
    let mut session = Session::open(service, &key, c.reopenings, segmenter.chunk()).await?;
    loop {
        let step = tokio::select! {
            audio = input.next() => match audio {
                Some(Ok(samples)) => session.write(segmenter.accept(&samples)).await,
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
        .finish(segmenter.finish(), &c.segmenting.joiner.0.0)
        .await
}

/// Retry one interval as one commit; there is no pause detector here.
pub async fn transcribe_span(
    samples: Vec<i16>,
    backend: Backend,
    streaming: Streaming,
    terms: Vec<Term>,
    reopenings: usize,
    key: String,
) -> Result<Heard, Failure> {
    if samples.is_empty() {
        return Err(Failure::Audio);
    }
    let chunk = segment::chunk_samples(&streaming)?;
    let service = Service {
        backend: &backend,
        streaming: &streaming,
        terms: &terms,
    };
    let session = Session::open(service, &key, reopenings, chunk).await?;
    match session.finish(Some((0, samples)), "").await? {
        Hearing::Whole(heard) => Ok(heard),
        Hearing::Partial(partial) => Err(Failure::Service(partial.failure.0)),
    }
}
