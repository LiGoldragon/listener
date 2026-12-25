//! What one backend hears of a recording: each piece not heard yet, and the
//! pieces joined once every one is.
use crate::{
    Hear_Data, Hearing_Data as Hearing, Hearing_Data_Heard_Data as Heard, Incomplete,
    SamplePosition, SampleSpan, SegmentResult, Sound,
    desktop::{Giving, Succeeding},
    emitting::{Bounding, Driving},
    excerpt,
    live::{self, Cadence},
    opus,
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use listener_library::{
    Backend, Channels, Failure, LiveFormat, Protocol, ProviderId, Streaming, Term, Text,
};
use listener_place::{AudioLocating, LiveLocating, random_bytes};
use serde_json::{Value, json};
use std::{io::Write, net::IpAddr};
use tokio::time::timeout;
use translator_contract::{Argument, StandardInput};
use ureq::{
    Agent,
    http::{Response, Uri},
};

/// How a backend hears: in a session it listens on, or in one exchange a piece.
enum Service<'a> {
    Session(live::Service<'a>),
    Exchange(Exchange<'a>),
}

impl Hear_Data {
    pub fn hear(&self) -> Result<Hearing, Failure> {
        let key = self.key()?;
        let exchange = |protocol| {
            Service::Exchange(Exchange {
                protocol,
                backend: &self.backend,
                key: &key,
                prompt: prompt(&self.backend, &self.term_vector),
            })
        };
        let service = match &self.backend.protocol {
            Protocol::OpenAiRealtimeTranscription(streaming) => Service::Session(live::Service {
                backend: &self.backend,
                streaming,
                terms: &self.term_vector,
                reopenings: usize::try_from(self.reopenings.0).unwrap_or_default(),
                key: &key,
            }),
            Protocol::OpenAiTranscription => exchange(BatchProtocol::OpenAi),
            Protocol::Gemini => exchange(BatchProtocol::Gemini),
        };
        match (&self.sound, &service) {
            (Sound::Live(sound), Service::Session(session)) => live::Withdrawal::new(
                sound.live_location.pcm_path(),
                sound.live_location.job_id.clone(),
                session.streaming.cadence()?,
            )
            .guarding(self.pieces(&service))
            .driven(),
            _ => self.pieces(&service).driven(),
        }
    }

    /// The backend's key: what the secret program prints for its entry.
    fn key(&self) -> Result<String, Failure> {
        let entry = Argument(self.backend.secret_entry.0.clone());
        let returned = self
            .program
            .run(vec![entry], StandardInput::Null, self.backend.timeout.0)
            .map_err(|_| Failure::KeyUnsupplied)?;
        let key = returned.standard_output.0.trim_end_matches(['\n', '\r']);
        if !returned.succeeded() || key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(Failure::KeyUnsupplied);
        }
        Ok(key.to_owned())
    }

    /// Every piece is heard, whatever became of the one before it; the first
    /// failure is the one told.
    async fn pieces(&self, service: &Service<'_>) -> Result<Hearing, Failure> {
        let mut segments = Vec::new();
        let mut failed = None;
        let mut provider_id = None;
        for segment in &self.segment_result_vector {
            match self.piece(service, segment).await {
                Ok(Hearing::Heard(heard)) => {
                    provider_id = heard.provider_id_option;
                    // Nothing was left to hear there, and nothing is joined.
                    if !heard.text.0.is_empty() {
                        segments.push(SegmentResult::Text(heard.text));
                    }
                }
                Ok(Hearing::Incomplete(incomplete)) => {
                    segments.extend(incomplete.segment_result_vector);
                    failed = failed.or(Some(incomplete.failure));
                }
                Ok(Hearing::Failure(failure)) | Err(failure) => {
                    segments.push(segment.clone());
                    failed = failed.or(Some(failure));
                }
            }
        }
        if let Some(failure) = failed {
            return Ok(Hearing::Incomplete(Incomplete {
                failure,
                segment_result_vector: segments,
            }));
        }
        let texts = segments
            .iter()
            .filter_map(|segment| match segment {
                SegmentResult::Text(text) => Some(text.0.as_str()),
                SegmentResult::Missing(_) | SegmentResult::Remaining(_) => None,
            })
            .collect::<Vec<_>>();
        let text = texts.join(&self.segmenting.joiner.0.0);
        if text.trim().is_empty() {
            return Err(Failure::NothingHeard);
        }
        Ok(Hearing::Heard(Heard {
            text: Text(text),
            provider_id_option: provider_id.filter(|_| texts.len() == 1),
        }))
    }

    /// The rest of a recording that runs is heard for as long as it runs; any
    /// other piece within the backend's time.
    async fn piece(
        &self,
        service: &Service<'_>,
        segment: &SegmentResult,
    ) -> Result<Hearing, Failure> {
        let limit = self.backend.timeout.0.bound();
        match (segment, &self.sound) {
            (SegmentResult::Text(text), _) => Ok(Hearing::Heard(Heard {
                text: text.clone(),
                provider_id_option: None,
            })),
            (SegmentResult::Missing(span), _) => timeout(limit, self.span(service, span))
                .await
                .unwrap_or(Err(Failure::DeadlineReached)),
            (SegmentResult::Remaining(position), Sound::Live(_)) => {
                self.rest(service, position).await
            }
            (SegmentResult::Remaining(position), Sound::AudioLocation(_)) => {
                timeout(limit, self.rest(service, position))
                    .await
                    .unwrap_or(Err(Failure::DeadlineReached))
            }
        }
    }

    /// One span the backend before this one left unheard.
    async fn span(&self, service: &Service<'_>, span: &SampleSpan) -> Result<Hearing, Failure> {
        let rate = match service {
            Service::Session(session) => session.streaming.sample_rate,
            Service::Exchange(_) => span.sample_rate,
        };
        let samples = excerpt::pcm16(&self.sound, span, rate)
            .await
            .map_err(|()| Failure::AudioUnreadable)?;
        match service {
            Service::Session(session) => session.span(samples).await,
            Service::Exchange(exchange) => {
                let wave = excerpt::wave(&samples, rate).map_err(|()| Failure::AudioUnreadable)?;
                exchange.exchange(&wave, Media::Wave)
            }
        }
        .map(Hearing::Heard)
    }

    /// The recording from the position to its end.
    async fn rest(
        &self,
        service: &Service<'_>,
        position: &SamplePosition,
    ) -> Result<Hearing, Failure> {
        match (&self.sound, service) {
            (Sound::Live(sound), Service::Session(session)) => {
                let source = live::Source::Growing {
                    pcm: sound.live_location.pcm_path(),
                    end: sound.live_location.end_path(),
                    read_bytes: live_read_bytes(&sound.live_format, session.streaming)
                        .ok_or(Failure::LiveAudioUnreadable)?,
                    format: sound.live_format.clone(),
                    stall: sound.stall.0.bound(),
                };
                session.rest(source, &self.segmenting, position).await
            }
            (Sound::Live(_), Service::Exchange(_)) => Err(Failure::LiveUnsupported),
            (Sound::AudioLocation(location), Service::Session(session)) => {
                let replay = opus::open(location.audio_path())
                    .await
                    .map_err(|()| Failure::AudioUnreadable)?;
                session
                    .rest(live::Source::Replay(replay), &self.segmenting, position)
                    .await
            }
            // The whole recording is sent as the file it is kept in.
            (Sound::AudioLocation(location), Service::Exchange(exchange))
                if position.first.0 == 0 =>
            {
                let audio = tokio::fs::read(location.audio_path())
                    .await
                    .map_err(|_| Failure::AudioUnreadable)?;
                exchange.exchange(&audio, Media::Ogg).map(Hearing::Heard)
            }
            (Sound::AudioLocation(location), Service::Exchange(exchange)) => {
                match excerpt::remaining_wave(location.audio_path(), position)
                    .await
                    .map_err(|()| Failure::AudioUnreadable)?
                {
                    Some(wave) => exchange.exchange(&wave, Media::Wave).map(Hearing::Heard),
                    None => Ok(Hearing::Heard(Heard {
                        text: Text(String::new()),
                        provider_id_option: None,
                    })),
                }
            }
        }
    }
}

/// The bytes of one chunk of the service's sound in the recording's format.
fn live_read_bytes(format: &LiveFormat, streaming: &Streaming) -> Option<usize> {
    let input = u128::try_from(format.sample_rate.0).ok()?;
    let output = u128::try_from(streaming.sample_rate.0)
        .ok()
        .filter(|rate| *rate > 0)?;
    let milliseconds = u128::try_from(streaming.chunk.0.0).ok()?;
    let output_samples = output.checked_mul(milliseconds)?.div_ceil(1000);
    let input_frames = output_samples.checked_mul(input)?.div_ceil(output);
    let channels = match format.channels {
        Channels::Mono => 1u128,
        Channels::Stereo => 2,
    };
    usize::try_from(input_frames.checked_mul(channels)?.checked_mul(4)?).ok()
}

enum BatchProtocol {
    OpenAi,
    Gemini,
}

#[derive(Clone, Copy)]
enum Media {
    Ogg,
    Wave,
}
impl Media {
    fn file(self) -> (&'static str, &'static str) {
        match self {
            Self::Ogg => ("recording.ogg", "audio/ogg"),
            Self::Wave => ("span.wav", "audio/wav"),
        }
    }
}

fn prompt(backend: &Backend, terms: &[Term]) -> String {
    let mut prompt = backend.instruction.0.clone();
    if !terms.is_empty() {
        prompt.push_str("\nTerms: ");
        prompt.push_str(
            &terms
                .iter()
                .map(|term| term.0.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    prompt
}

struct Exchange<'a> {
    protocol: BatchProtocol,
    backend: &'a Backend,
    key: &'a str,
    prompt: String,
}

impl Exchange<'_> {
    /// One piece sent and its text answered, within the backend's time.
    fn exchange(&self, audio: &[u8], media: Media) -> Result<Heard, Failure> {
        let endpoint = self.endpoint()?;
        let agent = Agent::new_with_config(
            Agent::config_builder()
                .timeout_global(Some(self.backend.timeout.0.bound()))
                .max_redirects(0)
                .http_status_as_error(false)
                .proxy(None)
                .build(),
        );
        match self.protocol {
            BatchProtocol::OpenAi => self.open_ai(&agent, &endpoint, audio, media),
            BatchProtocol::Gemini => self.gemini(&agent, &endpoint, audio, media),
        }
    }
    fn endpoint(&self) -> Result<String, Failure> {
        let base = &self.backend.service_address.0;
        let uri: Uri = base.parse().map_err(|_| Failure::AddressRefused)?;
        let host = uri.host().ok_or(Failure::AddressRefused)?;
        let loopback = host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback());
        if !matches!(
            (uri.scheme_str(), loopback),
            (Some("https"), _) | (Some("http"), true)
        ) || uri.query().is_some()
            || uri
                .authority()
                .is_none_or(|authority| authority.as_str().contains('@'))
            || base.contains('#')
        {
            return Err(Failure::AddressRefused);
        }
        let base = base.trim_end_matches('/');
        match self.protocol {
            BatchProtocol::OpenAi => Ok(format!("{base}/v1/audio/transcriptions")),
            BatchProtocol::Gemini => {
                let model = &self.backend.model_name.0;
                if model.is_empty()
                    || !model
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte))
                {
                    return Err(Failure::ModelInvalid);
                }
                Ok(format!("{base}/v1beta/models/{model}:generateContent"))
            }
        }
    }
    fn open_ai(
        &self,
        agent: &Agent,
        endpoint: &str,
        audio: &[u8],
        media: Media,
    ) -> Result<Heard, Failure> {
        let boundary =
            URL_SAFE_NO_PAD.encode(random_bytes::<24>().map_err(|_| Failure::ExchangeIncomplete)?);
        let mut body = Vec::new();
        for (name, value) in [
            ("model", self.backend.model_name.0.as_str()),
            ("language", self.backend.language.0.as_str()),
            ("prompt", self.prompt.as_str()),
            ("response_format", "json"),
        ] {
            if !value.is_empty() {
                write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                    .map_err(|_| Failure::ExchangeIncomplete)?;
            }
        }
        let (file_name, mime) = media.file();
        write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: {mime}\r\n\r\n")
            .map_err(|_| Failure::ExchangeIncomplete)?;
        body.extend_from_slice(audio);
        write!(body, "\r\n--{boundary}--\r\n").map_err(|_| Failure::ExchangeIncomplete)?;
        let response = agent
            .post(endpoint)
            .header("authorization", format!("Bearer {}", self.key))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .send(body.as_slice())
            .map_err(unexchanged)?;
        let (value, request_id) = response.read_json()?;
        let text = value
            .get("text")
            .and_then(Value::as_str)
            .ok_or(Failure::ResponseMalformed)?;
        let id = value
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or(request_id);
        Ok(Heard {
            text: Text(text.to_owned()),
            provider_id_option: id.map(ProviderId),
        })
    }
    fn gemini(
        &self,
        agent: &Agent,
        endpoint: &str,
        audio: &[u8],
        media: Media,
    ) -> Result<Heard, Failure> {
        let language = &self.backend.language.0;
        let prompt = if language.is_empty() {
            self.prompt.clone()
        } else {
            format!("{}\nLanguage: {language}", self.prompt)
        };
        let (_, mime) = media.file();
        let body = json!({ "contents": [{ "role": "user", "parts": [
            { "text": prompt },
            { "inlineData": { "mimeType": mime, "data": STANDARD.encode(audio) } }
        ] }] })
        .to_string();
        let response = agent
            .post(endpoint)
            .header("x-goog-api-key", self.key)
            .header("content-type", "application/json")
            .send(body.as_bytes())
            .map_err(unexchanged)?;
        let (value, request_id) = response.read_json()?;
        let candidate = value
            .get("candidates")
            .and_then(|items| items.get(0))
            .ok_or(Failure::ResponseMalformed)?;
        if candidate
            .get("finishReason")
            .and_then(Value::as_str)
            .is_some_and(|reason| reason != "STOP")
        {
            return Err(Failure::ResponseMalformed);
        }
        let parts = candidate
            .pointer("/content/parts")
            .and_then(Value::as_array)
            .ok_or(Failure::ResponseMalformed)?;
        let mut text = parts
            .iter()
            .filter(|part| part.get("thought").and_then(Value::as_bool) != Some(true))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .peekable();
        if text.peek().is_none() {
            return Err(Failure::ResponseMalformed);
        }
        let id = value
            .get("responseId")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or(request_id);
        Ok(Heard {
            text: Text(text.collect()),
            provider_id_option: id.map(ProviderId),
        })
    }
}

fn unexchanged(error: ureq::Error) -> Failure {
    match error {
        ureq::Error::Timeout(_) => Failure::DeadlineReached,
        _ => Failure::ExchangeIncomplete,
    }
}

trait ReadingResponse {
    fn read_json(self) -> Result<(Value, Option<String>), Failure>;
}
impl ReadingResponse for Response<ureq::Body> {
    fn read_json(mut self) -> Result<(Value, Option<String>), Failure> {
        if !self.status().is_success() {
            return Err(Failure::ServiceStatus(i64::from(self.status().as_u16())));
        }
        let request = self
            .headers()
            .get("x-request-id")
            .and_then(|header| header.to_str().ok())
            .map(str::to_owned);
        let body = self
            .body_mut()
            .with_config()
            .limit(signal::MAXIMUM_SIGNAL_BYTES as u64)
            .read_to_vec()
            .map_err(unexchanged)?;
        Ok((
            serde_json::from_slice(&body).map_err(|_| Failure::ResponseMalformed)?,
            request,
        ))
    }
}
