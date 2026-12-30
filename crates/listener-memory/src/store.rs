use crate::{
    CreatingMemory, Error, ExecutingMemory, InspectingMemory, OpeningMemory, Transitioning,
    ValidatingConfiguration, ViewingJob, operations, state, state_v7,
};
use listener_library::Configuration;
use matrix_engine::{
    Engine, EngineOpen, EngineRecord, FamilyName, MatrixDefinition, MatrixUpgrades as _,
    MatrixVersion, QueryPlan, RecordKey, SchemaHash, SchemaVersion, TableDescriptor, TableName,
    TableReference, UpgradeOutcome,
};
use signal_listener::JobChange;
use std::path::{Path, PathBuf};

mod previous;
mod v7;

fn no_continuity_limits() -> meta_signal_listener::Continuity {
    use meta_signal_listener::{Continuity, LongNotice, PieceLimit, SessionLength};
    Continuity {
        piece_limit: PieceLimit(None),
        long_notice: LongNotice(None),
        session_length: SessionLength(None),
    }
}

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
        MatrixVersion::new(8)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("listener-state-v8")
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
    .with_predecessor::<state_v7::Record>()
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

trait Opening: Sized {
    fn at(path: &Path) -> Result<Self, Error>;
}

impl Opening for Memory {
    fn at(path: &Path) -> Result<Self, Error> {
        let mut engine =
            Engine::open(EngineOpen::new(path, SCHEMA_VERSION).with_family(&descriptor()))?;
        let is_v6 = engine.list_tables().iter().any(|table| {
            table.table_name() == STATE_TABLE.as_str()
                && table.identity().schema_hash() == previous::Record::schema_hash()
        });
        let upgrade = if is_v6 {
            engine.upgrade_table::<previous::Record, _>(descriptor())
        } else {
            engine.upgrade_table::<state_v7::Record, _>(descriptor())
        };
        let table = match upgrade {
            UpgradeOutcome::Upgraded(receipt) => receipt.table(),
            UpgradeOutcome::AlreadyCurrent(table) => table,
            UpgradeOutcome::Refused(refusal) => match *refusal.reason() {},
            UpgradeOutcome::Failed(failure) => return Err(Error::UpgradeFailed(failure)),
        };
        Ok(Self { engine, table })
    }
}

impl CreatingMemory for MemoryDefinition {
    fn create(self, configuration: Configuration) -> Result<Memory, Error> {
        configuration.validate()?;
        if self.path.exists() {
            return Err(Error::StoreAlreadyExists);
        }
        let memory = Memory::at(&self.path)?;
        let record = state::Record {
            job_vector: Vec::new(),
            configuration,
            delivery_claim: state::DeliveryClaim(None),
            continuity: no_continuity_limits(),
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
        // The engine makes a store that is missing.
        if !self.path.exists() {
            return Err(Error::MissingStore);
        }
        Memory::at(&self.path)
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
