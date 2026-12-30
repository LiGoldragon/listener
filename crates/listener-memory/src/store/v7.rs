//! The 5.0.4 Matrix kept audio and text, but not duration or failure reasons.
use crate::{state, state_v7};
use matrix_engine::{Decision, MatrixDefinition, MatrixVersion, SchemaHash, UpgradeFrom};
use std::convert::Infallible;

impl MatrixDefinition for state_v7::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(7)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v7")
    }
}

impl UpgradeFrom<state_v7::Record> for state::Record {
    type Refusal = Infallible;

    fn upgrade_from(old: state_v7::Record) -> Decision<Self, Infallible> {
        Decision::Ready(Self {
            configuration: old.configuration,
            delivery_claim: state::DeliveryClaim(old.delivery_claim.0),
            repeat_limit_option: None,
            hearing_rules: super::defaults::hearing_rules(),
            waiting_sound: super::defaults::waiting_sound(),
            continuity: super::defaults::continuity(),
            job_vector: old
                .job_vector
                .into_iter()
                .map(|job| state::Job {
                    job_id: job.job_id,
                    moment: job.moment,
                    state: job.state,
                    delivery: job.delivery,
                    sequence: job.sequence,
                    backend_name_vector: job.backend_name_vector,
                    transcript_vector: job.transcript_vector,
                    audio: match job.audio {
                        state_v7::Audio::Directory(directory) => state::Audio::Directory(directory),
                        state_v7::Audio::Erased => state::Audio::Erased,
                    },
                    imported_text: state::ImportedText(job.imported_text.0),
                    milliseconds_option: None,
                    failed_try_vector: Vec::new(),
                    legacy_try_vector: Vec::new(),
                    quality_warning_vector: Vec::new(),
                })
                .collect(),
        })
    }
}
