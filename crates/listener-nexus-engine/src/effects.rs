//! What the Nexus has its translator do, each thing an emission, and what it
//! makes of the outcome. Nothing here reads the Matrix.
use listener_emission::{
    Copy_Data, Copying_Data, Emission, First, Hear_Data, Hearing_Data, Live_Data, Notice,
    Notify_Data, Outcome, Paste_Data, Pasting_Data, SamplePosition, SegmentResult, Sound,
};
use listener_library::{
    AudioLocation, CopyProgram, Delivery, DesktopDeadline, Failing, Handing, Heard_Data, Hearing,
    LiveFormat, Program, StreamingProtocol, Text, Transcript, Try,
};
use listener_memory::operations::{Deliverable_Data, Trial_Data};
use nexus_serving::{EmissionLane, Emitting, Unobserved};
use std::{sync::Arc, time::Duration};
use tokio::sync::{Mutex, watch};

pub struct AudioEnd(pub watch::Receiver<bool>);
impl AudioEnd {
    pub async fn whole(&mut self) {
        let _ = self.0.wait_for(|whole| *whole).await;
    }
}

pub struct Effects {
    pub emission: Arc<EmissionLane>,
    pub frame_capacity: usize,
    /// The admission's deadline, for each frame the lane writes or reads. The
    /// outcome is waited for until it comes or the translator's end closes.
    pub frame_deadline: Duration,
    /// One text at a time is given to the desktop.
    pub desktop: Mutex<()>,
}
pub struct HearingWork {
    pub program: Program,
    pub location: AudioLocation,
    pub trial: Trial_Data,
    pub format: LiveFormat,
    pub end: AudioEnd,
    pub desktop_deadline: DesktopDeadline,
}

impl Effects {
    async fn emitted(&self, emission: Emission) -> Result<Outcome, Unobserved> {
        let lane = Arc::clone(&self.emission);
        let (deadline, capacity) = (self.frame_deadline, self.frame_capacity);
        // The lane blocks until the translator answers.
        tokio::task::spawn_blocking(move || {
            lane.emit::<Emission, Outcome>(&emission, deadline, capacity)
        })
        .await
        .unwrap_or(Err(Unobserved::Unanswered))
    }

    /// Nothing waits for a notice.
    pub fn notify(self: &Arc<Self>, notice: Notice, desktop_deadline: DesktopDeadline) {
        let effects = Arc::clone(self);
        tokio::spawn(async move {
            let _ = effects
                .emitted(Emission::Notify(Notify_Data {
                    notice,
                    desktop_deadline,
                }))
                .await;
        });
    }

    /// The backends in their order: each hears what those before it left
    /// unheard, until nothing is left.
    pub async fn hear(self: &Arc<Self>, mut job: HearingWork) -> Hearing {
        let mut tries = Vec::new();
        let mut segments = vec![SegmentResult::Remaining(SamplePosition {
            sample_rate: job.format.sample_rate,
            first: First(0),
        })];
        for backend in std::mem::take(&mut job.trial.backend_vector) {
            let backend_name = backend.backend_name.clone();
            let sound = match &job.trial.live_location_option {
                Some(location) if backend.protocol.streaming().is_some() => {
                    Sound::Live(Live_Data {
                        live_location: location.clone(),
                        live_format: job.format.clone(),
                        stall: job.trial.stall,
                    })
                }
                // A recording is kept whole once it has ended.
                _ => {
                    job.end.whole().await;
                    Sound::AudioLocation(job.location.clone())
                }
            };
            let outcome = self
                .emitted(Emission::Hear(Hear_Data {
                    program: job.program.clone(),
                    sound,
                    backend,
                    term_vector: job.trial.term_vector.clone(),
                    segmenting: job.trial.segmenting.clone(),
                    reopenings: job.trial.reopenings,
                    segment_result_vector: segments.clone(),
                }))
                .await;
            let failing = match outcome {
                Ok(Outcome::Hearing(Hearing_Data::Heard(heard))) => {
                    job.end.whole().await;
                    return Hearing::Heard(Heard_Data {
                        transcript: Transcript {
                            backend_name,
                            provider_id_option: heard.provider_id_option,
                            text: heard.text,
                        },
                        try_vector: tries,
                    });
                }
                Ok(Outcome::Hearing(Hearing_Data::Incomplete(incomplete))) => {
                    segments = incomplete.segment_result_vector;
                    Failing::Failure(incomplete.failure)
                }
                Ok(Outcome::Hearing(Hearing_Data::Failure(failure))) => Failing::Failure(failure),
                Ok(_) => Failing::Unobserved(Unobserved::Unanswered),
                Err(unobserved) => Failing::Unobserved(unobserved),
            };
            let attempt = Try {
                backend_name,
                failing,
            };
            self.notify(Notice::Try(attempt.clone()), job.desktop_deadline);
            tries.push(attempt);
        }
        job.end.whole().await;
        self.notify(Notice::Exhausted, job.desktop_deadline);
        Hearing::Exhausted(tries)
    }

    /// The text handed once: pasted, copied or only kept. One not pasted is
    /// copied, unless it may have been pasted after all.
    pub async fn hand(self: &Arc<Self>, work: Deliverable_Data) -> Handing {
        let _exclusive = self.desktop.lock().await;
        let deadline = work.desktop_deadline;
        match work.ready.delivery {
            Delivery::Kept => Handing::Kept,
            Delivery::Copied => {
                self.copy(work.ready.text, work.copy_program, deadline)
                    .await
            }
            Delivery::Pasted => {
                let outcome = self
                    .emitted(Emission::Paste(Paste_Data {
                        program: work.paste_program.0,
                        text: work.ready.text.clone(),
                        desktop_deadline: deadline,
                    }))
                    .await;
                let failing = match outcome {
                    Ok(Outcome::Pasting(Pasting_Data::Pasted)) => return Handing::Pasted,
                    Ok(Outcome::Pasting(Pasting_Data::Failure(failure))) => {
                        Failing::Failure(failure)
                    }
                    Ok(_) => Failing::Unobserved(Unobserved::Unanswered),
                    Err(unobserved) => Failing::Unobserved(unobserved),
                };
                let uncertain = failing == Failing::Unobserved(Unobserved::Unanswered);
                self.notify(Notice::PasteFailed(failing), deadline);
                if uncertain {
                    Handing::Kept
                } else {
                    self.copy(work.ready.text, work.copy_program, deadline)
                        .await
                }
            }
        }
    }

    async fn copy(
        self: &Arc<Self>,
        text: Text,
        program: CopyProgram,
        deadline: DesktopDeadline,
    ) -> Handing {
        let outcome = self
            .emitted(Emission::Copy(Copy_Data {
                program: program.0,
                text,
                desktop_deadline: deadline,
            }))
            .await;
        let (handing, notice) = match outcome {
            Ok(Outcome::Copying(Copying_Data::Copied)) => (Handing::Copied, Notice::Copied),
            Ok(Outcome::Copying(Copying_Data::Failure(failure))) => {
                (Handing::Kept, Notice::CopyFailed(Failing::Failure(failure)))
            }
            Ok(_) => (
                Handing::Kept,
                Notice::CopyFailed(Failing::Unobserved(Unobserved::Unanswered)),
            ),
            Err(unobserved) => (
                Handing::Kept,
                Notice::CopyFailed(Failing::Unobserved(unobserved)),
            ),
        };
        self.notify(notice, deadline);
        handing
    }
}
