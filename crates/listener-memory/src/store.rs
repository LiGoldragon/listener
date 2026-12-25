use crate::{
    CreatingMemory, Error, ExecutingMemory, InspectingMemory, OpeningMemory, Transitioning,
    ValidatingConfiguration, ViewingJob, operations, state,
};
use listener_library::Configuration;
use matrix_engine::{
    Engine, EngineOpen, EngineRecord, FamilyName, MatrixDefinition, MatrixUpgrades as _,
    MatrixVersion, QueryPlan, RecordKey, SchemaHash, SchemaVersion, TableDescriptor, TableName,
    TableReference, UpgradeOutcome,
};
use signal_listener::JobChange;
use std::{
    ffi::OsStr,
    fs::{self, File, TryLockError},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Mutex,
};

mod previous;

/// The kernel schema the file has held since 1.1.0. The kernel cannot restamp
/// it, so it stays 2 for good; the state evolves by its family instead.
const SCHEMA_VERSION: SchemaVersion = SchemaVersion::new(2);
/// The table the state family lives in, named when it was first kept; each
/// format of the family is upgraded in place, so the name stays.
const STATE_TABLE: TableName = TableName::new("listener_state_v1");
const STATE_FAMILY: &str = "listener-state";
const STATE_KEY: &str = "state";

/// The Matrix keeps one record, under one key.
impl EngineRecord for state::Record {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(STATE_KEY)
    }
}

/// The record since 1.8.0: no words, and no budget for reading text.
impl MatrixDefinition for state::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(6)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v6")
    }
}

/// The state family, with the format before it, which an open upgrades.
fn descriptor() -> TableDescriptor<state::Record> {
    TableDescriptor::new(
        STATE_TABLE,
        FamilyName::new(STATE_FAMILY),
        state::Record::schema_hash(),
    )
    .with_predecessor::<previous::Record>()
}

/// Component-owned database identity: the path of the Matrix file. A record of
/// the format before this one is upgraded when it is opened.
pub struct MemoryDefinition {
    pub path: PathBuf,
}
pub struct Memory {
    storage: Mutex<Storage>,
    _held: Held,
}
struct Storage {
    opened: Opened,
    path: PathBuf,
}

/// The store's parent directory, locked exclusively and without waiting, for
/// as long as this is held: the open or create that holds it is the only one
/// that may create, copy or remove the store's files.
struct Held {
    _directory: File,
}

trait Holding: Sized {
    /// Takes the lock on `parent`; a lock already held refuses with
    /// [`Error::StoreHeld`].
    fn on(parent: &Path) -> Result<Self, Error>;
}

impl Holding for Held {
    fn on(parent: &Path) -> Result<Self, Error> {
        let directory = File::open(parent)?;
        match directory.try_lock() {
            Ok(()) => Ok(Self {
                _directory: directory,
            }),
            Err(TryLockError::WouldBlock) => Err(Error::StoreHeld),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }
}

/// The engine opened at a path with the state family declared and registered.
struct Opened {
    engine: Engine,
    table: TableReference<state::Record>,
}

trait Opening: Sized {
    fn at(path: &Path) -> Result<Self, Error>;
}

impl Opening for Opened {
    fn at(path: &Path) -> Result<Self, Error> {
        let mut engine =
            Engine::open(EngineOpen::new(path, SCHEMA_VERSION).with_family(&descriptor()))?;
        let table = match engine.upgrade_table::<previous::Record, _>(descriptor()) {
            UpgradeOutcome::Upgraded(receipt) => receipt.table(),
            UpgradeOutcome::AlreadyCurrent(table) => table,
            UpgradeOutcome::Refused(refusal) => match *refusal.reason() {},
            UpgradeOutcome::Failed(failure) => return Err(Error::UpgradeFailed(failure)),
        };
        Ok(Self { engine, table })
    }
}

trait Reading {
    /// The state record, once one is asserted.
    fn state(&self) -> Result<Option<state::Record>, Error>;
}

impl Reading for Opened {
    fn state(&self) -> Result<Option<state::Record>, Error> {
        let snapshot = self
            .engine
            .match_records(QueryPlan::key(self.table, RecordKey::new(STATE_KEY)))?;
        match snapshot.records() {
            [] => Ok(None),
            [record] => Ok(Some(record.clone())),
            _ => Err(Error::MissingIdentity),
        }
    }
}

trait Asserting {
    /// Asserts the state record, once, in one atomic commit.
    fn assert(&self, record: state::Record) -> Result<(), Error>;
}

impl Asserting for Opened {
    fn assert(&self, record: state::Record) -> Result<(), Error> {
        let commit = self.engine.begin_atomic_commit().assert(self.table, record);
        self.engine.commit_atomic(commit)?;
        Ok(())
    }
}

struct StagedMemory {
    _directory: tempfile::TempDir,
    path: PathBuf,
}

trait StagingMemory {
    fn stage(parent: &Path, name: &OsStr) -> Result<Self, Error>
    where
        Self: Sized;
    fn stamp(&self) -> Result<Opened, Error>;
    fn publish(self, destination: &Path, parent: &Path) -> Result<(), Error>;
}

impl StagingMemory for StagedMemory {
    fn stage(parent: &Path, name: &OsStr) -> Result<Self, Error> {
        let directory = tempfile::tempdir_in(parent)?;
        let path = directory.path().join(name);
        Ok(Self {
            _directory: directory,
            path,
        })
    }

