//! The one supported Listener store upgrade.
//!
//! These archived types name only the two containers whose layout changed in
//! schema 2. Their leaves remain the public Listener value types, so the old
//! state shape is kept in one small, reviewable place instead of copying the
//! generated library and Memory vocabularies.

use super::{SCHEMA, StagedMemory, StagingMemory};
use crate::{Error, ValidatingConfiguration, state};
use listener_library as current;
use rkyv::{Archive, Deserialize, Serialize};
use std::{fs::File, path::Path};

pub(super) const PREVIOUS_SCHEMA: memory::Schema = memory::Schema {
    version: memory::SchemaVersion::new(1),
};

#[derive(Archive, Serialize, Deserialize)]
enum Protocol {
    OpenAiTranscription,
    Gemini,
    OpenAiRealtimeTranscription,
}

#[derive(Archive, Serialize, Deserialize)]
struct Backend {
    backend_name: current::BackendName,
    protocol: Protocol,
    service_address: current::ServiceAddress,
    model_name: current::ModelName,
    secret_entry: current::SecretEntry,
    language: current::Language,
    instruction: current::Instruction,
    timeout: current::Timeout,
}

#[derive(Archive, Serialize, Deserialize)]
struct Configuration {
    backend_vector: Vec<Backend>,
    order: current::Order,
    delivery: current::Delivery,
    sequence: current::Sequence,
    audio_kept: current::AudioKept,
    text_kept: current::TextKept,
    term_vector: Vec<current::Term>,
    kilobits: current::Kilobits,
    source: current::Source,
    history_length: current::HistoryLength,
    paste_program: current::PasteProgram,
    copy_program: current::CopyProgram,
    secret_program: current::SecretProgram,
    audio_directory: current::AudioDirectory,
    budget: current::Budget,
    recording_settings: current::RecordingSettings,
}

#[derive(Archive, Serialize, Deserialize)]
struct DeliveryClaim(Option<current::JobId>);

#[derive(Archive, Serialize, Deserialize)]
struct ImportedText(Option<current::Text>);

#[derive(Archive, Serialize, Deserialize)]
enum Audio {
    Kept(current::Directory),
    Erased,
}

#[derive(Archive, Serialize, Deserialize)]
struct Job {
    job_id: current::JobId,
    moment: current::Moment,
    state: current::State,
    delivery: current::Delivery,
    backend_name_vector: Vec<current::BackendName>,
    transcript_vector: Vec<current::Transcript>,
    try_vector: Vec<current::Try>,
    handing_option: Option<current::Handing>,
    audio: Audio,
    recording_settings: current::RecordingSettings,
    imported_text: ImportedText,
}

#[derive(Archive, Serialize, Deserialize)]
struct Record {
    job_vector: Vec<Job>,
    configuration: Configuration,
    delivery_claim: DeliveryClaim,
}

/// Values needed only once, when a schema-1 store first learns the live
/// vocabulary. They are deployment data rather than behavior embedded in the
/// upgrade. Once stored, every value is changed through ordinary Configure.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct UpgradeProfile {
    streaming_sample_rate: i64,
    streaming_chunk_milliseconds: i64,
    streaming_shortest_milliseconds: i64,
    quiet_decibels: i64,
    pause_milliseconds: i64,
    longest_seconds: i64,
    joiner: String,
    stall_seconds: i64,
    reopenings: i64,
    start_deadline_seconds: i64,
    desktop_deadline_seconds: i64,
}

impl UpgradeProfile {
    fn packaged() -> Result<Self, Error> {
        serde_json::from_str(include_str!("upgrade-1-2.json")).map_err(|_| invalid_profile())
    }

    fn streaming(&self) -> current::Streaming {
        current::Streaming {
            sample_rate: current::SampleRate(self.streaming_sample_rate),
            chunk: current::Chunk(current::Milliseconds(self.streaming_chunk_milliseconds)),
            shortest: current::Shortest(current::Milliseconds(
                self.streaming_shortest_milliseconds,
            )),
        }
    }

    fn segmenting(&self) -> current::Segmenting {
        current::Segmenting {
            quiet: current::Quiet(current::Decibels(self.quiet_decibels)),
            pause: current::Pause(current::Milliseconds(self.pause_milliseconds)),
            longest: current::Longest(current::Seconds(self.longest_seconds)),
            joiner: current::Joiner(current::Text(self.joiner.clone())),
        }
    }
}

fn invalid_profile() -> Error {
    Error::File(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "the packaged Listener schema-1-to-2 upgrade profile is invalid",
    ))
}

