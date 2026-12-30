use crate::{
    CreatingMemory, Error, ExecutingMemory, InspectingMemory, OpeningMemory, Transitioning,
    ValidatingConfiguration, ViewingJob, operations, state, state_v7, state_v8, state_v9,
};
use listener_library::Configuration;
use matrix_engine::{
    Engine, EngineOpen, EngineRecord, FamilyName, MatrixDefinition, MatrixUpgrades as _,
    MatrixVersion, QueryPlan, RecordKey, SchemaHash, SchemaVersion, TableDescriptor, TableName,
    TableReference, TableRegistration, UpgradeOutcome,
};
use redb::{ReadOnlyDatabase, ReadableDatabase};
use signal_listener::JobChange;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

mod defaults;
mod extent;
mod previous;
mod v5;
mod v7;
mod v8;
mod v9;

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

/// The record since 2.0.0: a job is what is kept of it, and no setting.
impl MatrixDefinition for state::Record {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(10)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v10")
    }
}

/// The state family, with the format before it, which an open upgrades.
fn descriptor() -> TableDescriptor<state::Record> {
    TableDescriptor::new(
        STATE_TABLE,
        FamilyName::new(STATE_FAMILY),
        state::Record::schema_hash(),
    )
    .with_predecessor::<v5::Record>()
    .with_predecessor::<previous::Record>()
    .with_predecessor::<state_v7::Record>()
    .with_predecessor::<state_v8::Record>()
    .with_predecessor::<state_v9::Record>()
}

/// The path of the Matrix file. A record of the format before this one is
/// upgraded when it is opened.
pub struct MemoryDefinition {
    pub path: PathBuf,
}
/// The engine opened at that path. It has one owner, and the database refuses
/// to be opened a second time.
pub struct Memory {
    engine: Engine,
    table: TableReference<state::Record>,
}

// The pinned Matrix kernel takes a write transaction even on an ordinary
// open. Read the pinned engine's catalog and state without opening it for
// writing, so a missing, unknown or unreadable record is refused unchanged.
const CATALOG: matrix::Table<&'static str, TableRegistration> =
    matrix::Table::new("__memory_engine_catalog");

fn kernel_error(error: impl Into<matrix::Error>) -> Error {
    Error::Storage(error.into().into())
}

fn readable_schema(path: &Path) -> Result<SchemaHash, Error> {
    match ReadOnlyDatabase::open(path) {
        Ok(store) => read_state(&store),
        Err(redb::DatabaseError::RepairAborted) => {
            // An unclean shutdown can leave a recoverable store needing the
            // kernel’s allocator replay. Try that only on a private copy.
            // Never let a failing probe write into the original.
            let temporary = tempfile::tempdir()?;
            let copy = temporary
                .path()
                .join(path.file_name().ok_or(Error::UnrecognizedStore)?);
            fs::copy(path, &copy)?;
            drop(Engine::open(EngineOpen::new(&copy, SCHEMA_VERSION))?);
            read_state(&ReadOnlyDatabase::open(&copy).map_err(kernel_error)?)
        }
        Err(error) => Err(kernel_error(error)),
    }
}

fn read_state(store: &ReadOnlyDatabase) -> Result<SchemaHash, Error> {
    let transaction = store.begin_read().map_err(kernel_error)?;
    let header = matrix::Table::<&str, matrix::DatabaseHeader>::new("__memory_headers")
        .get(&transaction, "database")
        .map_err(kernel_error)?;
    let meta = transaction
        .open_table(redb::TableDefinition::<&str, u64>::new("__memory_meta"))
        .map_err(kernel_error)?;
    let schema_version = meta
        .get("schema_version")
        .map_err(kernel_error)?
        .map(|value| value.value());
    if header != Some(matrix::DatabaseHeader::current())
        || schema_version != Some(u64::from(SCHEMA_VERSION.value()))
    {
        return Err(Error::UnrecognizedStore);
    }
    let registration = CATALOG
        .get(&transaction, STATE_TABLE.as_str())
        .map_err(kernel_error)?
        .ok_or(Error::UnrecognizedStore)?;
    let identity = registration.identity();
    if identity.family().as_str() != STATE_FAMILY {
        return Err(Error::UnrecognizedStore);
    }
    let schema = identity.schema_hash();
    macro_rules! matches_row {
        ($record:ty) => {{
            let table = TableReference::<$record>::new(STATE_TABLE).matrix_table();
            let rows = table.iter(&transaction).map_err(kernel_error)?;
            matches!(rows.as_slice(), [(key, _)] if key == STATE_KEY)
        }};
    }
    let present = if schema == v5::Record::schema_hash() {
        matches_row!(v5::Record)
    } else if schema == previous::Record::schema_hash() {
        matches_row!(previous::Record)
    } else if schema == state_v7::Record::schema_hash() {
        matches_row!(state_v7::Record)
    } else if schema == state_v8::Record::schema_hash() {
        matches_row!(state_v8::Record)
    } else if schema == state_v9::Record::schema_hash() {
        matches_row!(state_v9::Record)
    } else if schema == state::Record::schema_hash() {
        matches_row!(state::Record)
    } else {
        return Err(Error::UnrecognizedStore);
    };
    if !present {
        return Err(Error::MissingRecord);
    }
    Ok(schema)
}

