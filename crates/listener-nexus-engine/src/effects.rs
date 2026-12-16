//! Operations that await other programs. Workers cannot access Memory.
use listener_emission::*;
use listener_library::*;
use listener_memory::operations::Trial_Data;
use nexus_serving::{EmissionLane, Emitting, Unobserved};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, watch},
    time::timeout,
};

pub fn duration(seconds: Seconds) -> Duration {
    // The configuration is validated before it enters Matrix.
    Duration::from_secs(seconds.0 as u64)
}

type Exchange = Result<Outcome, Unobserved>;
pub struct AudioEnd(pub watch::Receiver<bool>);
impl AudioEnd {
    pub async fn whole(&mut self) {
        let _ = self.0.wait_for(|whole| *whole).await;
    }
}

pub struct Effects {
    pub emission: Arc<EmissionLane>,
    pub frame_capacity: usize,
    /// The admission's deadline, the bound of every frame the lane writes or
    /// reads; the per-job timers bound the operations around the call.
    pub frame_deadline: Duration,
    pub desktop: Mutex<()>,
    /// The words a notice is said in: the Wording kept, which the owner
    /// replaces when it is set.
    pub wording: watch::Sender<Wording>,
}
pub struct HearingWork {
    pub program: Program,
    pub location: AudioLocation,
    pub trial: Trial_Data,
    pub format: LiveFormat,
    pub end: AudioEnd,
    pub desktop_deadline: DesktopDeadline,
}
pub struct HandingWork {
    pub ready: Ready,
    pub deadline: DesktopDeadline,
    pub paste_program: Program,
    pub copy_program: Program,
}

pub trait HearingJob {
    async fn hear(&self, job: HearingWork) -> Hearing;
}
pub trait HandingText {
    async fn hand(&self, job: HandingWork) -> Handing;
}
pub trait Notifying {
    async fn notify(&self, notice: Notice, deadline: DesktopDeadline);
}
impl Effects {
    /// The emission is carried out on the blocking pool, since the lane
    /// blocks until the translator answers.
    fn emitted(&self, request: Emission) -> impl std::future::Future<Output = Exchange> + use<> {
        let lane = Arc::clone(&self.emission);
        let capacity = self.frame_capacity;
        let frame_deadline = self.frame_deadline;
        let carrying = tokio::task::spawn_blocking(move || {
            lane.emit::<Emission, Outcome>(&request, frame_deadline, capacity)
        });
        async move { carrying.await.unwrap_or(Err(Unobserved::Unanswered)) }
    }
    /// The Nexus bounds the transcriptions by the backend's timeout. A desktop
    /// emission (paste, copy, notify) carries its own deadline and is not
    /// bounded here: the translator answers by it, having killed what it
    /// started, and the Nexus awaits that answer through `emitted`. A call
    /// the Nexus stopped awaiting would leave the program it started running.
    async fn before_deadline(&self, request: Emission, deadline: Seconds) -> Exchange {
        let deadline = duration(deadline);
        timeout(deadline, self.emitted(request))
            .await
            .unwrap_or(Err(Unobserved::Unanswered))
    }
    // A live session can last the entire recording. Its response timer starts
    // at the end of recording (or immediately for a completed replay).
    async fn listen(&self, request: Listen_Data, end: &mut AudioEnd) -> Exchange {
        let deadline = duration(request.backend.timeout.0);
        let call = self.emitted(Emission::Listen(request));
        tokio::pin!(call);
        tokio::select! {
            result = &mut call => result,
            () = end.whole() => timeout(deadline, call).await.unwrap_or(Err(Unobserved::Unanswered)),
        }
    }
}
impl Notifying for Effects {
    /// The notice is said in the words kept when it is sent.
    async fn notify(&self, notice: Notice, deadline: DesktopDeadline) {
        let words = notice.rendered(&self.wording.borrow(), deadline);
        let _ = self.emitted(Emission::Notify(words)).await;
    }
}
enum WholeAttempt {
    Heard {
        text: Text,
        provider_id: Option<ProviderId>,
    },
    Partial(Incomplete),
    Failed(Failing),
}

fn whole_attempt(exchange: Exchange) -> WholeAttempt {
    match exchange {
        Ok(Outcome::Listening(Listening_Data::Heard(heard))) => WholeAttempt::Heard {
            text: heard.text,
            provider_id: heard.provider_id_option,
        },
        Ok(Outcome::Transcription(Transcription_Data::Heard(heard))) => WholeAttempt::Heard {
            text: heard.text,
            provider_id: heard.provider_id_option,
        },
        Ok(Outcome::Listening(Listening_Data::Partial(incomplete)))
        | Ok(Outcome::Transcription(Transcription_Data::Partial(incomplete))) => {
            WholeAttempt::Partial(incomplete)
        }
        Ok(Outcome::Listening(Listening_Data::Failure(failure)))
        | Ok(Outcome::Transcription(Transcription_Data::Failure(failure))) => {
            WholeAttempt::Failed(Failing::Failure(failure))
        }
        Err(unobserved) => WholeAttempt::Failed(Failing::Unobserved(unobserved)),
        Ok(_) => WholeAttempt::Failed(Failing::Unobserved(Unobserved::Unanswered)),
    }
}

