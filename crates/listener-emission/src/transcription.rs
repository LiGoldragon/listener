use crate::{
    Listen_Data, Listening_Data, Listening_Data_Heard_Data as ListeningHeard,
    SpanTranscription_Data_Heard_Data as SpanHeard, Transcribe_Data, TranscribeSpan_Data,
    Transcription_Data, Transcription_Data_Heard_Data as Heard,
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use listener_library::{Backend, Failure, Protocol, ProviderId, Text};
use listener_place::{AudioLocating, LiveLocating, random_bytes};
use serde_json::{Value, json};
use std::{io::Write, net::IpAddr, process::Stdio, time::Duration};
use tokio::{
    process::Command,
    time::{Instant, timeout, timeout_at},
};
use ureq::{
    Agent,
    http::{Response, Uri},
};

enum BackendFailure {
    Key,
    Audio,
    Timeout,
    Address,
    Model,
    Network,
    Status(u16),
    Malformed,
    Live(Failure),
}
impl From<BackendFailure> for Failure {
    fn from(failure: BackendFailure) -> Self {
        match failure {
            BackendFailure::Key => Self::KeyUnsupplied,
            BackendFailure::Audio => Self::AudioUnreadable,
            BackendFailure::Timeout => Self::DeadlineReached,
            BackendFailure::Address => Self::AddressRefused,
            BackendFailure::Model => Self::ModelInvalid,
            BackendFailure::Network => Self::ExchangeIncomplete,
            BackendFailure::Status(status) => Self::ServiceStatus(i64::from(status)),
            BackendFailure::Malformed => Self::ResponseMalformed,
            BackendFailure::Live(failure) => failure,
        }
    }
}
impl From<ureq::Error> for BackendFailure {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::Timeout(_) => Self::Timeout,
            _ => Self::Network,
        }
    }
}

struct Credential(String);
async fn credential(
    program: &listener_library::Program,
    backend: &Backend,
) -> Result<Credential, BackendFailure> {
    let result = Command::new(&program.0)
        .arg(&backend.secret_entry.0)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|_| BackendFailure::Key)?;
    if !result.status.success() {
        return Err(BackendFailure::Key);
    }
    let key = String::from_utf8(result.stdout).map_err(|_| BackendFailure::Key)?;
    let key = key.trim_end_matches(['\n', '\r']);
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(BackendFailure::Key);
    }
    Ok(Credential(key.to_owned()))
}

/// The time the backend has, from its timeout.
trait Bounded {
    fn bound(&self) -> Result<Duration, BackendFailure>;
}
impl Bounded for Backend {
    fn bound(&self) -> Result<Duration, BackendFailure> {
        u64::try_from(self.timeout.0.0)
            .ok()
            .filter(|seconds| *seconds > 0)
            .map(Duration::from_secs)
            .ok_or(BackendFailure::Timeout)
    }
}

