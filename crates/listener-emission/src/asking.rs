//! A recording asked of a service that takes files. Each part is an Ogg Opus
//! file of its own, made of the very packets the recording is kept in, and is
//! asked for within the backend's time; the next is made when it is answered.
use crate::{
    Hear_Data, HeardText,
    emitting::Bounding,
    hearing::{refusal, unconnected},
    opus::POSITION_RATE,
    parts::{Audible, Frame, Taking},
};
use listener_library::{Detail, Failure, Milliseconds, Text};
use ogg::{PacketWriteEndInfo, PacketWriter};
use serde_json::Value;
use signal_listener::{CompletedPieces, QualityWarning, RetryPhase, RetryProgress, Transferred};
use std::{collections::VecDeque, io::Write, time::Duration};
use ureq::Agent;

/// The positions of sound a decoder is given before a part, to settle on; it
/// leaves them out. RFC 7845 asks for 80 milliseconds.
const SETTLING: u64 = 3840;
/// Where the first header of an Opus file says how much is left out.
const LEFT_OUT: std::ops::Range<usize> = 10..12;

struct Asking<'hear> {
    hear: &'hear Hear_Data,
    key: &'hear str,
    endpoint: String,
    agent: Agent,
    head: Vec<u8>,
    tags: Vec<u8>,
    part: Option<Part>,
    /// The last packets of the part before, and how far each reaches.
    settling: VecDeque<(Vec<u8>, u64)>,
    /// How far into the recording it has been read.
    position: u64,
    completed: i64,
    texts: Vec<String>,
    empty_audible_part: bool,
}

/// The body of one request, with the file of the part still open at its end.
struct Part {
    body: PacketWriter<'static, Vec<u8>>,
    position: u64,
    /// The last packet says that it is the last, so one is always kept back.
    last: Option<(Vec<u8>, u64)>,
}
impl Part {
    fn packet(&mut self, packet: Vec<u8>, positions: u64, beyond: u64) -> Result<(), Failure> {
        self.position += positions;
        match self.last.replace((packet, self.position - beyond)) {
            Some(before) => self.write(before, PacketWriteEndInfo::NormalPacket),
            None => Ok(()),
        }
    }

    fn write(
        &mut self,
        (packet, position): (Vec<u8>, u64),
        end: PacketWriteEndInfo,
    ) -> Result<(), Failure> {
        self.body
            .write_packet(packet, 0, end, position)
            .map_err(unconnected)
    }
}

impl Hear_Data {
    pub fn answered(&self, key: &str) -> Result<HeardText, Failure> {
        self.address("https", "http")?;
        let mut asking = Asking {
            hear: self,
            key,
            endpoint: format!(
                "{}/v1/audio/transcriptions",
                self.backend.service_address.0.trim_end_matches('/')
            ),
            agent: Agent::new_with_config(
                Agent::config_builder()
                    .timeout_global(Some(self.backend.timeout.0.bound()))
                    .max_redirects(0)
                    .http_status_as_error(false)
                    .proxy(None)
                    .build(),
            ),
            head: Vec::new(),
            tags: Vec::new(),
            part: None,
            settling: VecDeque::new(),
            position: 0,
            completed: 0,
            texts: Vec::new(),
            empty_audible_part: false,
        };
        self.decoding(POSITION_RATE, Duration::ZERO)?
            .run(&mut asking)?;
        Ok(HeardText {
            text: Text(asking.texts.join(" ")),
            quality_warning_vector: (asking.empty_audible_part)
                .then_some(QualityWarning::EmptyPiece)
                .into_iter()
                .collect(),
        })
    }
}

