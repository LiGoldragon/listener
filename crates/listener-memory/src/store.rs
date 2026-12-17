use crate::{
    CreatingMemory, Error, ExecutingMemory, InspectingMemory, OpeningMemory, Transitioning,
    ValidatingConfiguration, ViewingJob, operations, previous_1_2, previous_1_3, previous_1_4,
    previous_1_5, state,
};
use listener_library::Configuration;
use matrix_engine::{
    Decision, Engine, EngineOpen, EngineRecord, FamilyName, MatrixDefinition, MatrixUpgrades as _,
    MatrixVersion, QueryPlan, RecordKey, SchemaHash, SchemaVersion, TableDescriptor, TableName,
    TableReference, UpgradeFrom, UpgradeOutcome,
};
use signal_listener::JobChange;
use std::{
    ffi::OsStr,
    fs::{self, File, TryLockError},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Mutex,
};

mod upgrade;

/// The kernel schema the 1.1.0 file already holds. The kernel cannot restamp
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

/// A frozen datom that did not decode is the error that names it.
impl From<&upgrade::Unreadable> for Error {
    fn from(unreadable: &upgrade::Unreadable) -> Self {
        match unreadable {
            upgrade::Unreadable::Wording => Self::WordingUnreadable,
            upgrade::Unreadable::Level => Self::LevelUnreadable,
            upgrade::Unreadable::Retranscription => Self::RetranscriptionUnreadable,
            upgrade::Unreadable::NothingHeard => Self::NothingHeardUnreadable,
        }
    }
}

/// A family names itself once, so it is declared and registered alike.
trait Familial: Sized {
    fn descriptor() -> TableDescriptor<Self>;
}

/// The record since 1.6.0: active jobs also retain their effective settings.
impl MatrixDefinition for state::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(5)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v5")
    }
}

/// The record 1.5.x kept (format 4), frozen before job snapshots.
impl MatrixDefinition for previous_1_5::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(4)
    }
    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v4")
    }
}

/// The record 1.4.x kept: the level interval in each recording settings, and
/// no nothing-heard failure and no retranscription delivery.
impl MatrixDefinition for previous_1_4::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(3)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v3")
    }
}

/// The record 1.3.x kept: typed failures and the Wording in its configuration,
/// and no level interval.
impl MatrixDefinition for previous_1_3::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(2)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v2")
    }
}

/// The record 1.2.x kept: failures as prose, and no Wording.
impl MatrixDefinition for previous_1_2::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(1)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v1")
    }
}

/// Format 4 gains snapshots for active jobs; settled jobs remain unsnapshotted.
impl UpgradeFrom<previous_1_5::Record> for state::Record {
    type Refusal = upgrade::Unreadable;
    fn upgrade_from(before: previous_1_5::Record) -> Decision<Self, Self::Refusal> {
        Decision::Ready(before.snapshotted())
    }
}

/// Every value kept, the configuration with the retranscription delivery and
/// its Wording with the nothing-heard words 1.4 did not keep. Refused, the 1.4
/// record stands as it was.
impl UpgradeFrom<previous_1_4::Record> for state::Record {
    type Refusal = upgrade::Unreadable;

    fn upgrade_from(before: previous_1_4::Record) -> Decision<Self, Self::Refusal> {
        use upgrade::Completing as _;
        match upgrade::additions_1_5() {
            Ok(additions) => Decision::Ready(before.completed(additions)),
            Err(unreadable) => Decision::Refused(unreadable),
        }
    }
}

/// Every value kept, each recording settings with the level interval 1.3 did
/// not keep, and the two values 1.4 did not keep. Refused, the 1.3 record
/// stands as it was.
impl UpgradeFrom<previous_1_3::Record> for state::Record {
    type Refusal = upgrade::Unreadable;

