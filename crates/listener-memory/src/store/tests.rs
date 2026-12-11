use super::sample::configuration;
use super::{Asserting as _, StagedMemory, StagingMemory};
use crate::{
    CreatingMemory as _, Error, ExecutingMemory as _, InspectingMemory as _, MemoryDefinition,
    OpeningMemory as _, operations, state,
};
use listener_library as library;
use matrix_engine::{Engine, EngineOpen, SchemaVersion};
use std::{env, fs, path::Path, process::Command};

fn empty_record() -> state::Record {
    state::Record {
        job_vector: Vec::new(),
        configuration: configuration(),
        delivery_claim: state::DeliveryClaim(None),
    }
}

fn definition(directory: &Path) -> MemoryDefinition {
    MemoryDefinition {
        path: directory.join("listener.matrix"),
    }
}

fn execute(
    memory: &crate::Memory,
    input: operations::Input,
    moment: i64,
    job_id: Option<&str>,
) -> operations::Committed {
    memory
        .execute(operations::Execution {
            input,
            moment: library::Moment(moment),
            job_id_option: job_id.map(|id| library::JobId(id.into())),
        })
        .unwrap()
}

fn import(memory: &crate::Memory, job_id: &str, text: &str) {
    execute(
        memory,
        operations::Input::Import(operations::Import_Data {
            moment: library::Moment(90),
            text: library::Text(text.into()),
        }),
        200,
        Some(job_id),
    );
}

#[test]
fn abrupt_process_exit_before_publication_leaves_no_final_file() {
    for child in [
        "store::tests::exit_after_schema_stamp",
        "store::tests::exit_after_initial_commit",
    ] {
        let parent = tempfile::tempdir().unwrap();
        let destination = parent.path().join("state.matrix");
        let status = Command::new(env::current_exe().unwrap())
            .args(["--ignored", "--exact", child])
            .current_dir(parent.path())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(73));
        assert!(!destination.exists());
        assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 1);
    }
}

#[test]
#[ignore = "subprocess fixture exits without running destructors"]
fn exit_after_schema_stamp() {
    let stage = StagedMemory::stage(Path::new("."), "state.matrix".as_ref()).unwrap();
    let _database = stage.stamp().unwrap();
    std::process::exit(73);
}

#[test]
#[ignore = "subprocess fixture exits without running destructors"]
fn exit_after_initial_commit() {
    let stage = StagedMemory::stage(Path::new("."), "state.matrix".as_ref()).unwrap();
    let database = stage.stamp().unwrap();
    database.assert(empty_record()).unwrap();
    std::process::exit(73);
}

#[test]
fn publication_does_not_replace_an_existing_destination() {
    let parent = tempfile::tempdir().unwrap();
    let destination = parent.path().join("state.matrix");
    fs::write(&destination, "existing").unwrap();
    let stage = StagedMemory::stage(parent.path(), "state.matrix".as_ref()).unwrap();
    drop(stage.stamp().unwrap());
    assert!(matches!(
        stage.publish(&destination, parent.path()),
        Err(Error::StoreAlreadyExists)
    ));
    assert_eq!(fs::read_to_string(&destination).unwrap(), "existing");
}

#[test]
fn created_store_reads_back_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let memory = definition(directory.path())
        .create(configuration())
        .unwrap();
    assert_eq!(memory.inspect().unwrap(), empty_record());
    import(&memory, "first", "first text");
    execute(
        &memory,
        operations::Input::Turn(library::Options {
            delivery_option: None,
            backend_name_vector_option: None,
        }),
        300,
        Some("second"),
    );
    let written = memory.inspect().unwrap();
    assert_eq!(written.job_vector.len(), 2);
    drop(memory);

    let reopened = definition(directory.path()).open().unwrap();
    assert_eq!(reopened.inspect().unwrap(), written);
    assert_eq!(
        reopened.path().unwrap(),
        directory.path().join("listener.matrix")
    );
}

#[test]
fn create_refuses_an_existing_store() {
    let directory = tempfile::tempdir().unwrap();
    definition(directory.path())
        .create(configuration())
        .unwrap();
    assert!(matches!(
        definition(directory.path()).create(configuration()),
        Err(Error::StoreAlreadyExists)
    ));
}

#[test]
fn open_of_a_missing_store_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    assert!(matches!(
        definition(directory.path()).open(),
        Err(Error::MissingStore)
    ));
}

#[test]
fn a_schema_one_store_is_refused_and_leaves_no_copy() {
    // A 1.0.x store holds kernel schema 1. The engine stamps one the same way.
    let directory = tempfile::tempdir().unwrap();
    let stamped = directory.path().join("stamp.matrix");
    drop(Engine::open(EngineOpen::new(&stamped, SchemaVersion::new(1))).unwrap());
    fs::rename(&stamped, directory.path().join("listener.memory")).unwrap();

    assert!(matches!(
        definition(directory.path()).open(),
        Err(Error::Storage(_))
    ));
    assert!(!directory.path().join("listener.matrix").exists());
    assert!(directory.path().join("listener.memory").exists());
}

#[test]
fn a_held_store_is_refused_by_create_and_open_alike() {
    let directory = tempfile::tempdir().unwrap();
    let memory = definition(directory.path())
        .create(configuration())
        .unwrap();
    assert!(matches!(
        definition(directory.path()).open(),
        Err(Error::StoreHeld)
    ));
    assert!(matches!(
        definition(directory.path()).create(configuration()),
        Err(Error::StoreHeld)
    ));
    drop(memory);
    definition(directory.path()).open().unwrap();
}
