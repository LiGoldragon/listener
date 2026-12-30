//! One ordered recording across one or several Realtime sessions. Capture
//! continues into the kept file while a successor opens or a part settles.
use crate::{
    Hear_Data, HeardText, ProgressPath,
    emitting::Bounding,
    hearing::{refusal, unconnected},
    opus::Step,
    parts::{Audible, Parting, samples},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use listener_library::{Detail, Failure, KeyUnsupplied, Milliseconds, Streaming, Text};
use serde_json::{Value, json};
use signal_listener::{CompletedPieces, QualityWarning, RetryPhase, RetryProgress, Transferred};
use std::time::Duration;
use tokio::{
    net::TcpStream,
    time::{Instant, timeout},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest, http::HeaderValue},
};

const APPEND: &str = "input_audio_buffer.append";
const COMMIT: &str = "input_audio_buffer.commit";
const COMMITTED: &str = "input_audio_buffer.committed";
const COMPLETED: &str = "conversation.item.input_audio_transcription.completed";
const FAILED: &str = "conversation.item.input_audio_transcription.failed";

struct Session {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// The time the service has to take one message.
    limit: Duration,
    opened: Instant,
}

struct Pieces<'hear> {
    session: Session,
    parts: Vec<String>,
    in_piece: usize,
    empty_audible_piece: bool,
    in_session: usize,
    samples_sent: u64,
    rate: u64,
    progress_path: Option<&'hear ProgressPath>,
    progress: RetryProgress,
}

impl Pieces<'_> {
    fn phase(&mut self, phase: RetryPhase) {
        self.progress.retry_phase = phase;
        if let Some(path) = self.progress_path {
            let _ = path.publish(&self.progress);
        }
    }

    async fn send(&mut self, samples: &[i16]) -> Result<(), Failure> {
        self.session.append(samples).await?;
        self.in_piece += samples.len();
        self.in_session += samples.len();
        self.samples_sent += samples.len() as u64;
        let millis = self.samples_sent.saturating_mul(1000) / self.rate;
        let previous = self.progress.transferred.0.0;
        self.progress.transferred.0 = Milliseconds(i64::try_from(millis).unwrap_or(i64::MAX));
        if previous == 0 || millis / 1000 != previous as u64 / 1000 {
            self.phase(RetryPhase::Sending);
        }
        Ok(())
    }

    async fn finish_piece(&mut self, Audible(audible): Audible) -> Result<(), Failure> {
        if self.in_piece != 0 {
            self.phase(RetryPhase::WaitingForText);
            let spoken = self.session.transcript().await?;
            if spoken.trim().is_empty() {
                self.empty_audible_piece |= audible;
            } else {
                self.parts.push(spoken);
            }
            self.progress.completed_pieces.0 += 1;
            self.in_piece = 0;
        }
        Ok(())
    }

    /// Whether a part of this length may outlast the session.
    fn outlasts(&self, part: Duration, session: Duration) -> bool {
        self.in_session + samples(part, self.rate) > samples(session, self.rate)
            || self.session.opened.elapsed() + part > session
    }
}

impl Hear_Data {
    pub async fn listened(&self, streaming: &Streaming, key: &str) -> Result<HeardText, Failure> {
        let rate = u64::try_from(streaming.sample_rate.0)
            .ok()
            .filter(|rate| *rate > 0)
            .ok_or(Failure::AudioUnreadable)?;
        // A session limit is a limit of a part too, so there is a longest part.
        let limits = (self.continuity.longest())
            .zip(self.continuity.session_length.0)
            .map(|(part, session)| (part.bound(), session.bound()));
        let mut pieces = Pieces {
            session: self.connected(streaming, key).await?,
            parts: Vec::new(),
            in_piece: 0,
            empty_audible_piece: false,
            in_session: 0,
            samples_sent: 0,
            rate,
            progress_path: self.progress_path_option.as_ref(),
            progress: RetryProgress {
                backend_name_option: Some(self.backend.backend_name.clone()),
                retry_phase: RetryPhase::Sending,
                transferred: Transferred(Milliseconds(0)),
                completed_pieces: CompletedPieces(0),
            },
        };
        pieces.phase(RetryPhase::Sending);
        let mut steps = self.steps(streaming)?;
        loop {
            let step = tokio::select! {
                step = steps.recv() => step.unwrap_or(Err(Failure::AudioUnreadable))?,
                event = pieces.session.event() => {
                    event?;
                    continue;
                }
            };
            match step {
                Step::Sound(chunk) => pieces.send(&chunk).await?,
                Step::Part(audible) => {
                    // The new session is ready before the part is committed
                    // and the old one closed; the reader keeps its place.
                    let successor = match limits {
                        Some((part, session)) if pieces.outlasts(part, session) => {
                            Some(self.connected(streaming, key).await?)
                        }
                        _ => None,
                    };
                    pieces.finish_piece(audible).await?;
                    if let Some(successor) = successor {
                        pieces.session = successor;
                        pieces.in_session = 0;
                    }
                    pieces.phase(RetryPhase::Sending);
                }
                Step::End(audible) => {
                    pieces.finish_piece(audible).await?;
                    break;
                }
            }
        }
        Ok(HeardText {
            text: Text(pieces.parts.join(" ")),
            quality_warning_vector: pieces
                .empty_audible_piece
                .then_some(QualityWarning::EmptyPiece)
                .into_iter()
                .collect(),
        })
    }

