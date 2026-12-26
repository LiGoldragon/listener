//! What one backend hears of a recording: its text, or why there is none.
use crate::{
    Hear_Data,
    desktop::{Giving, Succeeding},
    emitting::{Bounding, Driving},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use listener_library::{Detail, Failure, Protocol, Term, Text};
use listener_place::{AudioLocating, random_bytes};
use serde_json::Value;
use std::{fmt::Display, io::Write, net::IpAddr};
use translator_contract::{Argument, StandardInput};
use ureq::{Agent, http::Uri};

impl Hear_Data {
    pub fn hear(&self) -> Result<Text, Failure> {
        let key = self.key()?;
        let text = match &self.backend.protocol {
            Protocol::OpenAiRealtimeTranscription(streaming) => {
                self.listened(streaming, &key).driven()?
            }
            Protocol::OpenAiTranscription => self.answered(&key)?,
        };
        if text.0.trim().is_empty() {
            return Err(Failure::NothingHeard);
        }
        Ok(text)
    }

    /// The backend's key: what the secret program prints for its entry.
    fn key(&self) -> Result<String, Failure> {
        let entry = Argument(self.backend.secret_entry.0.clone());
        let returned = self
            .program
            .run(vec![entry], StandardInput::Null, self.backend.timeout.0)
            .map_err(|unobserved| Failure::KeyUnsupplied(Detail(format!("{unobserved:?}"))))?;
        let key = returned.standard_output.0.trim_end_matches(['\n', '\r']);
        if !returned.succeeded() || key.is_empty() {
            return Err(Failure::KeyUnsupplied(Detail(returned.standard_error.0)));
        }
        Ok(key.to_owned())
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
        let boundary = URL_SAFE_NO_PAD.encode(random_bytes::<24>().map_err(unconnected)?);
        let mut body = Vec::new();
        for (name, value) in [
            ("model", self.backend.model_name.0.as_str()),
            ("language", self.backend.language.0.as_str()),
            ("prompt", self.prompt().as_str()),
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

    /// The instruction, and the terms the file service has no other place for.
    fn prompt(&self) -> String {
        let terms: Vec<_> = (self.term_vector.iter())
            .map(|Term(term)| term.as_str())
            .collect();
        match terms[..] {
            [] => self.backend.instruction.0.clone(),
            _ => format!(
                "{}\nTerms: {}",
                self.backend.instruction.0,
                terms.join(", ")
            ),
        }
    }
}

/// The message in what a service said, or all that it said.
pub fn refusal(said: &str) -> Detail {
    let message = serde_json::from_str::<Value>(said)
        .ok()
        .and_then(|value| Some(value.pointer("/error/message")?.as_str()?.to_owned()));
    Detail(message.unwrap_or_else(|| said.to_owned()))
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
