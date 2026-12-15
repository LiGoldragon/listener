use super::{CommitKind, Failure, Service};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use listener_library::Detail;
use serde_json::{Value, json};
use std::collections::VecDeque;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest, http::HeaderValue},
};
/// How long the close frame has to be sent.
const CLOSING: std::time::Duration = std::time::Duration::from_secs(1);
type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;
pub(super) struct Provider {
    socket: Socket,
    shortest: usize,
    commits: VecDeque<usize>,
}
impl Provider {
    pub(super) async fn open(c: &Service<'_>, key: &str) -> Result<Self, Failure> {
        // Only the handshake is bounded here. A healthy open session may
        // listen for the entire recording, however long the speaker takes.
        tokio::time::timeout(c.backend_timeout()?, Self::handshake(c, key))
            .await
            .map_err(|_| Failure::LiveDeadlineReached)?
    }
    async fn handshake(c: &Service<'_>, key: &str) -> Result<Self, Failure> {
        let shortest = u128::try_from(c.streaming.shortest.0.0)
            .map_err(|_| Failure::LiveAudioUnreadable)?
            * u128::try_from(c.streaming.sample_rate.0)
                .map_err(|_| Failure::LiveAudioUnreadable)?;
        let shortest =
            usize::try_from(shortest.div_ceil(1000)).map_err(|_| Failure::LiveAudioUnreadable)?;
        let address = &c.backend.service_address.0;
        let uri: tokio_tungstenite::tungstenite::http::Uri =
            address.parse().map_err(|_| Failure::LiveAddressRefused)?;
        let host = uri.host().ok_or(Failure::LiveAddressRefused)?;
        let local = host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|a| a.is_loopback());
        if !matches!(
            (uri.scheme_str(), local),
            (Some("wss"), _) | (Some("ws"), true)
        ) || uri.authority().is_none_or(|a| a.as_str().contains('@'))
            || address.contains('#')
        {
            return Err(Failure::LiveAddressRefused);
        }
        let mut request = address
            .as_str()
            .into_client_request()
            .map_err(|_| Failure::LiveAddressRefused)?;
        request.headers_mut().insert(
            "Authorization",
            HeaderValue::from_str(&format!("Bearer {key}"))
                .map_err(|_| Failure::LiveAddressRefused)?,
        );
        let (mut socket, _) = connect_async(request)
            .await
            .map_err(|e| Failure::Network(Detail(e.to_string())))?;
        let mut transcription = json!({"model":c.backend.model_name.0});
        let fields = transcription.as_object_mut().expect("object literal");
        if !c.backend.language.0.is_empty() {
            fields.insert("languages".into(), json!([c.backend.language.0]));
        }
        if !c.backend.instruction.0.is_empty() {
            fields.insert(
                "prompt".into(),
                Value::String(c.backend.instruction.0.clone()),
            );
        }
        if !c.terms.is_empty() {
            fields.insert(
                "keywords".into(),
                Value::Array(
                    c.terms
                        .iter()
                        .map(|term| Value::String(term.0.clone()))
                        .collect(),
                ),
            );
        }
        let update = json!({"type":"session.update","session":{"type":"transcription","audio":{"input":{"format":{"type":"audio/pcm","rate":c.streaming.sample_rate.0},"transcription":transcription,"turn_detection":Value::Null}}}});
        socket
            .send(Message::Text(update.to_string()))
            .await
            .map_err(|e| Failure::Network(Detail(e.to_string())))?;
        loop {
            let message = socket
                .next()
                .await
                .ok_or(Failure::ServiceClosedOpening)?
                .map_err(|e| Failure::Network(Detail(e.to_string())))?;
            if let Message::Ping(bytes) = message {
                socket
                    .send(Message::Pong(bytes))
                    .await
                    .map_err(|e| Failure::Network(Detail(e.to_string())))?;
                continue;
            }
            if matches!(message, Message::Pong(_)) {
                continue;
            }
            if message.is_close() {
                return Err(Failure::ServiceClosedOpening);
            }
            let value: Value =
                serde_json::from_str(message.to_text().map_err(|_| Failure::LiveEventMalformed)?)
                    .map_err(|_| Failure::LiveEventMalformed)?;
            match value["type"].as_str() {
                Some("session.updated")
                    if value.pointer("/session/type").and_then(Value::as_str)
                        == Some("transcription") =>
                {
                    return Ok(Self {
                        socket,
                        shortest,
                        commits: VecDeque::new(),
                    });
                }
                Some("error") => return Err(service_error(&value)),
                _ => {}
            }
        }
    }
    /// Ends the connection with a close frame. The session ended without the
    /// service having finished, and the service is not waited on.
    pub(super) async fn close(&mut self) {
        let _ = tokio::time::timeout(CLOSING, self.socket.close(None)).await;
    }
    pub(super) async fn append(&mut self, samples: &[i16], chunk: usize) -> Result<(), Failure> {
        for part in samples.chunks(chunk.max(1)) {
            let mut bytes = Vec::with_capacity(part.len() * 2);
            for sample in part {
                bytes.extend(sample.to_le_bytes());
            }
            self.send(json!({"type":"input_audio_buffer.append","audio":STANDARD.encode(bytes)}))
                .await?;
        }
        Ok(())
    }
    pub(super) async fn commit(
        &mut self,
        index: usize,
        samples: usize,
        kind: CommitKind,
        chunk: usize,
    ) -> Result<(), Failure> {
        // Padding is a property of this provider's wire representation, never
        // part of the source range, the kept recording, or another adapter's input.
        if matches!(kind, CommitKind::Final) && samples > 0 && samples < self.shortest {
            let mut remaining = self.shortest - samples;
            let zeros = vec![0; chunk.min(remaining)];
            while remaining != 0 {
                let n = remaining.min(zeros.len());
                self.append(&zeros[..n], chunk).await?;
                remaining -= n;
            }
        }
        self.send(json!({"type":"input_audio_buffer.commit", "event_id": index.to_string()}))
            .await?;
        self.commits.push_back(index);
        Ok(())
    }
    async fn send(&mut self, value: Value) -> Result<(), Failure> {
        self.socket
            .send(Message::Text(value.to_string()))
            .await
            .map_err(|e| Failure::Network(Detail(e.to_string())))
    }
    pub(super) async fn event(&mut self) -> Result<Option<Event>, Failure> {
        let message = self
            .socket
            .next()
            .await
            .ok_or(Failure::ServiceClosedSegments)?
            .map_err(|e| Failure::Network(Detail(e.to_string())))?;
        if let Message::Ping(bytes) = message {
            self.socket
                .send(Message::Pong(bytes))
                .await
                .map_err(|e| Failure::Network(Detail(e.to_string())))?;
            return Ok(None);
        }
        if matches!(message, Message::Pong(_)) {
            return Ok(None);
        }
        if message.is_close() {
            return Err(Failure::ServiceClosedSegments);
        }
        let value: Value =
            serde_json::from_str(message.to_text().map_err(|_| Failure::LiveEventMalformed)?)
                .map_err(|_| Failure::LiveEventMalformed)?;
        match value["type"].as_str() {
            Some("input_audio_buffer.committed") => Ok(Some(Event::Committed(
                self.commits
                    .pop_front()
                    .ok_or(Failure::LiveEventMalformed)?,
                string(&value, "item_id")?,
            ))),
            Some("conversation.item.input_audio_transcription.completed")
                if value.get("content_index").and_then(Value::as_i64) == Some(0) =>
            {
                Ok(Some(Event::Text(
                    string(&value, "item_id")?,
                    value["transcript"]
                        .as_str()
                        .ok_or(Failure::LiveEventMalformed)?
                        .to_owned(),
                )))
            }
            Some("conversation.item.input_audio_transcription.completed") => {
                Err(Failure::LiveEventMalformed)
            }
            Some("conversation.item.input_audio_transcription.failed") => Ok(Some(
                Event::ItemFailed(string(&value, "item_id")?, service_error(&value)),
            )),
            Some("error") => {
                let error = service_error(&value);
                // Some OpenAI commit refusals omit our event_id. A commit-
                // specific error with just one outstanding commit is still
                // attributable; earlier item transcripts may arrive after it.
                let rejected = match value.pointer("/error/event_id").and_then(Value::as_str) {
                    Some(id) => id
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| self.commits.iter().position(|&n| n == i))
                        .and_then(|i| self.commits.remove(i)),
                    None if self.commits.len() == 1
                        && value.pointer("/error/code").and_then(Value::as_str)
                            == Some("input_audio_buffer_commit_empty") =>
                    {
                        self.commits.pop_front()
                    }
                    None => None,
                };
                match rejected {
                    Some(index) => Ok(Some(Event::CommitFailed(index, error))),
                    None => Err(error),
                }
            }
            _ => Ok(None),
        }
    }
}
pub(super) enum Event {
    Committed(usize, String),
    Text(String, String),
    ItemFailed(String, Failure),
    CommitFailed(usize, Failure),
}
fn string(v: &Value, key: &str) -> Result<String, Failure> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or(Failure::LiveEventMalformed)
}
/// The service's own message, where it gave one; its rejection, where not.
fn service_error(v: &Value) -> Failure {
    v.pointer("/error/message")
        .and_then(Value::as_str)
        .map_or(Failure::SessionRejected, |message| {
            Failure::Service(Detail(message.to_owned()))
        })
}