impl Protocol {
    fn upgrade(self, profile: &UpgradeProfile) -> current::Protocol {
        match self {
            Self::OpenAiTranscription => current::Protocol::OpenAiTranscription,
            Self::Gemini => current::Protocol::Gemini,
            Self::OpenAiRealtimeTranscription => {
                current::Protocol::OpenAiRealtimeTranscription(profile.streaming())
            }
        }
    }
}

impl Backend {
    fn upgrade(self, profile: &UpgradeProfile) -> current::Backend {
        current::Backend {
            backend_name: self.backend_name,
            protocol: self.protocol.upgrade(profile),
            service_address: self.service_address,
            model_name: self.model_name,
            secret_entry: self.secret_entry,
            language: self.language,
            instruction: self.instruction,
            timeout: self.timeout,
        }
    }
}

impl Configuration {
    fn upgrade(self, profile: &UpgradeProfile) -> current::Configuration {
        let live_directory = current::LiveDirectory(self.audio_directory.0.clone());
        current::Configuration {
            backend_vector: self
                .backend_vector
                .into_iter()
                .map(|backend| backend.upgrade(profile))
                .collect(),
            order: self.order,
            delivery: self.delivery,
            sequence: self.sequence,
            audio_kept: self.audio_kept,
            text_kept: self.text_kept,
            term_vector: self.term_vector,
            kilobits: self.kilobits,
            source: self.source,
            history_length: self.history_length,
            paste_program: self.paste_program,
            copy_program: self.copy_program,
            secret_program: self.secret_program,
            audio_directory: self.audio_directory,
            live_directory,
            segmenting: profile.segmenting(),
            stall: current::Stall(current::Seconds(profile.stall_seconds)),
            reopenings: current::Reopenings(profile.reopenings),
            start_deadline: current::StartDeadline(current::Seconds(
                profile.start_deadline_seconds,
            )),
            desktop_deadline: current::DesktopDeadline(current::Seconds(
                profile.desktop_deadline_seconds,
            )),
            budget: self.budget,
            recording_settings: self.recording_settings,
        }
    }
}

impl Record {
    fn upgrade(self, profile: &UpgradeProfile) -> state::Record {
        state::Record {
            job_vector: self
                .job_vector
                .into_iter()
                .map(|job| state::Job {
                    job_id: job.job_id,
                    moment: job.moment,
                    state: job.state,
                    delivery: job.delivery,
                    backend_name_vector: job.backend_name_vector,
                    transcript_vector: job.transcript_vector,
                    try_vector: job.try_vector,
                    handing_option: job.handing_option,
                    audio: match job.audio {
                        Audio::Kept(directory) => state::Audio::Kept(directory),
                        Audio::Erased => state::Audio::Erased,
                    },
                    live_location_option: None,
                    recording_settings: job.recording_settings,
                    imported_text: state::ImportedText(job.imported_text.0),
                })
                .collect(),
            configuration: self.configuration.upgrade(profile),
            delivery_claim: state::DeliveryClaim(self.delivery_claim.0),
        }
    }
}

pub(super) fn upgrade(
    path: &Path,
    table_name: &'static str,
    record_key: &str,
) -> Result<(), Error> {
    let profile = UpgradeProfile::packaged()?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or(Error::StoreNotRegular)?;
    let name = path.file_name().ok_or(Error::StoreNotRegular)?;

    // Memory's current kernel exposes schema opening as a write-capable handle.
    // Inspect a private snapshot so an invalid schema-1 record cannot cause even
    // a no-op database transaction against the authoritative file.
    let snapshot_directory = tempfile::tempdir_in(parent)?;
    let snapshot_path = snapshot_directory.path().join(name);
    std::fs::copy(path, &snapshot_path)?;
    let previous = memory::Memory::open_with_schema(&snapshot_path, &PREVIOUS_SCHEMA)?;
    let old_table = memory::Table::<&str, Record>::new(table_name);
    let old = previous
        .read(|transaction| old_table.get(transaction, record_key))?
        .ok_or(Error::MissingRecord)?;
    drop(previous);

    let upgraded = old.upgrade(&profile);
    upgraded.configuration.validate()?;

    let stage = StagedMemory::stage(parent, name)?;
    let database = memory::Memory::open_with_schema(&stage.path, &SCHEMA)?;
    let table = memory::Table::<&str, state::Record>::new(table_name);
    database.write(|transaction| table.insert(transaction, record_key, &upgraded))?;
    drop(database);
    File::open(&stage.path)?.sync_all()?;

    // The staging file is on the same filesystem. rename(2) therefore replaces
    // schema 1 with complete schema 2 as one namespace operation: after a crash,
    // the visible path is one whole version or the other, never a half-written DB.
    std::fs::rename(&stage.path, path)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}