    fn upgrade_from(before: previous_1_3::Record) -> Decision<Self, Self::Refusal> {
        use upgrade::{Completing as _, Leveling as _};
        match (upgrade::level_1_4(), upgrade::additions_1_5()) {
            (Ok(level_interval), Ok(additions)) => {
                Decision::Ready(before.leveled(level_interval).completed(additions))
            }
            (Err(unreadable), _) | (_, Err(unreadable)) => Decision::Refused(unreadable),
        }
    }
}

/// Every value kept, each prose failure as `Described`; the Wording is the
/// words 1.2.0 showed, each recording settings takes the level interval, and
/// the two values 1.4 did not keep are given. Refused, the 1.2 record stands
/// as it was.
impl UpgradeFrom<previous_1_2::Record> for state::Record {
    type Refusal = upgrade::Unreadable;

    fn upgrade_from(before: previous_1_2::Record) -> Decision<Self, Self::Refusal> {
        use upgrade::{Completing as _, Rewording as _};
        match (
            upgrade::wording_1_2(),
            upgrade::level_1_4(),
            upgrade::additions_1_5(),
        ) {
            (Ok(wording), Ok(level_interval), Ok(additions)) => Decision::Ready(
                before
                    .reworded(wording, level_interval)
                    .completed(additions),
            ),
            (Err(unreadable), _, _) | (_, Err(unreadable), _) | (_, _, Err(unreadable)) => {
                Decision::Refused(unreadable)
            }
        }
    }
}

impl Familial for state::Record {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            STATE_TABLE,
            FamilyName::new(STATE_FAMILY),
            Self::schema_hash(),
        )
        .with_predecessor::<previous_1_5::Record>()
        .with_predecessor::<previous_1_4::Record>()
        .with_predecessor::<previous_1_3::Record>()
        .with_predecessor::<previous_1_2::Record>()
    }
}

/// Component-owned database identity: the path of the Matrix file,
/// `listener.matrix`. A 1.5, 1.4, 1.3 or 1.2 record in it, or a 1.1.0 store, `listener.memory`
/// beside it, is upgraded when this is opened.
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
    directory: File,
}

trait Holding: Sized {
    /// Takes the lock on `parent`; a lock already held refuses with
    /// [`Error::StoreHeld`].
    fn on(parent: &Path) -> Result<Self, Error>;
    fn sync(&self) -> Result<(), std::io::Error>;
}

