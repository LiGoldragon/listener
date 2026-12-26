//! What the Nexus has its translator do, each thing an emission, and what it
//! makes of the outcome. Nothing here reads the Matrix.
use listener_emission::{
    CopyCall, Emission, Hear_Data, Hearing_Data, Notice, NotifyCall, Outcome, PasteCall, Sound,
};
use listener_library::{
    AudioLocation, Backend, Configuration, CopyCallEnd, CopyExit, Delivery, DesktopDeadline,
    Failing, Handing, Hearing, NotCopied, NotPasted, PasteCallEnd, PasteExit, Ready,
    StreamingProtocol, Transcript, Try,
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
                .emitted(Emission::Notify(NotifyCall {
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
            let heard = self
                .emitted(Emission::Hear(Hear_Data {
                    audio_location: work.location.clone(),
                    sound,
                    backend,
                    term_vector: settings.term_vector.clone(),
                }))
                .await;
            let failing = match heard {
                Ok(Outcome::Hearing(Hearing_Data::Text(text))) => {
                    work.end.whole().await;
                    return Hearing::Transcript(Transcript { backend_name, text });
                }
                Ok(Outcome::Hearing(Hearing_Data::Failure(failure))) => Failing::Failure(failure),
                Ok(_) => Failing::Unobserved(Unobserved::Unanswered),
                Err(unobserved) => Failing::Unobserved(unobserved),
            };
            let attempt = Try {
                backend_name,
                failing,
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
                let copy = Emission::Copy(CopyCall {
                    text,
                    desktop_deadline,
                });
                let end = match self.emitted(copy).await {
                    Ok(Outcome::Copying(end)) => Ok(end),
                    Ok(_) => Err(Unobserved::Unanswered),
                    Err(unobserved) => Err(unobserved),
                };
                match end {
                    Ok(CopyCallEnd::CopyExit(CopyExit::Copied)) => {
                        self.notify(Notice::Copied, desktop_deadline);
                        Handing::Copied
                    }
                    end => {
                        let cause = end.map_or_else(NotCopied::Unobserved, NotCopied::CopyCallEnd);
                        self.notify(Notice::NotCopied(cause.clone()), desktop_deadline);
                        Handing::NotCopied(cause)
                    }
                }
            }
            Delivery::Pasted => {
                let paste = Emission::Paste(PasteCall {
                    text,
                    desktop_deadline,
                });
                let end = match self.emitted(paste).await {
                    Ok(Outcome::Pasting(end)) => Ok(end),
                    Ok(_) => Err(Unobserved::Unanswered),
                    Err(unobserved) => Err(unobserved),
                };
                match end {
                    Ok(PasteCallEnd::PasteExit(PasteExit::Delivered)) => Handing::Pasted,
                    end => {
                        let cause = end.map_or_else(NotPasted::Unobserved, NotPasted::PasteCallEnd);
                        self.notify(Notice::NotPasted(cause.clone()), desktop_deadline);
                        Handing::NotPasted(cause)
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