fn span_source(job: &HearingWork) -> SpanSource {
    job.trial.live_location_option.as_ref().map_or_else(
        || SpanSource::Kept(job.location.clone()),
        |live_location| {
            SpanSource::Live(Live_Data {
                live_location: live_location.clone(),
                live_format: job.format.clone(),
            })
        },
    )
}

fn joined(segments: &[SegmentResult], joiner: &str) -> Option<Text> {
    segments
        .iter()
        .map(|segment| match segment {
            SegmentResult::Completed(text) => Some(text.0.as_str()),
            SegmentResult::Missing(_) | SegmentResult::Remaining(_) => None,
        })
        .collect::<Option<Vec<_>>>()
        .map(|texts| Text(texts.join(joiner)))
}

impl Effects {
    async fn attempt_from_position(
        &self,
        job: &mut HearingWork,
        backend: &Backend,
        start: Option<SamplePosition>,
    ) -> WholeAttempt {
        let sent = if let Some(live) = &job.trial.live_location_option
            && backend.protocol.streaming().is_some()
        {
            self.listen(
                Listen_Data {
                    live_location: live.clone(),
                    live_format: job.format.clone(),
                    program: job.program.clone(),
                    backend: backend.clone(),
                    term_vector: job.trial.term_vector.clone(),
                    segmenting: job.trial.segmenting.clone(),
                    stall: job.trial.stall,
                    reopenings: job.trial.reopenings,
                    sample_position_option: start,
                },
                &mut job.end,
            )
            .await
        } else {
            job.end.whole().await;
            self.before_deadline(
                Emission::Transcribe(Transcribe_Data {
                    program: job.program.clone(),
                    audio_location: job.location.clone(),
                    backend: backend.clone(),
                    term_vector: job.trial.term_vector.clone(),
                    segmenting: job.trial.segmenting.clone(),
                    reopenings: job.trial.reopenings,
                    sample_position_option: start,
                }),
                backend.timeout.0,
            )
            .await
        };
        whole_attempt(sent)
    }

    async fn one_span(
        &self,
        job: &mut HearingWork,
        backend: &Backend,
        span: SampleSpan,
    ) -> Result<Text, Failing> {
        if backend.protocol.streaming().is_none() || job.trial.live_location_option.is_none() {
            job.end.whole().await;
        }
        let request = TranscribeSpan_Data {
            program: job.program.clone(),
            span_source: span_source(job),
            sample_span: span,
            backend: backend.clone(),
            term_vector: job.trial.term_vector.clone(),
            reopenings: job.trial.reopenings,
        };
        match self
            .before_deadline(Emission::TranscribeSpan(request), backend.timeout.0)
            .await
        {
            Ok(Outcome::SpanTranscription(SpanTranscription_Data::Heard(h))) => Ok(h.text),
            Ok(Outcome::SpanTranscription(SpanTranscription_Data::Failure(f))) => {
                Err(Failing::Failure(f))
            }
            Err(u) => Err(Failing::Unobserved(u)),
            _ => Err(Failing::Unobserved(Unobserved::Unanswered)),
        }
    }

    async fn fill_gaps(
        &self,
        job: &mut HearingWork,
        backend: &Backend,
        partial: &mut Vec<SegmentResult>,
    ) -> Result<(), Failing> {
        let mut first_failure = None;
        for segment in std::mem::take(partial) {
            let result = match &segment {
                SegmentResult::Completed(_) => {
                    partial.push(segment);
                    continue;
                }
                SegmentResult::Missing(span) => {
                    self.one_span(job, backend, span.clone()).await.map(|text| {
                        partial.push(SegmentResult::Completed(text));
                    })
                }
                SegmentResult::Remaining(position) => match self
                    .attempt_from_position(job, backend, Some(position.clone()))
                    .await
                {
                    WholeAttempt::Heard { text, .. } => {
                        // An empty continuation has no span and adds no joiner.
                        if !text.0.is_empty() {
                            partial.push(SegmentResult::Completed(text));
                        }
                        Ok(())
                    }
                    WholeAttempt::Partial(next) => {
                        partial.extend(next.segment_result_vector);
                        first_failure.get_or_insert(Failing::Failure(next.failure));
                        continue;
                    }
                    WholeAttempt::Failed(failing) => Err(failing),
                },
            };
            if let Err(failing) = result {
                first_failure.get_or_insert(failing);
                partial.push(segment);
            }
        }
        first_failure.map_or(Ok(()), Err)
    }
}

