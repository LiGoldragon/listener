use super::sample::configuration;
use super::{Asserting as _, StagedMemory, StagingMemory};
use crate::{
    CreatingMemory as _, Error, ExecutingMemory as _, InspectingMemory as _, MemoryDefinition,
    OpeningMemory as _, operations, state,
};
use listener_library as library;
use matrix_engine::{Engine, EngineOpen, SchemaVersion};
use std::{env, fs, path::Path, path::PathBuf, process::Command};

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

/// The store Listener 1.1.0 wrote, as committed, copied into a fresh
/// directory so that the test may open it.
fn fixture_directory() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/listener-1.1.0/listener.memory");
    fs::copy(source, directory.path().join("listener.memory")).unwrap();
    directory
}

fn job<'record>(record: &'record state::Record, id: &str) -> &'record state::Job {
    record
        .job_vector
        .iter()
        .find(|job| job.job_id.0 == id)
        .unwrap()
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
fn create_refuses_beside_a_1_1_0_store() {
    let directory = fixture_directory();
    assert!(matches!(
        definition(directory.path()).create(configuration()),
        Err(Error::StoreAlreadyExists)
    ));
    assert!(!directory.path().join("listener.matrix").exists());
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
fn a_1_1_0_store_reads_back_whole() {
    let directory = fixture_directory();
    let legacy = directory.path().join("listener.memory");
    let before = fs::read(&legacy).unwrap();

    let memory = definition(directory.path()).open().unwrap();
    let record = memory.inspect().unwrap();

    assert_eq!(record.configuration, configuration());
    assert_eq!(
        record
            .job_vector
            .iter()
            .map(|job| job.job_id.0.as_str())
            .collect::<Vec<_>>(),
        ["kept", "imported"]
    );
    assert_eq!(
        record.delivery_claim,
        state::DeliveryClaim(Some(library::JobId("kept".into())))
    );
    let kept = job(&record, "kept");
    assert_eq!(kept.moment, library::Moment(100));
    assert_eq!(kept.transcript_vector.len(), 1);
    assert_eq!(kept.transcript_vector[0].text.0, "kept text");
    // The old `Unanswered` is still `Unanswered`: the current types would
    // read its bytes as `Rejected`.
    let realtime = || library::BackendName("realtime".into());
    assert_eq!(
        kept.try_vector,
        [
            library::Try {
                backend_name: realtime(),
                failing: library::Failing::Unobserved(nexus::Unobserved::Unanswered),
            },
            library::Try {
                backend_name: realtime(),
                failing: library::Failing::Unobserved(nexus::Unobserved::Unsubmitted),
            },
            library::Try {
                backend_name: realtime(),
                failing: library::Failing::Failure(library::Failure("closed".into())),
            },
        ]
    );
    let imported = job(&record, "imported");
    assert_eq!(imported.moment, library::Moment(90));
    assert_eq!(
        imported.imported_text,
        state::ImportedText(Some(library::Text("imported text".into())))
    );

    // The 1.1.0 file is left as it was; the Matrix file is the engine's copy.
    assert_eq!(fs::read(&legacy).unwrap(), before);
    assert_eq!(
        memory.path().unwrap(),
        directory.path().join("listener.matrix")
    );
}

#[test]
fn the_engine_record_wins_once_a_1_1_0_store_is_upgraded() {
    let directory = fixture_directory();
    let legacy = directory.path().join("listener.memory");
    let before = fs::read(&legacy).unwrap();

    let memory = definition(directory.path()).open().unwrap();
    import(&memory, "later", "later text");
    let written = memory.inspect().unwrap();
    assert_eq!(written.job_vector.len(), 3);
    drop(memory);

    // The old table still holds the 1.1.0 row, which is not read again.
    let reopened = definition(directory.path()).open().unwrap();
    assert_eq!(reopened.inspect().unwrap(), written);
    drop(reopened);
    assert_eq!(fs::read(&legacy).unwrap(), before);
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
fn two_first_opens_of_one_1_1_0_store_leave_the_winners_matrix() {
    let directory = fixture_directory();
    let matrix = directory.path().join("listener.matrix");
    let barrier = std::sync::Barrier::new(2);
    // Both results are kept until the end, so that the winner holds its lock
    // for as long as the other open can ask for it.
    let results: Vec<Result<crate::Memory, Error>> = std::thread::scope(|scope| {
        let opens: Vec<_> = (0..2)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    definition(directory.path()).open()
                })
            })
            .collect();
        opens.into_iter().map(|open| open.join().unwrap()).collect()
    });
    let (won, refused): (Vec<_>, Vec<_>) = results.iter().partition(|result| result.is_ok());
    assert_eq!(won.len(), 1);
    assert!(matches!(refused[0], Err(Error::StoreHeld)));
    assert!(matrix.exists());
    let record = won[0].as_ref().unwrap().inspect().unwrap();
    assert_eq!(record.configuration, configuration());
    assert_eq!(record.job_vector.len(), 2);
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

#[test]
fn a_refused_upgrade_is_retried_from_a_corrected_legacy_file() {
    let directory = tempfile::tempdir().unwrap();
    let legacy = directory.path().join("listener.memory");
    let matrix = directory.path().join("listener.matrix");
    // A schema-2 file without the 1.1.0 row: the engine copies it, and the
    // open is refused for the missing row.
    drop(Engine::open(EngineOpen::new(&legacy, SchemaVersion::new(2))).unwrap());
    let refused = definition(directory.path()).open();
    assert!(
        matches!(refused, Err(Error::MissingRecord)),
        "{:?}",
        refused.err()
    );
    assert!(!matrix.exists());
    assert!(legacy.exists());

    // The corrected file is read afresh and its row is imported.
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/listener-1.1.0/listener.memory"),
        &legacy,
    )
    .unwrap();
    let memory = definition(directory.path()).open().unwrap();
    assert_eq!(memory.inspect().unwrap().job_vector.len(), 2);
    assert!(matrix.exists());
}