    fn stamp(&self) -> Result<Opened, Error> {
        Opened::at(&self.path)
    }

    fn publish(self, destination: &Path, parent: &Path) -> Result<(), Error> {
        File::open(&self.path)?.sync_all()?;
        match fs::hard_link(&self.path, destination) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                return Err(Error::StoreAlreadyExists);
            }
            Err(error) => return Err(error.into()),
        }
        File::open(parent)?.sync_all()?;
        Ok(())
    }
}

impl MemoryDefinition {
    /// The directory the store lives in.
    fn parent(&self) -> Result<&Path, Error> {
        self.path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .ok_or(Error::StoreNotRegular)
    }
}

impl CreatingMemory for MemoryDefinition {
    fn create(self, configuration: Configuration) -> Result<Memory, Error> {
        configuration.validate()?;
        let parent = self.parent()?.to_owned();
        fs::create_dir_all(&parent)?;
        let held = Held::on(&parent)?;
        match fs::symlink_metadata(&self.path) {
            Ok(_) => return Err(Error::StoreAlreadyExists),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let name = self.path.file_name().ok_or(Error::StoreNotRegular)?;
        let stage = StagedMemory::stage(&parent, name)?;
        let database = stage.stamp()?;
        database.assert(state::Record {
            job_vector: Vec::new(),
            configuration,
            delivery_claim: state::DeliveryClaim(None),
        })?;
        drop(database);
        stage.publish(&self.path, &parent)?;
        self.open_held(held)
    }
}

impl OpeningMemory for MemoryDefinition {
    fn open(self) -> Result<Memory, Error> {
        let parent = self.parent()?;
        let held = match Held::on(parent) {
            Err(Error::File(error)) if error.kind() == ErrorKind::NotFound => {
                return Err(Error::MissingStore);
            }
            held => held?,
        };
        self.open_held(held)
    }
}

impl MemoryDefinition {
    /// Opens the store under the lock on its directory, which the returned
    /// Memory keeps.
    fn open_held(self, held: Held) -> Result<Memory, Error> {
        // The component owns this path. The engine's open creates what is
        // missing, so this check is not an atomic guard against external unlink.
        match fs::symlink_metadata(&self.path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return Err(Error::StoreNotRegular),
            Err(error) if error.kind() == ErrorKind::NotFound => return Err(Error::MissingStore),
            Err(error) => return Err(error.into()),
        }
        let opened = Opened::at(&self.path)?;
        if opened.state()?.is_none() {
            return Err(Error::MissingRecord);
        }
        Ok(Memory {
            storage: Mutex::new(Storage {
                opened,
                path: self.path,
            }),
            _held: held,
        })
    }
}

impl InspectingMemory for Memory {
    fn inspect(&self) -> Result<state::Record, Error> {
        let storage = self.storage.lock().map_err(|_| Error::Poisoned)?;
        storage.opened.state()?.ok_or(Error::MissingRecord)
    }
    fn path(&self) -> Result<PathBuf, Error> {
        let storage = self.storage.lock().map_err(|_| Error::Poisoned)?;
        Ok(storage.path.clone())
    }
}
impl ExecutingMemory for Memory {
    fn execute(&self, execution: operations::Execution) -> Result<operations::Committed, Error> {
        // One owner lock covers the engine's read and write: the engine has
        // one owner, and no other handle to this database is exposed.
        let storage = self.storage.lock().map_err(|_| Error::Poisoned)?;
        let before = storage.opened.state()?.ok_or(Error::MissingRecord)?;
        let mut after = before.clone();
        let output = after.transition(&execution)?;
        let changes = operations::Changes {
            job_change_vector: after
                .job_vector
                .iter()
                .filter(|job| {
                    before
                        .job_vector
                        .iter()
                        .find(|prior| prior.job_id == job.job_id)
                        .is_none_or(|prior| prior.state != job.state)
                })
                .map(|job| JobChange::JobState(job.status()))
                .chain(
                    before
                        .job_vector
                        .iter()
                        .filter(|job| {
                            !after
                                .job_vector
                                .iter()
                                .any(|kept| kept.job_id == job.job_id)
                        })
                        .map(|job| JobChange::Forgotten(job.job_id.clone())),
                )
                .collect(),
            set_option: match &output {
                operations::Output::Applying(operations::Applying::Applied(set)) => {
                    Some(set.clone())
                }
                _ => None,
            },
        };
        if before != after {
            let opened = &storage.opened;
            let commit = opened
                .engine
                .begin_atomic_commit()
                .mutate(opened.table, after);
            opened.engine.commit_atomic(commit)?;
        }
        // Nothing escapes this method before the write has committed.
        Ok(operations::Committed { output, changes })
    }
}

#[cfg(test)]
mod sample;
#[cfg(test)]
mod tests;