pub trait Transcribing {
    async fn transcribe(self) -> Result<Transcription_Data, Failure>;
}
impl Transcribing for Transcribe_Data {
    async fn transcribe(self) -> Result<Transcription_Data, Failure> {
        let deadline = Instant::now()
            .checked_add(self.backend.bound()?)
            .ok_or(BackendFailure::Timeout)?;
        let protocol = match self.backend.protocol.clone() {
            Protocol::OpenAiRealtimeTranscription(streaming) => {
                return timeout_at(deadline, async move {
                    let key = credential(&self.program, &self.backend).await?;
                    let replay = crate::opus::open(self.audio_location.audio_path())
                        .await
                        .map_err(|_| BackendFailure::Audio)?;
                    let configuration = crate::live::Configuration {
                        backend: self.backend,
                        streaming,
                        terms: self.term_vector,
                        start: self.sample_position_option,
                        segmenting: self.segmenting,
                        reopenings: usize::try_from(self.reopenings.0)
                            .map_err(|_| BackendFailure::Malformed)?,
                    };
                    match crate::live::run(
                        crate::live::Source::Replay(replay),
                        configuration,
                        key.0,
                    )
                    .await
                    .map_err(BackendFailure::Live)?
                    {
                        crate::live::Hearing::Whole(heard) => {
                            Ok(Transcription_Data::Heard(Heard {
                                text: Text(heard.text),
                                provider_id_option: heard.provider_id.map(ProviderId),
                            }))
                        }
                        crate::live::Hearing::Partial(incomplete) => {
                            Ok(Transcription_Data::Partial(incomplete))
                        }
                    }
                })
                .await
                .map_err(|_| BackendFailure::Timeout)?;
            }
            Protocol::OpenAiTranscription => BatchProtocol::OpenAi,
            Protocol::Gemini => BatchProtocol::Gemini,
        };
        let key = timeout_at(deadline, credential(&self.program, &self.backend))
            .await
            .map_err(|_| BackendFailure::Timeout)??;
        let path = self.audio_location.audio_path();
        let (audio, media) = match self.sample_position_option {
            Some(position) => {
                match timeout_at(deadline, crate::excerpt::remaining_wave(path, position))
                    .await
                    .map_err(|_| BackendFailure::Timeout)?
                    .map_err(|_| BackendFailure::Audio)?
                {
                    Some(wave) => (wave, Media::Wave),
                    None => {
                        return Ok(Transcription_Data::Heard(Heard {
                            text: Text(String::new()),
                            provider_id_option: None,
                        }));
                    }
                }
            }
            None => (
                timeout_at(deadline, tokio::fs::read(path))
                    .await
                    .map_err(|_| BackendFailure::Timeout)?
                    .map_err(|_| BackendFailure::Audio)?,
                Media::Ogg,
            ),
        };
        let prompt = prompt(&self.backend, &self.term_vector);
        let backend = self.backend;
        let work = Exchange {
            protocol,
            backend,
            key,
            prompt,
        };
        let result = tokio::task::spawn_blocking(move || {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or(BackendFailure::Timeout)?;
            work.exchange(audio, media, remaining)
        });
        let heard = timeout_at(deadline, result)
            .await
            .map_err(|_| BackendFailure::Timeout)?
            .map_err(|_| BackendFailure::Network)??;
        Ok(Transcription_Data::Heard(heard))
    }
}

pub trait Listening {
    async fn listen(self) -> Result<Listening_Data, Failure>;
}
impl Listening for Listen_Data {
    async fn listen(self) -> Result<Listening_Data, Failure> {
        let listener_library::Protocol::OpenAiRealtimeTranscription(streaming) =
            self.backend.protocol.clone()
        else {
            return Err(Failure::LiveUnsupported);
        };
        let withdrawal = crate::live::Withdrawal::new(
            self.live_location.pcm_path(),
            self.live_location.job_id.clone(),
            crate::live::Cadence::cadence(&streaming)?,
        );
        withdrawal
            .guarding(async move {
                let key = timeout(
                    self.backend.bound()?,
                    credential(&self.program, &self.backend),
                )
                .await
                .map_err(|_| BackendFailure::Timeout)??;
                let source = crate::live::Source::Growing {
                    pcm: self.live_location.pcm_path(),
                    end: self.live_location.end_path(),
                    read_bytes: live_read_bytes(&self.live_format, &streaming)
                        .map_err(|_| Failure::FormatInvalid)?,
                    format: self.live_format,
                    stall: Duration::from_secs(
                        u64::try_from(self.stall.0.0).map_err(|_| Failure::StallInvalid)?,
                    ),
                };
                let configuration = crate::live::Configuration {
                    backend: self.backend,
                    streaming,
                    terms: self.term_vector,
                    start: self.sample_position_option,
                    segmenting: self.segmenting,
                    reopenings: usize::try_from(self.reopenings.0)
                        .map_err(|_| Failure::ReopeningsInvalid)?,
                };
                let hearing = crate::live::run(source, configuration, key.0).await?;
                Ok::<_, Failure>(match hearing {
                    crate::live::Hearing::Whole(heard) => Listening_Data::Heard(ListeningHeard {
                        text: Text(heard.text),
                        provider_id_option: heard.provider_id.map(ProviderId),
                    }),
                    crate::live::Hearing::Partial(incomplete) => {
                        Listening_Data::Partial(incomplete)
                    }
                })
            })
            .await
    }
}

