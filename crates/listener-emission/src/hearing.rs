//! What one backend hears of a recording: its text, or why there is none.
use crate::{
    Hear_Data, HeardText, Programs,
    desktop::Timing,
    emitting::{Bounding, Driving},
};
use listener_library::{
    Backend, Detail, FailedTool, Failure, KeyUnsupplied, Milliseconds, Protocol, Text,
};
use listener_recording::AudioLocating;
use serde_json::Value;
use signal_listener::{CompletedPieces, QualityWarning, RetryPhase, RetryProgress, Transferred};
use std::{fmt::Display, io::Write, net::IpAddr};
use translator::Calling;
use translator_contract::{Ending, ExitCode, PROGRAMS, ProcessCallEnd, ProcessCallable, Resting};
use ureq::{Agent, http::Uri};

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
        self.progress(RetryPhase::Preparing);
        let key = KeyCall(&self.backend)
            .run()
            .map_err(Failure::KeyUnsupplied)?;
        let mut heard = match &self.backend.protocol {
            Protocol::OpenAiRealtimeTranscription(streaming) => {
                self.listened(streaming, &key).driven()?
            }
            Protocol::OpenAiTranscription => {
                self.progress(RetryPhase::WaitingForText);
                HeardText {
                    text: self.answered(&key)?,
                    quality_warning_vector: Vec::new(),
                }
            }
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

    fn progress(&self, phase: RetryPhase) {
        if let Some(path) = &self.progress_path_option {
            let _ = path.publish(&RetryProgress {
                backend_name_option: Some(self.backend.backend_name.clone()),
                retry_phase: phase,
                transferred: Transferred(Milliseconds(0)),
                completed_pieces: CompletedPieces(0),
            });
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

    /// The whole recording sent as the file it is kept in, and its text
    /// answered, within the backend's time.
    fn answered(&self, key: &str) -> Result<Text, Failure> {
        self.address("https", "http")?;
        let endpoint = format!(
            "{}/v1/audio/transcriptions",
            self.backend.service_address.0.trim_end_matches('/')
        );
        let audio = std::fs::read(self.audio_location.audio_path())
            .map_err(|_| Failure::AudioUnreadable)?;
        let boundary = &self.audio_location.job_id.0;
        let mut body = Vec::new();
        for (name, value) in [
            ("model", self.backend.model_name.0.as_str()),
            ("language", self.backend.language.0.as_str()),
            ("prompt", self.backend.instruction.0.as_str()),
            ("response_format", "json"),
        ] {
            if !value.is_empty() {
                write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                    .map_err(unconnected)?;
            }
        }
        write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"recording.ogg\"\r\nContent-Type: audio/ogg\r\n\r\n")
            .map_err(unconnected)?;
        body.extend(audio);
        write!(body, "\r\n--{boundary}--\r\n").map_err(unconnected)?;
        let agent = Agent::new_with_config(
            Agent::config_builder()
                .timeout_global(Some(self.backend.timeout.0.bound()))
                .max_redirects(0)
                .http_status_as_error(false)
                .proxy(None)
                .build(),
        );
        let mut response = agent
            .post(endpoint)
            .header("authorization", format!("Bearer {key}"))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .send(body.as_slice())
            .map_err(unanswered)?;
        let said = response.body_mut().read_to_string().map_err(unanswered)?;
        if !response.status().is_success() {
            let Detail(refusal) = refusal(&said);
            return Err(Failure::Service(Detail(format!(
                "{}: {refusal}",
                response.status()
            ))));
        }
        serde_json::from_str::<Value>(&said)
            .ok()
            .and_then(|answer| Some(Text(answer["text"].as_str()?.to_owned())))
            .ok_or(Failure::ResponseMalformed)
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

fn unanswered(error: ureq::Error) -> Failure {
    match error {
        ureq::Error::Timeout(_) => Failure::DeadlineReached,
        error => unconnected(error),
    }
}