impl Memory {
    fn existing(path: &Path) -> Result<Self, Error> {
        // Do not register a family on an existing path until its own catalog
        // and state row have been read. Absence is for explicit create alone.
        let metadata = match fs::symlink_metadata(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Err(Error::MissingStore),
            entry => entry?,
        };
        if !metadata.is_file() || metadata.len() == 0 {
            return Err(Error::UnrecognizedStore);
        }
        extent::check(path)?;
        let schema = readable_schema(path)?;
        let mut engine =
            Engine::open(EngineOpen::new(path, SCHEMA_VERSION).with_family(&descriptor()))?;
        macro_rules! upgrade {
            ($record:ty) => {{
                match engine.upgrade_table::<$record, _>(descriptor()) {
                    UpgradeOutcome::Upgraded(receipt) => receipt.table(),
                    UpgradeOutcome::AlreadyCurrent(table) => table,
                    UpgradeOutcome::Refused(refusal) => match *refusal.reason() {},
                    UpgradeOutcome::Failed(failure) => return Err(Error::UpgradeFailed(failure)),
                }
            }};
        }
        let table = if schema == v5::Record::schema_hash() {
            upgrade!(v5::Record)
        } else if schema == previous::Record::schema_hash() {
            upgrade!(previous::Record)
        } else if schema == state_v7::Record::schema_hash() {
            upgrade!(state_v7::Record)
        } else if schema == state_v8::Record::schema_hash() {
            upgrade!(state_v8::Record)
        } else if schema == state_v9::Record::schema_hash() {
            upgrade!(state_v9::Record)
        } else if schema == state::Record::schema_hash() {
            TableReference::new(STATE_TABLE)
        } else {
            return Err(Error::UnrecognizedStore);
        };
        Ok(Self { engine, table })
    }
}

impl CreatingMemory for MemoryDefinition {
    fn create(self, configuration: Configuration) -> Result<Memory, Error> {
        configuration.validate()?;
        match fs::symlink_metadata(&self.path) {
            Ok(_) => return Err(Error::StoreAlreadyExists),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let mut engine =
            Engine::open(EngineOpen::new(&self.path, SCHEMA_VERSION).with_family(&descriptor()))?;
        let table = engine.register_table(descriptor())?;
        let memory = Memory { engine, table };
        let record = state::Record {
            job_vector: Vec::new(),
            configuration,
            delivery_claim: state::DeliveryClaim(None),
            continuity: defaults::continuity(),
            repeat_limit_option: None,
            hearing_rules: defaults::hearing_rules(),
            waiting_sound: defaults::waiting_sound(),
        };
        let commit = memory.engine.begin_atomic_commit();
        memory
            .engine
            .commit_atomic(commit.assert(memory.table, record))?;
        Ok(memory)
    }
}

impl OpeningMemory for MemoryDefinition {
    fn open(self) -> Result<Memory, Error> {
        Memory::existing(&self.path)
    }
}

impl InspectingMemory for Memory {
    fn inspect(&self) -> Result<state::Record, Error> {
        let snapshot = self
            .engine
            .match_records(QueryPlan::key(self.table, RecordKey::new(STATE_KEY)))?;
        let record = snapshot.records().first().cloned();
        record.ok_or(Error::MissingRecord)
    }
}
impl ExecutingMemory for Memory {
    fn execute(
        &mut self,
        execution: operations::Execution,
    ) -> Result<operations::Committed, Error> {
        let before = self.inspect()?;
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
                operations::Output::Applying(operations::Applying::Set(set)) => Some(set.clone()),
                _ => None,
            },
        };
        if before != after {
            let commit = self.engine.begin_atomic_commit();
            self.engine
                .commit_atomic(commit.mutate(self.table, after))?;
        }
        // Nothing escapes this method before the write has committed.
        Ok(operations::Committed { output, changes })
    }
}

#[cfg(test)]
mod sample;
#[cfg(test)]
mod tests;