impl Holding for Held {
    fn on(parent: &Path) -> Result<Self, Error> {
        let directory = File::open(parent)?;
        match directory.try_lock() {
            Ok(()) => Ok(Self { directory }),
            Err(TryLockError::WouldBlock) => Err(Error::StoreHeld),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }

    fn sync(&self) -> Result<(), std::io::Error> {
        self.directory.sync_all()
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
    /// The state family registered, an older record upgraded across the
    /// direct edge indicated by its stored identity.
    fn at(path: &Path) -> Result<Self, Error> {
        let mut engine = Engine::open(
            EngineOpen::new(path, SCHEMA_VERSION).with_family(&state::Record::descriptor()),
        )?;
        let stored = engine
            .catalog()
            .family_identity(&STATE_TABLE)
            .map(|identity| identity.schema_hash());
        let outcome = if stored == Some(previous_1_2::Record::schema_hash()) {
            engine.upgrade_table::<previous_1_2::Record, _>(state::Record::descriptor())
        } else if stored == Some(previous_1_3::Record::schema_hash()) {
            engine.upgrade_table::<previous_1_3::Record, _>(state::Record::descriptor())
        } else if stored == Some(previous_1_5::Record::schema_hash()) {
            engine.upgrade_table::<previous_1_5::Record, _>(state::Record::descriptor())
        } else {
            engine.upgrade_table::<previous_1_4::Record, _>(state::Record::descriptor())
        };
        let table = match outcome {
            UpgradeOutcome::Upgraded(receipt) => receipt.table(),
            UpgradeOutcome::AlreadyCurrent(table) => table,
            UpgradeOutcome::Refused(refusal) => {
                return Err(refusal.reason().into());
            }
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

trait Importing {
    /// The row 1.1.0 kept in the kernel table the engine copied, upgraded.
    fn legacy(&self) -> Result<Option<state::Record>, Error>;
}

impl Importing for Opened {
    /// Through 1.2's types, then into the current ones with the words 1.2.0
    /// showed, the level interval an upgraded store takes, and the two values
    /// 1.4 did not keep.
    fn legacy(&self) -> Result<Option<state::Record>, Error> {
        use upgrade::{Advancing as _, Completing as _, Rewording as _};
        let Some(row) = self
            .engine
            .storage_reader()
            .read(|transaction| upgrade::LEGACY.get(transaction, upgrade::LEGACY_KEY))?
        else {
            return Ok(None);
        };
        let wording = upgrade::wording_1_2().map_err(|unreadable| Error::from(&unreadable))?;
        let level_interval = upgrade::level_1_4().map_err(|unreadable| Error::from(&unreadable))?;
        let additions = upgrade::additions_1_5().map_err(|unreadable| Error::from(&unreadable))?;
        Ok(Some(
            row.advance()
                .reworded(wording, level_interval)
                .completed(additions),
        ))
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

/// The file 1.1.0 wrote beside a Matrix file, `listener.memory` for
/// `listener.matrix`.
trait Legacy {
    fn legacy_path(&self) -> PathBuf;
}

impl Legacy for MemoryDefinition {
    fn legacy_path(&self) -> PathBuf {
        self.path.with_extension("memory")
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
        // A 1.1.0 store beside the destination is a store that exists.
        for path in [&self.path, &self.legacy_path()] {
            match fs::symlink_metadata(path) {
                Ok(_) => return Err(Error::StoreAlreadyExists),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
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
        // A store only 1.1.0 wrote is `listener.memory`: the engine copies it
        // to this path.
        let legacy_path = self.legacy_path();
        let matrix_present = match fs::symlink_metadata(&self.path) {
            Ok(metadata) if metadata.is_file() => true,
            Ok(_) => return Err(Error::StoreNotRegular),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                match fs::symlink_metadata(&legacy_path) {
                    Ok(metadata) if metadata.is_file() => false,
                    Ok(_) => return Err(Error::StoreNotRegular),
                    Err(error) if error.kind() == ErrorKind::NotFound => {
                        return Err(Error::MissingStore);
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            Err(error) => return Err(error.into()),
        };
        match self.opened() {
            Ok(opened) => Ok(Memory {
                storage: Mutex::new(Storage {
                    opened,
                    path: self.path,
                }),
                _held: held,
            }),
            Err(error) if matrix_present => Err(error),
            Err(error) => Err(self.withdrawn(&held, error)),
        }
    }

    /// A refused open leaves the copy the engine made, and the engine never
    /// copies again: the copy is taken away, so that the 1.1.0 file is read
    /// afresh by the next open. The path was absent when the lock was taken
    /// and the lock is still held, so any file there is the engine's copy for
    /// this open. A copy never made is nothing to remove; any other failure to
    /// remove it is returned with the refusal that caused it.
    fn withdrawn(&self, held: &Held, refusal: Error) -> Error {
        let cleaned = match fs::remove_file(&self.path) {
            Ok(()) => held.sync(),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        };
        match cleaned {
            Ok(()) => refusal,
            Err(cleanup) => Error::CleanupFailed {
                open: Box::new(refusal),
                cleanup,
            },
        }
    }

    /// The engine at the path, holding the state record: the engine's own
    /// record when it has one, otherwise the 1.1.0 row, asserted once.
    fn opened(&self) -> Result<Opened, Error> {
        let opened = Opened::at(&self.path)?;
        if opened.state()?.is_none() {
            let record = opened.legacy()?.ok_or(Error::MissingRecord)?;
            record.configuration.validate()?;
            opened.assert(record)?;
        }
        Ok(opened)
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