impl HearingJob for Effects {
    async fn hear(&self, mut job: HearingWork) -> Hearing {
        let mut attempts = Vec::new();
        let mut partial: Option<Vec<SegmentResult>> = None;
        let joiner = job.trial.segmenting.joiner.0.0.clone();
        for backend in std::mem::take(&mut job.trial.backend_vector) {
            let backend_name = backend.backend_name.clone();
            let answer = if let Some(segments) = &mut partial {
                match self.fill_gaps(&mut job, &backend, segments).await {
                    Ok(()) => match joined(segments, &joiner) {
                        Some(text) => WholeAttempt::Heard {
                            text,
                            provider_id: None,
                        },
                        None => WholeAttempt::Failed(Failing::Unobserved(Unobserved::Unanswered)),
                    },
                    Err(failing) => WholeAttempt::Failed(failing),
                }
            } else {
                self.attempt_from_position(&mut job, &backend, None).await
            };
            let failure = match answer {
                // A backend that answers with no words heard nothing: audio
                // with no speech, or none at all. It is a failed try.
                WholeAttempt::Heard { text, .. } if text.0.trim().is_empty() => {
                    Failing::Failure(Failure::NothingHeard)
                }
                WholeAttempt::Heard { text, provider_id } => {
                    job.end.whole().await;
                    return Hearing::Heard(Heard_Data {
                        transcript: Transcript {
                            backend_name,
                            provider_id_option: provider_id,
                            text,
                        },
                        try_vector: attempts,
                    });
                }
                WholeAttempt::Partial(incomplete) => {
                    partial = Some(incomplete.segment_result_vector);
                    Failing::Failure(incomplete.failure)
                }
                WholeAttempt::Failed(failing) => failing,
            };
            let attempt = Try {
                backend_name,
                failing: failure,
            };
            self.notify(Notice::BackendFailed(attempt.clone()), job.desktop_deadline)
                .await;
            attempts.push(attempt);
        }
        job.end.whole().await;
        self.notify(Notice::Exhausted(job.location.job_id), job.desktop_deadline)
            .await;
        Hearing::Exhausted(attempts)
    }
}

trait CopyingText {
    async fn copy(&self, program: Program, ready: Ready, deadline: DesktopDeadline) -> Handing;
    async fn delivery_failed(
        &self,
        id: JobId,
        delivery: Delivery,
        failing: Failing,
        deadline: DesktopDeadline,
    );
}
impl CopyingText for Effects {
    async fn copy(&self, program: Program, ready: Ready, deadline: DesktopDeadline) -> Handing {
        let sent = self
            .emitted(Emission::Copy(Copy_Data {
                program,
                text: ready.text,
                desktop_deadline: deadline,
            }))
            .await;
        let failing = match sent {
            Ok(Outcome::Copying(Copying_Data::Copied)) => {
                self.notify(Notice::Copied(ready.job_id), deadline).await;
                return Handing::Copied;
            }
            Ok(Outcome::Copying(Copying_Data::Failure(failure))) => Failing::Failure(failure),
            Err(unobserved) => Failing::Unobserved(unobserved),
            Ok(_) => Failing::Unobserved(Unobserved::Unanswered),
        };
        self.delivery_failed(ready.job_id, Delivery::Copied, failing, deadline)
            .await;
        Handing::Kept
    }
    async fn delivery_failed(
        &self,
        id: JobId,
        delivery: Delivery,
        failing: Failing,
        deadline: DesktopDeadline,
    ) {
        self.notify(
            Notice::DeliveryFailed(DeliveryFailed_Data {
                job_id: id,
                delivery,
                failing,
            }),
            deadline,
        )
        .await;
    }
}
impl HandingText for Effects {
    async fn hand(&self, work: HandingWork) -> Handing {
        let _exclusive = self.desktop.lock().await;
        let HandingWork {
            ready,
            deadline,
            paste_program,
            copy_program,
        } = work;
        match ready.delivery {
            Delivery::Kept => Handing::Kept,
            Delivery::Copied => self.copy(copy_program, ready, deadline).await,
            Delivery::Pasted => {
                let sent = self
                    .emitted(Emission::Paste(Paste_Data {
                        program: paste_program,
                        text: ready.text.clone(),
                        desktop_deadline: deadline,
                    }))
                    .await;
                let failing = match sent {
                    Ok(Outcome::Pasting(Pasting_Data::Pasted)) => return Handing::Pasted,
                    Ok(Outcome::Pasting(Pasting_Data::Failure(failure))) => {
                        Failing::Failure(failure)
                    }
                    Err(unobserved) => Failing::Unobserved(unobserved),
                    Ok(_) => Failing::Unobserved(Unobserved::Unanswered),
                };
                // The program may have reached the desktop: one unanswered, or one
                // killed at its deadline, is never replayed or copied in its place.
                let uncertain = matches!(
                    failing,
                    Failing::Unobserved(Unobserved::Unanswered)
                        | Failing::Failure(Failure::DeadlineReached)
                );
                self.delivery_failed(ready.job_id.clone(), Delivery::Pasted, failing, deadline)
                    .await;
                if uncertain {
                    Handing::Kept
                } else {
                    self.copy(copy_program, ready, deadline).await
                }
            }
        }
    }
}
