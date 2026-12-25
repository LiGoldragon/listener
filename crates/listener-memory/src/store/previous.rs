//! The record of format 5, as Listener 1.6 wrote it, and the record it becomes.
//! Everything is kept but the words and the budget for reading text, which the
//! Nexus no longer holds.
use crate::state;
use listener_library::*;
use matrix_engine::{Decision, MatrixDefinition, MatrixVersion, SchemaHash, UpgradeFrom};
use rkyv::{Archive, Deserialize, Serialize};
use std::convert::Infallible;

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Record {
    pub job_vector: Vec<Job>,
    pub configuration: PreviousConfiguration,
    pub delivery_claim: state::DeliveryClaim,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Job {
    pub job_id: JobId,
    pub moment: Moment,
    pub state: State,
    pub delivery: Delivery,
    pub backend_name_vector: Vec<BackendName>,
    pub transcript_vector: Vec<Transcript>,
    pub try_vector: Vec<Try>,
    pub handing_option: Option<Handing>,
    pub audio: state::Audio,
    pub live_location_option: Option<LiveLocation>,
    pub recording_settings: RecordingSettings,
    pub imported_text: state::ImportedText,
    /// The words were the last of a job's settings.
    pub job_settings_option: Option<(state::JobSettings, Wording)>,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct PreviousConfiguration {
    pub backend_vector: Vec<Backend>,
    pub order: Order,
    pub delivery: Delivery,
    pub retranscription_delivery: RetranscriptionDelivery,
    pub sequence: Sequence,
    pub audio_kept: AudioKept,
    pub text_kept: TextKept,
    pub term_vector: Vec<Term>,
    pub kilobits: Kilobits,
    pub source: Source,
    pub history_length: HistoryLength,
    pub paste_program: PasteProgram,
    pub copy_program: CopyProgram,
    pub secret_program: SecretProgram,
    pub audio_directory: AudioDirectory,
    pub live_directory: LiveDirectory,
    pub segmenting: Segmenting,
    pub stall: Stall,
    pub reopenings: Reopenings,
    pub start_deadline: StartDeadline,
    pub desktop_deadline: DesktopDeadline,
    /// How many nodes a text was read to, and how deep.
    pub budget: (i64, i64),
    pub recording_settings: RecordingSettings,
    pub wording: Wording,
}

/// The application's name and the 54 phrases, in the room they took.
#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Wording {
    pub application_name: String,
    pub phrases: [Vec<Part>; 54],
}
#[derive(Archive, Serialize, Deserialize, Clone)]
pub enum Part {
    Said(String),
    JobSlot,
    BackendSlot,
    FailureSlot,
    DetailSlot,
    StatusSlot,
}

impl MatrixDefinition for Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(5)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v5")
    }
}

impl UpgradeFrom<Record> for state::Record {
    type Refusal = Infallible;

    fn upgrade_from(before: Record) -> Decision<Self, Infallible> {
        let configuration = before.configuration;
        Decision::Ready(Self {
            job_vector: before
                .job_vector
                .into_iter()
                .map(state::Job::from)
                .collect(),
            configuration: Configuration {
                backend_vector: configuration.backend_vector,
                order: configuration.order,
                delivery: configuration.delivery,
                retranscription_delivery: configuration.retranscription_delivery,
                sequence: configuration.sequence,
                audio_kept: configuration.audio_kept,
                text_kept: configuration.text_kept,
                term_vector: configuration.term_vector,
                kilobits: configuration.kilobits,
                source: configuration.source,
                history_length: configuration.history_length,
                paste_program: configuration.paste_program,
                copy_program: configuration.copy_program,
                secret_program: configuration.secret_program,
                audio_directory: configuration.audio_directory,
                live_directory: configuration.live_directory,
                segmenting: configuration.segmenting,
                stall: configuration.stall,
                reopenings: configuration.reopenings,
                start_deadline: configuration.start_deadline,
                desktop_deadline: configuration.desktop_deadline,
                recording_settings: configuration.recording_settings,
            },
            delivery_claim: before.delivery_claim,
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
            backend_name_vector: job.backend_name_vector,
            transcript_vector: job.transcript_vector,
            try_vector: job.try_vector,
            handing_option: job.handing_option,
            audio: job.audio,
            live_location_option: job.live_location_option,
            recording_settings: job.recording_settings,
            imported_text: job.imported_text,
            job_settings_option: job.job_settings_option.map(|(settings, _)| settings),
        }
    }
}
