//! What one backend hears of a recording: its text, or why there is none.
use crate::{Hear_Data, HeardText, Programs, desktop::Timing, emitting::Driving};
use listener_library::{
    Backend, Detail, FailedTool, Failure, KeyUnsupplied, Milliseconds, Protocol,
};
use serde_json::Value;
use signal_listener::{CompletedPieces, QualityWarning, RetryPhase, RetryProgress, Transferred};
use std::{fmt::Display, net::IpAddr};
use translator::Calling;
use translator_contract::{Ending, ExitCode, PROGRAMS, ProcessCallEnd, ProcessCallable, Resting};
use ureq::http::Uri;

/// The key of a backend: what the key program prints for its entry.
struct KeyCall<'hearing>(&'hearing Backend);
impl ProcessCallable for KeyCall<'_> {
    type End = Result<String, KeyUnsupplied>;

    fn run(&self) -> Self::End {
        let programs = PROGRAMS.read::<Programs>().ok();
        let Some(program) = programs.and_then(|programs| programs.key.0) else {
            return Err(KeyUnsupplied::Untuned);
        };
        let entry = self.0.secret_entry.0.clone();
        let returned = match program.call(&[entry], "", self.0.timeout.0.timeout()) {
            ProcessCallEnd::Unstarted(unstarted) => {
                return Err(KeyUnsupplied::Unstarted(unstarted));
            }
            ProcessCallEnd::Stopped(stopped) => return Err(KeyUnsupplied::Stopped(stopped)),
            ProcessCallEnd::ProcessReturn(returned) => returned,
        };
        match returned.ending {
            Ending::ProcessSignal(signal) => Err(KeyUnsupplied::ProcessSignal(signal)),
            Ending::ExitCode(ExitCode(0)) => {
                match returned.standard_output.0.trim_end_matches(['\n', '\r']) {
                    "" => Err(KeyUnsupplied::NoKey),
                    key => Ok(key.to_owned()),
                }
            }
            Ending::ExitCode(exit_code) => Err(KeyUnsupplied::FailedTool(FailedTool {
                exit_code,
                standard_error: returned.standard_error,
            })),
        }
    }
}

impl Hear_Data {
    pub fn hear(&self) -> Result<HeardText, Failure> {
        self.progress(RetryProgress {
            backend_name_option: Some(self.backend.backend_name.clone()),
            retry_phase: RetryPhase::Preparing,
            transferred: Transferred(Milliseconds(0)),
            completed_pieces: CompletedPieces(0),
        });
        let key = KeyCall(&self.backend)
            .run()
            .map_err(Failure::KeyUnsupplied)?;
        let mut heard = match &self.backend.protocol {
            Protocol::OpenAiRealtimeTranscription(streaming) => {
                self.listened(streaming, &key).driven()?
            }
            Protocol::OpenAiTranscription => self.answered(&key)?,
        };
        if heard.text.0.trim().is_empty() {
            return if heard.quality_warning_vector.is_empty() {
                Err(Failure::NothingHeard)
            } else {
                Ok(heard)
            };
        }
        let limit = match &self.repeat_limit_option {
            Some(limit) => limit.clone(),
            None => {
                crate::Words::of_place()
                    .map_err(|error| Failure::RuntimeUnbuilt(Detail(error.to_string())))?
                    .repeat_limit
            }
        };
        if crate::quality::repeated_phrase(&heard.text.0, &limit) {
            heard
                .quality_warning_vector
                .push(QualityWarning::RepeatedPhrase);
        }
        Ok(heard)
    }

    pub fn progress(&self, progress: RetryProgress) {
        if let Some(path) = &self.progress_path_option {
            let _ = path.publish(&progress);
        }
    }

    /// The backend's address. The key is sent in the clear to this machine alone.
    pub fn address(&self, secure: &str, plain: &str) -> Result<Uri, Failure> {
        let address: Uri =
            (self.backend.service_address.0.parse()).map_err(|_| Failure::AddressRefused)?;
        let here = address.host().is_some_and(|host| {
            (host.trim_matches(['[', ']']).parse::<IpAddr>()).is_ok_and(|host| host.is_loopback())
        });
        match address.scheme_str() {
            Some(scheme) if scheme == secure || (here && scheme == plain) => Ok(address),
            _ => Err(Failure::AddressRefused),
        }
    }
}

/// The service's own message, in what it said.
pub fn refusal(said: &str) -> Detail {
    let message = serde_json::from_str::<Value>(said)
        .ok()
        .and_then(|value| Some(value.pointer("/error/message")?.as_str()?.to_owned()));
    Detail(message.unwrap_or_default())
}

/// What the system or the network said.
pub fn unconnected(error: impl Display) -> Failure {
    Failure::Network(Detail(error.to_string()))
}
