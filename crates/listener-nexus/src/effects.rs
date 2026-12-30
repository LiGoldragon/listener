//! What the Nexus has its translator do, each thing an emission, and what it
//! makes of the outcome. Nothing here reads the Matrix.
use listener_emission::{
    CopyCall, Emission, Hear_Data, Hearing_Data, Notice, NotifyCall, Outcome, PasteCall,
    ProgressPath, Sound,
};
use listener_library::{
    AudioLocation, Backend, Configuration, CopyCallEnd, CopyExit, Delivery, DesktopDeadline,
    Failing, Handing, Hearing, NotCopied, NotPasted, PasteCallEnd, PasteExit, Ready,
    StreamingProtocol, Transcript, Try,
};
use nexus::Unobserved;
use signal_listener::{Handed, QualityWarning};
use tokio::sync::{Mutex, watch};
use translator_contract::{Dialing, TRANSLATOR};

/// Whether a recording has ended, and its file is whole.
pub struct AudioEnd(pub watch::Receiver<bool>);
impl AudioEnd {
    async fn whole(&mut self) {
        let _ = self.0.wait_for(|whole| *whole).await;
    }
}

#[derive(Default)]
pub struct Effects {
    /// One text at a time is given to the desktop.
    desktop: Mutex<()>,
}
pub struct HearingWork {
    pub location: AudioLocation,
    pub backends: Vec<Backend>,
    pub configuration: Configuration,
    pub end: AudioEnd,
    pub continuity: meta_signal_listener::Continuity,
    pub progress_path: Option<ProgressPath>,
    pub repeat_limit: Option<meta_signal_listener::RepeatLimit>,
}

/// The outcome is waited for until it comes, or the translator is gone.
pub(crate) async fn emitted(emission: Emission) -> Result<Outcome, Unobserved> {
    tokio::task::spawn_blocking(move || {
        TRANSLATOR
            .ask::<Result<Outcome, Unobserved>>(&emission)
            .flatten()
    })
    .await
    .unwrap_or(Err(Unobserved::Unanswered))
}

impl Effects {
    /// Nothing waits for a notice.
    pub fn notify(&self, notice: Notice, desktop_deadline: DesktopDeadline) {
        tokio::spawn(emitted(Emission::Notify(NotifyCall {
            notice,
            desktop_deadline,
        })));
    }

    /// A suspect text is labelled before it is handed.
    pub async fn warn(&self, warnings: &[QualityWarning], desktop_deadline: DesktopDeadline) {
        for warning in warnings {
            let _ = emitted(Emission::Notify(NotifyCall {
                notice: Notice::QualityWarning(warning.clone()),
                desktop_deadline,
            }))
            .await;
        }
    }

    /// The backends in their order, until one gives a text. A service that
    /// listens is given the recording as it grows; any other, once it is whole.
    pub async fn hear(
        &self,
        mut work: HearingWork,
        mut failed: impl FnMut(Try),
    ) -> (Hearing, Vec<QualityWarning>) {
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
            let heard = emitted(Emission::Hear(Hear_Data {
                audio_location: work.location.clone(),
                sound,
                backend,
                term_vector: settings.term_vector.clone(),
                continuity: work.continuity.clone(),
                progress_path_option: work.progress_path.clone(),
                repeat_limit_option: work.repeat_limit.clone(),
            }))
            .await;
            let failing = match heard {
                Ok(Outcome::Hearing(Hearing_Data::HeardText(heard))) => {
                    work.end.whole().await;
                    let hearing = if heard.text.0.trim().is_empty() {
                        Hearing::Exhausted(tries)
                    } else {
                        Hearing::Transcript(Transcript {
                            backend_name,
                            text: heard.text,
                        })
                    };
                    return (hearing, heard.quality_warning_vector);
                }
                Ok(Outcome::Hearing(Hearing_Data::Failure(failure))) => Failing::Failure(failure),
                Ok(_) => Failing::Unobserved(Unobserved::Unanswered),
                Err(unobserved) => Failing::Unobserved(unobserved),
            };
            let attempt = Try {
                backend_name,
                failing,
            };
            failed(attempt.clone());
            self.notify(Notice::Try(attempt.clone()), settings.desktop_deadline);
            tries.push(attempt);
        }
        work.end.whole().await;
        (Hearing::Exhausted(tries), Vec::new())
    }

    /// The text handed once: pasted, copied or only kept.
    pub async fn hand(&self, ready: Ready, settings: Configuration) -> Handed {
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
                let end = match emitted(copy).await {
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
                let end = match emitted(paste).await {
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
