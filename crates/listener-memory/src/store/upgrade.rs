//! The one supported Listener store upgrade: the 1.1.0 store.
//!
//! 1.1.0 kept its state in the bare `memory` kernel, one table `listener`,
//! one row `state`, in the file `listener.memory`. The engine copies that file
//! to `listener.matrix` on open and leaves the table readable. The row is
//! decoded with the five types whose layout changed since (`previous`), then
//! converted by name into the current types.

use crate::previous;
use crate::state;
use listener_library as current;
use matrix_engine::StorageKernelTable;

/// The kernel table 1.1.0 wrote.
pub(super) const LEGACY_TABLE: &str = "listener";
/// The row 1.1.0 wrote in it.
pub(super) const LEGACY_KEY: &str = "state";

pub(super) const LEGACY: StorageKernelTable<&'static str, previous::Record> =
    StorageKernelTable::new(LEGACY_TABLE);

/// A value as 1.1.0 kept it, turned into the value the store keeps now.
pub(super) trait Upgrading {
    type Current;
    fn upgrade(self) -> Self::Current;
}

/// `Unanswered` is variant 1 there and variant 2 here, so it is converted by
/// name: the current types would read the old bytes as `Rejected`.
impl Upgrading for previous::Unobserved {
    type Current = nexus::Unobserved;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Unsubmitted => nexus::Unobserved::Unsubmitted,
            Self::Unanswered => nexus::Unobserved::Unanswered,
        }
    }
}

impl Upgrading for previous::Failing {
    type Current = current::Failing;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Failure(failure) => current::Failing::Failure(failure),
            Self::Unobserved(unobserved) => current::Failing::Unobserved(unobserved.upgrade()),
        }
    }
}

impl Upgrading for previous::Try {
    type Current = current::Try;
    fn upgrade(self) -> Self::Current {
        current::Try {
            backend_name: self.backend_name,
            failing: self.failing.upgrade(),
        }
    }
}

impl Upgrading for previous::Job {
    type Current = state::Job;
    fn upgrade(self) -> Self::Current {
        state::Job {
            job_id: self.job_id,
            moment: self.moment,
            state: self.state,
            delivery: self.delivery,
            backend_name_vector: self.backend_name_vector,
            transcript_vector: self.transcript_vector,
            try_vector: self
                .try_vector
                .into_iter()
                .map(Upgrading::upgrade)
                .collect(),
            handing_option: self.handing_option,
            audio: self.audio,
            live_location_option: self.live_location_option,
            recording_settings: self.recording_settings,
            imported_text: self.imported_text,
        }
    }
}

impl Upgrading for previous::Record {
    type Current = state::Record;
    fn upgrade(self) -> Self::Current {
        state::Record {
            job_vector: self
                .job_vector
                .into_iter()
                .map(Upgrading::upgrade)
                .collect(),
            configuration: self.configuration,
            delivery_claim: self.delivery_claim,
        }
    }
}