pub trait TranscribingSpan {
    async fn transcribe_span(self) -> Result<SpanHeard, Failure>;
}
impl TranscribingSpan for TranscribeSpan_Data {
    async fn transcribe_span(self) -> Result<SpanHeard, Failure> {
        let deadline = Instant::now()
            .checked_add(self.backend.bound()?)
            .ok_or(BackendFailure::Timeout)?;
        let output_rate = match &self.backend.protocol {
            Protocol::OpenAiRealtimeTranscription(streaming) => streaming.sample_rate,
            Protocol::OpenAiTranscription | Protocol::Gemini => self.sample_span.sample_rate,
        };
        let key = timeout_at(deadline, credential(&self.program, &self.backend))
            .await
            .map_err(|_| BackendFailure::Timeout)??;
        let samples = timeout_at(
            deadline,
            crate::excerpt::pcm16(self.span_source, self.sample_span, output_rate),
        )
        .await
        .map_err(|_| BackendFailure::Timeout)?
        .map_err(|_| BackendFailure::Audio)?;
        match self.backend.protocol.clone() {
            Protocol::OpenAiRealtimeTranscription(streaming) => {
                let heard = timeout_at(
                    deadline,
                    crate::live::transcribe_span(
                        samples,
                        self.backend,
                        streaming,
                        self.term_vector,
                        usize::try_from(self.reopenings.0)
                            .map_err(|_| BackendFailure::Malformed)?,
                        key.0,
                    ),
                )
                .await
                .map_err(|_| BackendFailure::Timeout)?
                .map_err(BackendFailure::Live)?;
                Ok(SpanHeard {
                    text: Text(heard.text),
                    provider_id_option: heard.provider_id.map(ProviderId),
                })
            }
            protocol @ (Protocol::OpenAiTranscription | Protocol::Gemini) => {
                let batch = match protocol {
                    Protocol::OpenAiTranscription => BatchProtocol::OpenAi,
                    Protocol::Gemini => BatchProtocol::Gemini,
                    Protocol::OpenAiRealtimeTranscription(_) => unreachable!(),
                };
                let prompt = prompt(&self.backend, &self.term_vector);
                let work = Exchange {
                    protocol: batch,
                    backend: self.backend,
                    key,
                    prompt,
                };
                let wave = crate::excerpt::wave(&samples, output_rate)
                    .map_err(|_| BackendFailure::Audio)?;
                let result = tokio::task::spawn_blocking(move || {
                    let remaining = deadline
                        .checked_duration_since(Instant::now())
                        .ok_or(BackendFailure::Timeout)?;
                    work.exchange(wave, Media::Wave, remaining)
                });
                let heard = timeout_at(deadline, result)
                    .await
                    .map_err(|_| BackendFailure::Timeout)?
                    .map_err(|_| BackendFailure::Network)??;
                Ok(SpanHeard {
                    text: heard.text,
                    provider_id_option: heard.provider_id_option,
                })
            }
        }
    }
}

