//! The record of format 6, as Listener 1.8 and 1.9 wrote it, and the record it
//! becomes. Failed attempts keep their original cause and backend. Obsolete
//! settings are interpreted as in the prior upgrade.
use crate::state;
use listener_library::{
    AudioDirectory, AudioKept, BackendName, Chunk, Configuration, Delivery, DesktopDeadline,
    HistoryLength, Instruction, JobId, Kilobits, Language, ModelName, Moment, Order,
    RecordingSettings, RetranscriptionDelivery, SampleRate, SecretEntry, Sequence, ServiceAddress,
    Source, Stall, StartDeadline, State, Term, Text, TextKept, Timeout,
};
use matrix_engine::{Decision, MatrixDefinition, MatrixVersion, SchemaHash, UpgradeFrom};
use nexus::Unobserved;
use rkyv::{Archive, Deserialize, Serialize};
use std::convert::Infallible;

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Record {
    pub jobs: Vec<Job>,
    pub settings: Settings,
    pub delivery_claim: state::DeliveryClaim,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Job {
    pub job_id: JobId,
    pub moment: Moment,
    pub state: State,
    pub delivery: Delivery,
    pub backend_names: Vec<BackendName>,
    pub transcripts: Vec<Transcript>,
    pub tries: Vec<Try>,
    pub handing: Option<Handing>,
    pub audio: state::Audio,
    /// The directory and the job of its raw file.
    pub live_location: Option<(String, JobId)>,
    pub recording_settings: RecordingSettings,
    pub imported_text: state::ImportedText,
    pub job_settings: Option<JobSettings>,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Transcript {
    pub backend_name: BackendName,
    pub provider_id: Option<String>,
    pub text: Text,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct JobSettings {
    pub backends: Vec<Backend>,
    pub terms: Vec<Term>,
    pub segmenting: Segmenting,
    pub stall: Stall,
    pub reopenings: i64,
    pub secret_program: String,
    pub sequence: Sequence,
    pub paste_program: String,
    pub copy_program: String,
    pub desktop_deadline: DesktopDeadline,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Settings {
    pub backends: Vec<Backend>,
    pub order: Order,
    pub delivery: Delivery,
    pub retranscription_delivery: RetranscriptionDelivery,
    pub sequence: Sequence,
    pub audio_kept: AudioKept,
    pub text_kept: TextKept,
    pub terms: Vec<Term>,
    pub kilobits: Kilobits,
    pub source: Source,
    pub history_length: HistoryLength,
    pub paste_program: String,
    pub copy_program: String,
    pub secret_program: String,
    pub audio_directory: AudioDirectory,
    pub live_directory: String,
    pub segmenting: Segmenting,
    pub stall: Stall,
    pub reopenings: i64,
    pub start_deadline: StartDeadline,
    pub desktop_deadline: DesktopDeadline,
    pub recording_settings: RecordingSettings,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Segmenting {
    pub quiet: i64,
    pub pause: i64,
    pub longest: i64,
    pub joiner: String,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Backend {
    pub backend_name: BackendName,
    pub protocol: Protocol,
    pub service_address: ServiceAddress,
    pub model_name: ModelName,
    pub secret_entry: SecretEntry,
    pub language: Language,
    pub instruction: Instruction,
    pub timeout: Timeout,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub enum Protocol {
    OpenAiTranscription,
    Gemini,
    OpenAiRealtimeTranscription(Streaming),
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Streaming {
    pub sample_rate: SampleRate,
    pub chunk: Chunk,
    pub shortest: i64,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub enum Handing {
    Pasted,
    Copied,
    Kept,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Try {
    pub backend_name: BackendName,
    pub failing: Failing,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub enum Failing {
    Failure(Failure),
    Unobserved(Unobserved),
}

pub use signal_listener::LegacyFailure as Failure;

impl MatrixDefinition for Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(6)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v6")
    }
}

impl UpgradeFrom<Record> for state::Record {
    type Refusal = Infallible;

    fn upgrade_from(before: Record) -> Decision<Self, Infallible> {
        let settings = before.settings;
        let backend_vector: Vec<_> = (settings.backends.into_iter())
            .filter_map(Backend::upgraded)
            .collect();
        let mut order = settings.order;
        order
            .0
            .retain(|name| backend_vector.iter().any(|kept| &kept.backend_name == name));
        Decision::Ready(Self {
            job_vector: before.jobs.into_iter().map(state::Job::from).collect(),
            configuration: Configuration {
                backend_vector,
                order,
                delivery: settings.delivery,
                retranscription_delivery: settings.retranscription_delivery,
                sequence: settings.sequence,
                audio_kept: settings.audio_kept,
                text_kept: settings.text_kept,
                term_vector: settings.terms,
                kilobits: settings.kilobits,
                source: settings.source,
                history_length: settings.history_length,
                audio_directory: settings.audio_directory,
                stall: settings.stall,
                start_deadline: settings.start_deadline,
                desktop_deadline: settings.desktop_deadline,
                recording_settings: settings.recording_settings,
            },
            delivery_claim: before.delivery_claim,
            continuity: super::defaults::continuity(),
            repeat_limit_option: None,
            hearing_rules: super::defaults::hearing_rules(),
            waiting_sound: super::defaults::waiting_sound(),
        })
    }
}

impl Backend {
    fn upgraded(self) -> Option<listener_library::Backend> {
        use listener_library::Protocol as Current;
        Some(listener_library::Backend {
            backend_name: self.backend_name,
            protocol: match self.protocol {
                Protocol::OpenAiTranscription => Current::OpenAiTranscription,
                Protocol::Gemini => return None,
                Protocol::OpenAiRealtimeTranscription(streaming) => {
                    Current::OpenAiRealtimeTranscription(listener_library::Streaming {
                        sample_rate: streaming.sample_rate,
                        chunk: streaming.chunk,
                    })
                }
            },
            service_address: self.service_address,
            model_name: self.model_name,
            secret_entry: self.secret_entry,
            language: self.language,
            instruction: self.instruction,
            timeout: self.timeout,
        })
    }
}

impl From<Job> for state::Job {
    fn from(job: Job) -> Self {
        Self {
            job_id: job.job_id,
            moment: job.moment,
            state: job.state,
            delivery: job.delivery,
            sequence: (job.job_settings).map_or(Sequence::AsReady, |settings| settings.sequence),
            backend_name_vector: job.backend_names,
            transcript_vector: (job.transcripts.into_iter())
                .map(|transcript| listener_library::Transcript {
                    backend_name: transcript.backend_name,
                    text: transcript.text,
                })
                .collect(),
            audio: job.audio,
            imported_text: job.imported_text,
            milliseconds_option: None,
            failed_try_vector: Vec::new(),
            legacy_try_vector: job.tries.into_iter().map(Try::kept).collect(),
            quality_warning_vector: Vec::new(),
        }
    }
}

impl Try {
    fn kept(self) -> signal_listener::LegacyTry {
        use nexus::Rejection;
        use signal_listener::LegacyReason;
        let legacy_reason = match self.failing {
            Failing::Failure(reason) => LegacyReason::Failure(reason),
            Failing::Unobserved(Unobserved::Unsubmitted) => LegacyReason::Unsubmitted,
            Failing::Unobserved(Unobserved::Unanswered) => LegacyReason::Unanswered,
            Failing::Unobserved(Unobserved::Rejection(Rejection::Unadmitted)) => {
                LegacyReason::Unadmitted
            }
            Failing::Unobserved(Unobserved::Rejection(Rejection::Undecodable)) => {
                LegacyReason::Undecodable
            }
        };
        signal_listener::LegacyTry {
            backend_name: self.backend_name,
            legacy_reason,
        }
    }
}
