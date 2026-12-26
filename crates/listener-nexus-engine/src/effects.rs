//! What the Nexus has its translator do, each thing an emission, and what it
//! makes of the outcome. Nothing here reads the Matrix.
use listener_emission::{
    Copy_Data, Copying_Data, Emission, Hear_Data, Hearing_Data, Notice, Notify_Data,
    Notifying_Data, Outcome, Paste_Data, Pasting_Data, Sound,
};
use listener_library::{
    AudioLocation, Backend, Configuration, Delivery, DesktopDeadline, Failing, Handing, Hearing,
    Ready, StreamingProtocol, Transcript, Try,
};
use nexus_serving::{EmissionLane, Emitting, Unobserved};
use signal_listener::Handed;
use std::{sync::Arc, time::Duration};
use tokio::sync::{Mutex, watch};

/// Whether a recording has ended, and its file is whole.
pub struct AudioEnd(pub watch::Receiver<bool>);
impl AudioEnd {
    async fn whole(&mut self) {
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
    pub location: AudioLocation,
    pub backends: Vec<Backend>,
    pub configuration: Configuration,
    pub end: AudioEnd,
}

/// Why what was asked for did not come.
trait Explaining {
    fn failing(self) -> Failing;
}
impl Explaining for Result<Outcome, Unobserved> {
    fn failing(self) -> Failing {
        match self {
            Ok(
                Outcome::Hearing(Hearing_Data::Failure(failure))
                | Outcome::Pasting(Pasting_Data::Failure(failure))
                | Outcome::Copying(Copying_Data::Failure(failure))
                | Outcome::Notifying(Notifying_Data::Failure(failure)),
            ) => Failing::Failure(failure),
            Ok(_) => Failing::Unobserved(Unobserved::Unanswered),
            Err(unobserved) => Failing::Unobserved(unobserved),
        }
    }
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

    /// The backends in their order, until one gives a text. A service that
    /// listens is given the recording as it grows; any other, once it is whole.
    pub async fn hear(self: &Arc<Self>, mut work: HearingWork) -> Hearing {
        let settings = work.configuration;
        let mut tries = Vec::new();
        for backend in work.backends {
            let backend_name = backend.backend_name.clone();
            let sound = if backend.protocol.streaming().is_some() && !*work.end.0.borrow() {
                Sound::Growing(settings.stall)
            } else {
                work.end.whole().await;
                Sound::Whole
            };
            let outcome = self
                .emitted(Emission::Hear(Hear_Data {
                    program: settings.secret_program.0.clone(),
                    audio_location: work.location.clone(),
                    sound,
                    backend,
                    term_vector: settings.term_vector.clone(),
                }))
                .await;
            if let Ok(Outcome::Hearing(Hearing_Data::Text(text))) = outcome {
                work.end.whole().await;
                return Hearing::Transcript(Transcript { backend_name, text });
            }
            let attempt = Try {
                backend_name,
                failing: outcome.failing(),
            };
            self.notify(Notice::Try(attempt.clone()), settings.desktop_deadline);
            tries.push(attempt);
        }
        work.end.whole().await;
        self.notify(Notice::Exhausted, settings.desktop_deadline);
        Hearing::Exhausted(tries)
    }

    /// The text handed once: pasted, copied or only kept.
    pub async fn hand(self: &Arc<Self>, ready: Ready, settings: Configuration) -> Handed {
        let _exclusive = self.desktop.lock().await;
        let desktop_deadline = settings.desktop_deadline;
        let text = ready.text.clone();
        let handing = match ready.delivery {
            Delivery::Kept => Handing::Kept,
            Delivery::Copied => {
                let copy = Emission::Copy(Copy_Data {
                    program: settings.copy_program.0,
                    text,
                    desktop_deadline,
                });
                match self.emitted(copy).await {
                    Ok(Outcome::Copying(Copying_Data::Copied)) => {
                        self.notify(Notice::Copied, desktop_deadline);
                        Handing::Copied
                    }
                    outcome => {
                        let failing = outcome.failing();
                        self.notify(Notice::CopyFailed(failing.clone()), desktop_deadline);
                        Handing::Failing(failing)
                    }
                }
            }
            Delivery::Pasted => {
                let paste = Emission::Paste(Paste_Data {
                    program: settings.paste_program.0,
                    text,
                    desktop_deadline,
                });
                match self.emitted(paste).await {
                    Ok(Outcome::Pasting(Pasting_Data::Pasted)) => Handing::Pasted,
                    outcome => {
                        let failing = outcome.failing();
                        self.notify(Notice::PasteFailed(failing.clone()), desktop_deadline);
                        Handing::Failing(failing)
                    }
                }
            }
        };
        Handed {
            text: ready.text,
            handing,
        }
    }
}