fn live_read_bytes(
    format: &listener_library::LiveFormat,
    streaming: &listener_library::Streaming,
) -> Result<usize, ()> {
    let input = u128::try_from(format.sample_rate.0).map_err(|_| ())?;
    let output = u128::try_from(streaming.sample_rate.0).map_err(|_| ())?;
    let milliseconds = u128::try_from(streaming.chunk.0.0).map_err(|_| ())?;
    if input == 0 || output == 0 || milliseconds == 0 {
        return Err(());
    }
    let output_samples = output.checked_mul(milliseconds).ok_or(())?.div_ceil(1000);
    let input_frames = output_samples
        .checked_mul(input)
        .ok_or(())?
        .div_ceil(output);
    let channels = match format.channels {
        listener_library::Channels::Mono => 1u128,
        listener_library::Channels::Stereo => 2,
    };
    usize::try_from(
        input_frames
            .checked_mul(channels)
            .and_then(|v| v.checked_mul(4))
            .ok_or(())?,
    )
    .map_err(|_| ())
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

fn prompt(backend: &Backend, terms: &[listener_library::Term]) -> String {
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

struct Exchange {
    protocol: BatchProtocol,
    backend: Backend,
    key: Credential,
    prompt: String,
}

trait Exchanging {
    fn exchange(
        self,
        audio: Vec<u8>,
        media: Media,
        remaining: Duration,
    ) -> Result<Heard, BackendFailure>;
    fn endpoint(&self) -> Result<String, BackendFailure>;
    fn open_ai(
        &self,
        agent: &Agent,
        endpoint: &str,
        audio: &[u8],
        media: Media,
    ) -> Result<Heard, BackendFailure>;
    fn gemini(
        &self,
        agent: &Agent,
        endpoint: &str,
        audio: &[u8],
        media: Media,
    ) -> Result<Heard, BackendFailure>;
}
impl Exchanging for Exchange {
    fn exchange(
        self,
        audio: Vec<u8>,
        media: Media,
        remaining: Duration,
    ) -> Result<Heard, BackendFailure> {
        let endpoint = self.endpoint()?;
        let agent = Agent::new_with_config(
            Agent::config_builder()
                .timeout_global(Some(remaining))
                .max_redirects(0)
                .http_status_as_error(false)
                .proxy(None)
                .build(),
        );
        match self.protocol {
            BatchProtocol::OpenAi => self.open_ai(&agent, &endpoint, &audio, media),
            BatchProtocol::Gemini => self.gemini(&agent, &endpoint, &audio, media),
        }
    }
    fn endpoint(&self) -> Result<String, BackendFailure> {
        let base = &self.backend.service_address.0;
        let uri: Uri = base.parse().map_err(|_| BackendFailure::Address)?;
        let host = uri.host().ok_or(BackendFailure::Address)?;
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
            return Err(BackendFailure::Address);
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
                    return Err(BackendFailure::Model);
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
    ) -> Result<Heard, BackendFailure> {
        let boundary =
            URL_SAFE_NO_PAD.encode(random_bytes::<24>().map_err(|_| BackendFailure::Network)?);
        let mut body = Vec::new();
        for (name, value) in [
            ("model", self.backend.model_name.0.as_str()),
            ("language", self.backend.language.0.as_str()),
            ("prompt", self.prompt.as_str()),
            ("response_format", "json"),
        ] {
            if !value.is_empty() {
                write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                    .map_err(|_| BackendFailure::Network)?;
            }
        }
        let (file_name, mime) = media.file();
        write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: {mime}\r\n\r\n")
            .map_err(|_| BackendFailure::Network)?;
        body.extend_from_slice(audio);
        write!(body, "\r\n--{boundary}--\r\n").map_err(|_| BackendFailure::Network)?;
        let response = agent
            .post(endpoint)
            .header("authorization", format!("Bearer {}", self.key.0))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .send(body.as_slice())?;
        let (value, request_id) = response.read_json()?;
        let text = value
            .get("text")
            .and_then(Value::as_str)
            .ok_or(BackendFailure::Malformed)?;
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
    ) -> Result<Heard, BackendFailure> {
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
            .header("x-goog-api-key", self.key.0.as_str())
            .header("content-type", "application/json")
            .send(body.as_bytes())?;
        let (value, request_id) = response.read_json()?;
        let candidate = value
            .get("candidates")
            .and_then(|items| items.get(0))
            .ok_or(BackendFailure::Malformed)?;
        if candidate
            .get("finishReason")
            .and_then(Value::as_str)
            .is_some_and(|reason| reason != "STOP")
        {
            return Err(BackendFailure::Malformed);
        }
        let parts = candidate
            .pointer("/content/parts")
            .and_then(Value::as_array)
            .ok_or(BackendFailure::Malformed)?;
        let mut text = parts
            .iter()
            .filter(|part| part.get("thought").and_then(Value::as_bool) != Some(true))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .peekable();
        if text.peek().is_none() {
            return Err(BackendFailure::Malformed);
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

trait ReadingResponse {
    fn read_json(self) -> Result<(Value, Option<String>), BackendFailure>;
}
impl ReadingResponse for Response<ureq::Body> {
    fn read_json(mut self) -> Result<(Value, Option<String>), BackendFailure> {
        if !self.status().is_success() {
            return Err(BackendFailure::Status(self.status().as_u16()));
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
            .read_to_vec()?;
        Ok((
            serde_json::from_slice(&body).map_err(|_| BackendFailure::Malformed)?,
            request,
        ))
    }
}
