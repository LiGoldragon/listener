//! What the Nexus has its translator do, each thing an emission, and what it
//! makes of the outcome. Nothing here reads the Matrix.
use listener_emission::{
    CopyCall, Emission, Hear_Data, HeardText, Hearing_Data, Notice, NotifyCall, Outcome, PasteCall,
    ProgressPath, Sound,
};
use listener_library::{
    AudioLocation, Backend, BackendName, Configuration, CopyCallEnd, CopyExit, Delivery,
    DesktopDeadline, Failing, Failure, Handing, Hearing, NotCopied, NotPasted, PasteCallEnd,
    PasteExit, Ready, StreamingProtocol, Transcript, Try,
};
use meta_signal_listener::AnswerFlaw;
use nexus::Unobserved;
use signal_listener::{Handed, QualityWarning};
use std::time::Duration;
use tokio::{
    sync::{Mutex, watch},
    time::timeout,
};
use translator_contract::{CLASSIC_STOCK_LIMITS, Dialing, TRANSLATOR};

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
    /// How many notices are on their way there.
    notices: watch::Sender<usize>,
}
pub struct HearingWork {
    pub location: AudioLocation,
    pub backends: Vec<Backend>,
    pub configuration: Configuration,
    pub end: AudioEnd,
    pub continuity: meta_signal_listener::Continuity,
    pub hearing_rules: meta_signal_listener::HearingRules,
    pub progress_path: Option<ProgressPath>,
    pub repeat_limit: Option<meta_signal_listener::RepeatLimit>,
}

/// An answer that came, and the backend that gave it.
struct Answer {
    backend_name: BackendName,
    heard: HeardText,
}
impl Answer {
    fn blank(&self) -> bool {
        self.heard.text.0.trim().is_empty()
    }

    /// Whether it has a flaw that the settings call broken.
    fn broken(&self, flaws: &[AnswerFlaw]) -> bool {
        (self.heard.quality_warning_vector.iter()).any(|warning| {
            flaws.contains(&match warning {
                QualityWarning::EmptyPiece => AnswerFlaw::EmptyPiece,
                QualityWarning::RepeatedPhrase => AnswerFlaw::RepeatedPhrase,
            })
        })
    }

    fn settled(self, tries: Vec<Try>) -> (Hearing, Vec<QualityWarning>) {
        let hearing = if self.blank() {
            Hearing::Exhausted(tries)
        } else {
            Hearing::Transcript(Transcript {
                backend_name: self.backend_name,
                text: self.heard.text,
            })
        };
        (hearing, self.heard.quality_warning_vector)
    }
}

/// The outcome is waited for until it comes, or the translator is gone.
pub(crate) async fn emitted(emission: Emission) -> Result<Outcome, Unobserved> {
    tokio::task::spawn_blocking(move || {
        TRANSLATOR
            .with_limits(CLASSIC_STOCK_LIMITS)
            .ask::<Result<Outcome, Unobserved>>(&emission)
            .flatten()
    })
    .await
    .unwrap_or(Err(Unobserved::Unanswered))
}

impl Effects {
    /// Nothing waits for a notice but the end of the Nexus.
    pub fn notify(&self, notice: Notice, desktop_deadline: DesktopDeadline) {
        self.notices.send_modify(|notices| *notices += 1);
        let notices = self.notices.clone();
        tokio::spawn(async move {
            let _ = emitted(Emission::Notify(NotifyCall {
                notice,
                desktop_deadline,
            }))
            .await;
            notices.send_modify(|notices| *notices -= 1);
        });
    }

    /// Waits until each notice on its way has been shown, for the deadline at
    /// most.
    pub async fn notified(&self, desktop_deadline: DesktopDeadline) {
        let mut notices = self.notices.subscribe();
        let _ = timeout(
            // The configuration is validated before it enters the Matrix.
            Duration::from_secs(desktop_deadline.0.0 as u64),
            notices.wait_for(|notices| *notices == 0),
        )
        .await;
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

    /// The backends in their order, until one gives a text that is not broken;
    /// where none does, the first broken text is given, with what is wrong with
    /// it. A service that listens is given the recording as it grows; any
    /// other, once it is whole.
    pub async fn hear(
        &self,
        mut work: HearingWork,
        mut failed: impl FnMut(Try),
    ) -> (Hearing, Vec<QualityWarning>) {
        let settings = work.configuration;
        let mut tries = Vec::new();
        let mut suspect: Option<Answer> = None;
        for backend in work.backends {
            let backend_name = backend.backend_name.clone();
            let mut sound = if backend.protocol.streaming().is_some() && !*work.end.0.borrow() {
                Sound::Growing(settings.stall)
            } else {
                work.end.whole().await;
                Sound::Whole
            };
            let heard = loop {
                let heard = emitted(Emission::Hear(Hear_Data {
                    audio_location: work.location.clone(),
                    sound,
                    backend: backend.clone(),
                    term_vector: settings.term_vector.clone(),
                    continuity: work.continuity.clone(),
                    hearing_rules: work.hearing_rules.clone(),
                    progress_path_option: work.progress_path.clone(),
                    repeat_limit_option: work.repeat_limit.clone(),
                }))
                .await;
                // The disk kept the sound back for longer than the service was
                // let wait. It has not failed: it is given the whole.
                let Ok(Outcome::Hearing(Hearing_Data::Failure(Failure::StreamStalled))) = heard
                else {
                    break heard;
                };
                eprintln!(
                    "listener hearing stalled: job={} backend={}; it hears the whole recording",
                    work.location.job_id.0, backend_name.0
                );
                work.end.whole().await;
                sound = Sound::Whole;
            };
            let failing = match heard {
                Ok(Outcome::Hearing(Hearing_Data::HeardText(heard))) => {
                    let answer = Answer {
                        backend_name,
                        heard,
                    };
                    if !answer.broken(&work.hearing_rules.broken_answer.0) {
                        work.end.whole().await;
                        return answer.settled(tries);
                    }
                    eprintln!(
                        "listener broken answer: job={} backend={} flaws={:?}",
                        work.location.job_id.0,
                        answer.backend_name.0,
                        answer.heard.quality_warning_vector
                    );
                    if (suspect.as_ref()).is_none_or(|first| first.blank() && !answer.blank()) {
                        suspect = Some(answer);
                    }
                    continue;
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
        match suspect {
            Some(answer) => answer.settled(tries),
            None => (Hearing::Exhausted(tries), Vec::new()),
        }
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