impl Asking<'_> {
    fn boundary(&self) -> &str {
        &self.hear.audio_location.job_id.0
    }

    fn opened(&self) -> Result<Part, Failure> {
        let (boundary, backend) = (self.boundary(), &self.hear.backend);
        let mut body = Vec::new();
        for (name, value) in [
            ("model", backend.model_name.0.as_str()),
            ("language", backend.language.0.as_str()),
            ("prompt", backend.instruction.0.as_str()),
            ("response_format", "json"),
        ] {
            if !value.is_empty() {
                write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                    .map_err(unconnected)?;
            }
        }
        write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"recording.ogg\"\r\nContent-Type: audio/ogg\r\n\r\n")
            .map_err(unconnected)?;
        let mut part = Part {
            body: PacketWriter::new(body),
            position: 0,
            last: None,
        };
        let mut head = self.head.clone();
        // The first part leaves out what the recording itself leaves out.
        if self.position != 0 {
            let settling: u64 = self.settling.iter().map(|(_, positions)| positions).sum();
            let settling = u16::try_from(settling).map_err(|_| Failure::AudioUnreadable)?;
            head.get_mut(LEFT_OUT)
                .ok_or(Failure::AudioUnreadable)?
                .copy_from_slice(&settling.to_le_bytes());
        }
        part.write((head, 0), PacketWriteEndInfo::EndPage)?;
        part.write((self.tags.clone(), 0), PacketWriteEndInfo::EndPage)?;
        for (packet, positions) in &self.settling {
            part.packet(packet.clone(), *positions, 0)?;
        }
        Ok(part)
    }

    fn settled(&mut self, packet: Vec<u8>, positions: u64) {
        self.settling.push_back((packet, positions));
        let mut held: u64 = self.settling.iter().map(|(_, positions)| positions).sum();
        while let Some((_, first)) = self.settling.front()
            && held - first >= SETTLING
        {
            held -= first;
            self.settling.pop_front();
        }
    }

    fn phase(&self, phase: RetryPhase) {
        let time = self.position / (POSITION_RATE.0 as u64 / 1000);
        self.hear.progress(RetryProgress {
            backend_name_option: Some(self.hear.backend.backend_name.clone()),
            retry_phase: phase,
            transferred: Transferred(Milliseconds(i64::try_from(time).unwrap_or(i64::MAX))),
            completed_pieces: CompletedPieces(self.completed),
        });
    }

    fn ask(&self, body: &[u8]) -> Result<String, Failure> {
        let mut response = self
            .agent
            .post(&self.endpoint)
            .header("authorization", format!("Bearer {}", self.key))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={}", self.boundary()),
            )
            .send(body)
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
            .and_then(|answer| Some(answer["text"].as_str()?.to_owned()))
            .ok_or(Failure::ResponseMalformed)
    }
}

impl Taking for Asking<'_> {
    fn headers(&mut self, head: &[u8], tags: &[u8]) {
        self.head = head.to_vec();
        self.tags = tags.to_vec();
    }

    fn sound(&mut self, frame: Frame) -> Result<(), Failure> {
        let mut part = match self.part.take() {
            Some(part) => part,
            None => self.opened()?,
        };
        part.packet(frame.packet.clone(), frame.positions, frame.beyond)?;
        self.part = Some(part);
        self.position += frame.positions;
        self.settled(frame.packet, frame.positions);
        Ok(())
    }

    fn part(&mut self, audible: Audible) -> Result<(), Failure> {
        let Some(mut part) = self.part.take() else {
            return Ok(());
        };
        if let Some(last) = part.last.take() {
            part.write(last, PacketWriteEndInfo::EndStream)?;
        }
        let mut body = part.body.into_inner();
        write!(body, "\r\n--{}--\r\n", self.boundary()).map_err(unconnected)?;
        self.phase(RetryPhase::WaitingForText);
        let text = self.ask(&body)?;
        if text.trim().is_empty() {
            self.empty_audible_part |= audible.0;
        } else {
            self.texts.push(text);
        }
        self.completed += 1;
        self.phase(RetryPhase::Sending);
        Ok(())
    }

    fn end(&mut self, audible: Audible) -> Result<(), Failure> {
        self.part(audible)
    }
}

fn unanswered(error: ureq::Error) -> Failure {
    match error {
        ureq::Error::Timeout(_) => Failure::DeadlineReached,
        error => unconnected(error),
    }
}