    async fn connected(&self, streaming: &Streaming, key: &str) -> Result<Session, Failure> {
        timeout(self.backend.timeout.0.bound(), self.open(streaming, key))
            .await
            .unwrap_or(Err(Failure::DeadlineReached))
    }

    async fn open(&self, streaming: &Streaming, key: &str) -> Result<Session, Failure> {
        let mut request = self
            .address("wss", "ws")?
            .into_client_request()
            .map_err(|_| Failure::AddressRefused)?;
        request.headers_mut().insert(
            "Authorization",
            HeaderValue::from_str(&format!("Bearer {key}"))
                .map_err(|_| Failure::KeyUnsupplied(KeyUnsupplied::NoKey))?,
        );
        let (socket, _) = connect_async(request).await.map_err(unconnected)?;
        let mut session = Session {
            socket,
            limit: self.backend.timeout.0.bound(),
            opened: Instant::now(),
        };
        let mut transcription = json!({ "model": self.backend.model_name.0 });
        if !self.backend.language.0.is_empty() {
            transcription["languages"] = json!([self.backend.language.0]);
        }
        if !self.backend.instruction.0.is_empty() {
            transcription["prompt"] = json!(self.backend.instruction.0);
        }
        if !self.term_vector.is_empty() {
            transcription["keywords"] = self.term_vector.iter().map(|term| &*term.0).collect();
        }
        session
            .send(json!({ "type": "session.update", "session": {
                "type": "transcription",
                "audio": { "input": {
                    "format": { "type": "audio/pcm", "rate": streaming.sample_rate.0 },
                    "transcription": transcription,
                    "turn_detection": null,
                } },
            } }))
            .await?;
        session.until("session.updated").await?;
        Ok(session)
    }
}

impl Session {
    async fn transcript(&mut self) -> Result<String, Failure> {
        self.send(json!({ "type": COMMIT })).await?;
        timeout(self.limit, async {
            let committed = self.until(COMMITTED).await?;
            let id = committed["item_id"]
                .as_str()
                .ok_or(Failure::ResponseMalformed)?;
            loop {
                let completed = self.until(COMPLETED).await?;
                if completed["item_id"] == id {
                    return completed["transcript"]
                        .as_str()
                        .map(str::to_owned)
                        .ok_or(Failure::ResponseMalformed);
                }
            }
        })
        .await
        .unwrap_or(Err(Failure::DeadlineReached))
    }

    async fn append(&mut self, samples: &[i16]) -> Result<(), Failure> {
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.send(json!({ "type": APPEND, "audio": STANDARD.encode(bytes) }))
            .await
    }

    async fn send(&mut self, message: Value) -> Result<(), Failure> {
        timeout(
            self.limit,
            self.socket.send(Message::Text(message.to_string())),
        )
        .await
        .map_err(|_| Failure::DeadlineReached)?
        .map_err(unconnected)
    }

    /// The next thing the service says; what it refuses is a failure.
    async fn event(&mut self) -> Result<Value, Failure> {
        loop {
            match self.socket.next().await {
                Some(Ok(Message::Text(said))) => {
                    let event: Value =
                        serde_json::from_str(&said).map_err(|_| Failure::ResponseMalformed)?;
                    return match event["type"].as_str() {
                        Some("error" | FAILED) => Err(Failure::Service(refusal(&said))),
                        _ => Ok(event),
                    };
                }
                Some(Ok(Message::Close(frame))) => {
                    return Err(Failure::ServiceClosed(Detail(
                        frame.map(|frame| frame.to_string()).unwrap_or_default(),
                    )));
                }
                Some(Ok(_)) => {}
                Some(Err(error)) => return Err(unconnected(error)),
                None => return Err(Failure::ServiceClosed(Detail(String::new()))),
            }
        }
    }

    async fn until(&mut self, kind: &str) -> Result<Value, Failure> {
        loop {
            let event = self.event().await?;
            if event["type"] == kind {
                return Ok(event);
            }
        }
    }
}
