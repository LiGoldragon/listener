//! Fresh Listener state and serialized durable operations on the Matrix engine;
//! no external effects.
#![forbid(unsafe_code)]

// Generated wire variants carry complete snapshots and must retain their layout.
#[allow(clippy::large_enum_variant)]
#[path = "generated/operations.rs"]
pub mod operations;
// 1.1.0's `OpusFrameDuration` arms all end in `Milliseconds`; the frozen names stay.
#[allow(clippy::enum_variant_names)]
#[path = "generated/previous.rs"]
mod previous;
// 1.2's store types, frozen; what 1.2 kept as 1.1.0 did is 1.1.0's.
#[path = "generated/previous_1_2.rs"]
mod previous_1_2;
// 1.3's store types, frozen: the recording settings before the level interval.
#[path = "generated/previous_1_3.rs"]
mod previous_1_3;
// 1.4's store types, frozen: the failures, wording and configuration before
// the nothing-heard failure and the retranscription delivery.
#[path = "generated/previous_1_4.rs"]
mod previous_1_4;
// 1.5's store types, frozen: format 4 before the job snapshot field.
#[path = "generated/previous_1_5.rs"]
mod previous_1_5;
#[path = "generated/state.rs"]
pub mod state;
mod store;
mod transition;

use listener_library::{Configuration, JobId};
use operations::{Committed, Execution};
use std::path::PathBuf;
pub use store::{Memory, MemoryDefinition};

#[derive(Debug)]
pub enum Error {
    Storage(matrix_engine::Error),
    Kernel(matrix_engine::StorageKernelError),
    File(std::io::Error),
    MissingStore,
    StoreAlreadyExists,
    StoreNotRegular,
    /// Another open or create holds the store's directory.
    StoreHeld,
    /// An open was refused for `open`, and removing the copy it left refused
    /// for `cleanup`.
    CleanupFailed {
        open: Box<Error>,
        cleanup: std::io::Error,
    },
    Poisoned,
    MissingRecord,
    MissingIdentity,
    DuplicateJob(JobId),
    NoSuchJob(JobId),
    WrongState(JobId),
    InvalidConfiguration,
    UnknownBackend(listener_library::BackendName),
    /// The words 1.2.0 showed, frozen beside the upgrade, did not decode.
    WordingUnreadable,
    /// The level interval an upgraded store takes, frozen beside the upgrade,
    /// did not decode.
    LevelUnreadable,
    /// The retranscription delivery an upgraded store takes, frozen beside the
    /// upgrade, did not decode.
    RetranscriptionUnreadable,
    /// The words of nothing heard an upgraded store takes, frozen beside the
    /// upgrade, did not decode.
    NothingHeardUnreadable,
    /// The engine could not carry the 1.2, 1.3 or 1.4 record into this format.
    UpgradeFailed(matrix_engine::StorageFailure),
}
impl From<matrix_engine::Error> for Error {
    fn from(error: matrix_engine::Error) -> Self {
        Self::Storage(error)
    }
}
impl From<matrix_engine::StorageKernelError> for Error {
    fn from(error: matrix_engine::StorageKernelError) -> Self {
        Self::Kernel(error)
    }
}
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::File(error)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, formatter)
    }
}
impl std::error::Error for Error {}

/// Creates the initial record before installing a fresh database at its final path.
pub trait CreatingMemory {
    fn create(self, configuration: Configuration) -> Result<Memory, Error>;
}
/// Opens the configured existing Memory; the persisted configuration is authoritative.
pub trait OpeningMemory {
    fn open(self) -> Result<Memory, Error>;
}
/// Serializes state transformation, durable commit and returned change data.
pub trait ExecutingMemory {
    fn execute(&self, execution: Execution) -> Result<Committed, Error>;
}
/// Reads a transaction-owned snapshot without retaining another authority.
pub trait InspectingMemory {
    fn inspect(&self) -> Result<state::Record, Error>;
    fn path(&self) -> Result<PathBuf, Error>;
}
/// Validates configured references and recording ranges before a mutation.
pub trait ValidatingConfiguration {
    fn validate(&self) -> Result<(), Error>;
}
/// Applies one pure operation; persistence is the Memory handle's role.
pub(crate) trait Transitioning {
    fn transition(&mut self, execution: &Execution) -> Result<operations::Output, Error>;
    fn next(&mut self) -> operations::Next;
}
/// A job's retained text and status, independent of its audio lifetime.
pub(crate) trait ViewingJob {
    fn text(&self) -> Option<&listener_library::Text>;
    fn ready(&self) -> Option<listener_library::Ready>;
    fn terminal(&self) -> bool;
    fn status(&self) -> listener_library::JobState;
}
/// Configuration replacement and backend-reference integrity.
pub(crate) trait ApplyingConfiguration {
    fn apply(&mut self, set: &meta_signal_listener::Set) -> Result<(), Error>;
}
