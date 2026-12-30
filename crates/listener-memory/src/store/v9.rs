//! The stores of 5.2 held a part length and a session length only where one had been set.
use crate::{state, state_v9};
use matrix_engine::{Decision, MatrixDefinition, MatrixVersion, SchemaHash, UpgradeFrom};
use std::convert::Infallible;

impl MatrixDefinition for state_v9::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(9)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v9")
    }
}

impl UpgradeFrom<state_v9::Record> for state::Record {
    type Refusal = Infallible;

    fn upgrade_from(old: state_v9::Record) -> Decision<Self, Infallible> {
        Decision::Ready(Self {
            configuration: old.configuration,
            delivery_claim: state::DeliveryClaim(old.delivery_claim.0),
            repeat_limit_option: old.repeat_limit_option,
            continuity: super::defaults::completed(old.continuity),
            hearing_rules: super::defaults::hearing_rules(),
            waiting_sound: super::defaults::waiting_sound(),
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
                        state_v9::Audio::Directory(directory) => state::Audio::Directory(directory),
                        state_v9::Audio::Erased => state::Audio::Erased,
                    },
                    imported_text: state::ImportedText(job.imported_text.0),
                    milliseconds_option: job.milliseconds_option,
                    failed_try_vector: job.failed_try_vector,
                    legacy_try_vector: job.legacy_try_vector,
                    quality_warning_vector: job.quality_warning_vector,
                })
                .collect(),
        })
    }
}
