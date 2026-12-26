//! A session a service listens in: the sound is sent as it is read, and the
//! service gives its text once, when it is told the sound has ended.
use crate::{
    Hear_Data,
    emitting::Bounding,
    hearing::{refusal, unconnected},
    opus::Sampling,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use listener_library::{Detail, Failure, KeyUnsupplied, Streaming, Text};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest, http::HeaderValue},
};

const APPEND: &str = "input_audio_buffer.append";
const COMMIT: &str = "input_audio_buffer.commit";
const COMPLETED: &str = "conversation.item.input_audio_transcription.completed";
const FAILED: &str = "conversation.item.input_audio_transcription.failed";

struct Session {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// The time the service has to take one message.
    limit: Duration,
}

impl Hear_Data {
    pub async fn listened(&self, streaming: &Streaming, key: &str) -> Result<Text, Failure> {
        let limit = self.backend.timeout.0.bound();
        let mut session = timeout(limit, self.open(streaming, key))
            .await
            .unwrap_or(Err(Failure::DeadlineReached))?;
        let mut chunks = self.chunks(streaming)?;
        let mut sent = 0;
        loop {
            tokio::select! {
                chunk = chunks.recv() => match chunk {
                    Some(samples) => {
                        let samples = samples?;
                        session.append(&samples).await?;
                        sent += samples.len();
                    }
                    None => break,
                },
                // It gives no text yet, but it can refuse or go.
                event = session.event() => {
                    event?;
                }
            }
        }
        // The service refuses a sound shorter than this.
        let shortest = streaming.shortest.0.samples(streaming.sample_rate);
        if sent < shortest {
            session.append(&vec![0; shortest - sent]).await?;
        }
        session.send(json!({ "type": COMMIT })).await?;
        let completed = timeout(limit, session.until(COMPLETED))
            .await
            .unwrap_or(Err(Failure::DeadlineReached))?;
        completed["transcript"]
            .as_str()
            .map(|text| Text(text.to_owned()))
            .ok_or(Failure::ResponseMalformed)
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
