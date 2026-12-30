//! The format-5 envelope adds words and a text budget around the format-6
//! shapes. It is read directly and then interpreted by the same conversion.
use super::previous;
use crate::state;
use listener_library::{
    AudioDirectory, AudioKept, BackendName, Delivery, DesktopDeadline, HistoryLength, JobId,
    Kilobits, Moment, Order, RecordingSettings, RetranscriptionDelivery, Sequence, Source, Stall,
    StartDeadline, State, Term, TextKept,
};
use matrix_engine::{Decision, MatrixDefinition, MatrixVersion, SchemaHash, UpgradeFrom};
use rkyv::{Archive, Deserialize, Serialize};
use std::convert::Infallible;

#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Record {
    jobs: Vec<Job>,
    settings: Settings,
    delivery_claim: state::DeliveryClaim,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
struct Job {
    job_id: JobId,
    moment: Moment,
    state: State,
    delivery: Delivery,
    backend_names: Vec<BackendName>,
    transcripts: Vec<previous::Transcript>,
    tries: Vec<previous::Try>,
    handing: Option<previous::Handing>,
    audio: state::Audio,
    live_location: Option<(String, JobId)>,
    recording_settings: RecordingSettings,
    imported_text: state::ImportedText,
    job_settings: Option<(previous::JobSettings, Wording)>,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
struct Settings {
    backends: Vec<previous::Backend>,
    order: Order,
    delivery: Delivery,
    retranscription_delivery: RetranscriptionDelivery,
    sequence: Sequence,
    audio_kept: AudioKept,
    text_kept: TextKept,
    terms: Vec<Term>,
    kilobits: Kilobits,
    source: Source,
    history_length: HistoryLength,
    paste_program: String,
    copy_program: String,
    secret_program: String,
    audio_directory: AudioDirectory,
    live_directory: String,
    segmenting: previous::Segmenting,
    stall: Stall,
    reopenings: i64,
    start_deadline: StartDeadline,
    desktop_deadline: DesktopDeadline,
    budget: (i64, i64),
    recording_settings: RecordingSettings,
    wording: Wording,
}

#[derive(Archive, Serialize, Deserialize, Clone)]
struct Wording {
    application_name: String,
    phrases: [Vec<Part>; 54],
}

#[derive(Archive, Serialize, Deserialize, Clone)]
enum Part {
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

    fn upgrade_from(old: Record) -> Decision<Self, Infallible> {
        let settings = old.settings;
        Self::upgrade_from(previous::Record {
            jobs: old
                .jobs
                .into_iter()
                .map(|job| previous::Job {
                    job_id: job.job_id,
                    moment: job.moment,
                    state: job.state,
                    delivery: job.delivery,
                    backend_names: job.backend_names,
                    transcripts: job.transcripts,
                    tries: job.tries,
                    handing: job.handing,
                    audio: job.audio,
                    live_location: job.live_location,
                    recording_settings: job.recording_settings,
                    imported_text: job.imported_text,
                    job_settings: job.job_settings.map(|(settings, _)| settings),
                })
                .collect(),
            settings: previous::Settings {
                backends: settings.backends,
                order: settings.order,
                delivery: settings.delivery,
                retranscription_delivery: settings.retranscription_delivery,
                sequence: settings.sequence,
                audio_kept: settings.audio_kept,
                text_kept: settings.text_kept,
                terms: settings.terms,
                kilobits: settings.kilobits,
                source: settings.source,
                history_length: settings.history_length,
                paste_program: settings.paste_program,
                copy_program: settings.copy_program,
                secret_program: settings.secret_program,
                audio_directory: settings.audio_directory,
                live_directory: settings.live_directory,
                segmenting: settings.segmenting,
                stall: settings.stall,
                reopenings: settings.reopenings,
                start_deadline: settings.start_deadline,
                desktop_deadline: settings.desktop_deadline,
                recording_settings: settings.recording_settings,
            },
            delivery_claim: old.delivery_claim,
        })
    }
}
