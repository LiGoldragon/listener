//! Fresh Listener state and serialized durable operations on the Matrix engine;
//! no external effects.
#![forbid(unsafe_code)]

// Generated wire variants carry complete snapshots and must retain their layout.
#[allow(clippy::large_enum_variant)]
#[path = "generated/operations.rs"]
pub mod operations;
#[path = "generated/state.rs"]
pub mod state;
#[path = "generated/state_v7.rs"]
mod state_v7;
#[path = "generated/state_v8.rs"]
mod state_v8;
#[path = "generated/state_v9.rs"]
mod state_v9;
mod store;
mod transition;

use listener_library::{Configuration, JobId};
use operations::{Committed, Execution};
pub use store::{Memory, MemoryDefinition};

/// The store, in the directory the Nexus is started in.
pub const STORE: &str = "./listener.matrix";

#[derive(Debug)]
pub enum Error {
    Storage(matrix_engine::Error),
    File(std::io::Error),
    MissingStore,
    UnrecognizedStore,
    TruncatedStore {
        path: std::path::PathBuf,
        bytes: u64,
        required: u64,
    },
    StoreAlreadyExists,
    Poisoned,
    MissingRecord,
    MissingIdentity,
    DuplicateJob(JobId),
    NoSuchJob(JobId),
    WrongState(JobId),
    InvalidConfiguration,
    UnknownBackend(listener_library::BackendName),
    /// The engine could not carry the stored record into this format.
    UpgradeFailed(matrix_engine::StorageFailure),
}
impl From<matrix_engine::Error> for Error {
    fn from(error: matrix_engine::Error) -> Self {
        Self::Storage(error)
    }
}
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::File(error)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TruncatedStore {
                path,
                bytes,
                required,
            } => write!(
                formatter,
                "Listener store {} is truncated: {bytes} bytes, at least {required} required. It was not changed. Keep this file and restore a complete backup before restarting Listener.",
                path.display()
            ),
            other => std::fmt::Debug::fmt(other, formatter),
        }
    }
}
impl std::error::Error for Error {}

/// Makes a store that is not there, with its first record.
pub trait CreatingMemory {
    fn create(self, configuration: Configuration) -> Result<Memory, Error>;
}
/// Opens the configured existing Memory; the persisted configuration is authoritative.
pub trait OpeningMemory {
    fn open(self) -> Result<Memory, Error>;
}
/// Serializes state transformation, durable commit and returned change data.
pub trait ExecutingMemory {
    fn execute(&mut self, execution: Execution) -> Result<Committed, Error>;
}
/// Reads a transaction-owned snapshot without retaining another authority.
pub trait InspectingMemory {
    fn inspect(&self) -> Result<state::Record, Error>;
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
pub trait ViewingJob {
    fn text(&self) -> Option<&listener_library::Text>;
    fn ready(&self) -> Option<listener_library::Ready>;
    fn terminal(&self) -> bool;
    fn status(&self) -> listener_library::JobState;
}
/// Configuration replacement and backend-reference integrity.
pub(crate) trait ApplyingConfiguration {
    fn apply(&mut self, set: &meta_signal_listener::Set) -> Result<(), Error>;
}
