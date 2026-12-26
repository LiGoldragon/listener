use super::previous;
use super::sample::configuration;
use super::{Asserting as _, STATE_FAMILY, STATE_KEY, STATE_TABLE, StagedMemory, StagingMemory};
use crate::{
    CreatingMemory as _, Error, ExecutingMemory as _, InspectingMemory as _, MemoryDefinition,
    OpeningMemory as _, operations, state,
};
use listener_library as library;
use matrix_engine::{
    Engine, EngineOpen, EngineRecord, FamilyName, MatrixDefinition as _, RecordKey, SchemaVersion,
    TableDescriptor,
};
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
        operations::Input::Admit(library::Options {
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

/// The record of format 6 sits under the one key.
impl EngineRecord for previous::Record {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(STATE_KEY)
    }
}

/// A store as Listener 1.9 left it: a failed job, one that waits to be handed,
/// and a Gemini backend in the Order.
fn previous() -> previous::Record {
    let library::Configuration {
        order,
        delivery,
        retranscription_delivery,
        sequence,
        audio_kept,
        text_kept,
        term_vector,
        kilobits,
        source,
        history_length,
        paste_program,
        copy_program,
        secret_program,
        audio_directory,
        stall,
        start_deadline,
        desktop_deadline,
        recording_settings,
        backend_vector,
    } = configuration();
    let backend = |name: &str, protocol| previous::Backend {
        backend_name: library::BackendName(name.into()),
        protocol,
        service_address: backend_vector[0].service_address.clone(),
        model_name: backend_vector[0].model_name.clone(),
        secret_entry: backend_vector[0].secret_entry.clone(),
        language: backend_vector[0].language.clone(),
        instruction: backend_vector[0].instruction.clone(),
        timeout: backend_vector[0].timeout,
    };
    let library::Protocol::OpenAiRealtimeTranscription(streaming) =
        backend_vector[0].protocol.clone()
    else {
        unreachable!()
    };
    let backends = vec![
        backend("gemini", previous::Protocol::Gemini),
        backend(
            "realtime",
            previous::Protocol::OpenAiRealtimeTranscription(streaming),
        ),
    ];
    let segmenting = previous::Segmenting {
        quiet: -50,
        pause: 600,
        longest: 30,
        joiner: " ".into(),
    };
    let job = |id: &str, state, job_settings| previous::Job {
        job_id: library::JobId(id.into()),
        moment: library::Moment(100),
        state,
        delivery: library::Delivery::Pasted,
        backend_names: order.0.clone(),
        transcripts: vec![previous::Transcript {
            backend_name: library::BackendName("realtime".into()),
            provider_id: Some("p1".into()),
            text: library::Text("kept text".into()),
        }],
        tries: vec![previous::Try {
            backend_name: library::BackendName("realtime".into()),
            failing: previous::Failing::Failure(previous::Failure::Service(library::Detail(
                "quota".into(),
            ))),
        }],
        handing: Some(previous::Handing::Copied),
        audio: state::Audio::Directory(library::Directory("/a".into())),
        live_location: Some(("/l".into(), library::JobId(id.into()))),
        recording_settings: recording_settings.clone(),
        imported_text: state::ImportedText(None),
        job_settings,
    };
    previous::Record {
        jobs: vec![
            job("settled", library::State::Failed, None),
            job(
                "waiting",
                library::State::Waiting,
                Some(previous::JobSettings {
                    backends: backends.clone(),
                    terms: term_vector.clone(),
                    segmenting: segmenting.clone(),
                    stall,
                    reopenings: 3,
                    secret_program: secret_program.clone(),
                    sequence: sequence.clone(),
                    paste_program: paste_program.clone(),
                    copy_program: copy_program.clone(),
                    desktop_deadline,
                }),
            ),
        ],
        settings: previous::Settings {
            backends,
            order: library::Order(vec![
                library::BackendName("gemini".into()),
                library::BackendName("realtime".into()),
            ]),
            delivery,
            retranscription_delivery,
            sequence,
            audio_kept,
            text_kept,
            terms: term_vector,
            kilobits,
            source,
            history_length,
            paste_program,
            copy_program,
            secret_program,
            audio_directory,
            live_directory: "/l".into(),
            segmenting,
            stall,
            reopenings: 3,
            start_deadline,
            desktop_deadline,
            recording_settings: recording_settings.clone(),
        },
        delivery_claim: state::DeliveryClaim(Some(library::JobId("waiting".into()))),
    }
}

#[test]
fn a_store_of_format_6_keeps_its_jobs_and_every_setting_that_is_left() {
    let directory = tempfile::tempdir().unwrap();
    let family = || {
        TableDescriptor::<previous::Record>::new(
            STATE_TABLE,
            FamilyName::new(STATE_FAMILY),
            previous::Record::schema_hash(),
        )
    };
    let mut engine = Engine::open(
        EngineOpen::new(
            directory.path().join("listener.matrix"),
            SchemaVersion::new(2),
        )
        .with_family(&family()),
    )
    .unwrap();
    let table = engine.register_table(family()).unwrap();
    let commit = engine.begin_atomic_commit().assert(table, previous());
    engine.commit_atomic(commit).unwrap();
    drop(engine);

    let job = |id: &str, state, sequence| state::Job {
        job_id: library::JobId(id.into()),
        moment: library::Moment(100),
        state,
        delivery: library::Delivery::Pasted,
        sequence,
        backend_name_vector: vec![library::BackendName("realtime".into())],
        transcript_vector: vec![library::Transcript {
            backend_name: library::BackendName("realtime".into()),
            text: library::Text("kept text".into()),
        }],
        audio: state::Audio::Directory(library::Directory("/a".into())),
        imported_text: state::ImportedText(None),
    };
    let expected = state::Record {
        job_vector: vec![
            job(
                "settled",
                library::State::Failed,
                library::Sequence::AsReady,
            ),
            job(
                "waiting",
                library::State::Waiting,
                library::Sequence::AsRecorded,
            ),
        ],
        configuration: configuration(),
        delivery_claim: state::DeliveryClaim(Some(library::JobId("waiting".into()))),
    };
    let memory = definition(directory.path()).open().unwrap();
    assert_eq!(memory.inspect().unwrap(), expected);
    // It is kept in the current format: it opens as it is.
    import(&memory, "later", "later text");
    let written = memory.inspect().unwrap();
    drop(memory);
    let reopened = definition(directory.path()).open().unwrap();
    assert_eq!(reopened.inspect().unwrap(), written);
}

/// A job ended in `ending`, admitted to be delivered by paste: failed, or
/// heard and then handed over.
fn ended(memory: &crate::Memory, id: &str, ending: library::State) {
    execute(
        memory,
        operations::Input::Admit(library::Options {
            delivery_option: Some(library::Delivery::Pasted),
            backend_name_vector_option: None,
        }),
        300,
        Some(id),
    );
    let job_id = || library::JobId(id.into());
    execute(memory, operations::Input::Seal, 301, None);
    let hearing = match ending {
        library::State::Failed => library::Hearing::Exhausted(Vec::new()),
        _ => library::Hearing::Transcript(library::Transcript {
            backend_name: library::BackendName("realtime".into()),
            text: library::Text("heard".into()),
        }),
    };
    execute(
        memory,
        operations::Input::Record(operations::Record_Data {
            job_id: job_id(),
            hearing,
        }),
        302,
        None,
    );
    if ending == library::State::Delivered {
        execute(memory, operations::Input::Finish(job_id()), 303, None);
    }
}

fn job_of(memory: &crate::Memory, id: &str) -> state::Job {
    memory
        .inspect()
        .unwrap()
        .job_vector
        .into_iter()
        .find(|job| job.job_id.0 == id)
        .unwrap()
}

#[test]
fn a_requeued_job_takes_the_retranscription_delivery() {
    let directory = tempfile::tempdir().unwrap();
    let memory = definition(directory.path())
        .create(configuration())
        .unwrap();
    for (id, ending) in [
        ("delivered", library::State::Delivered),
        ("failed", library::State::Failed),
    ] {
        ended(&memory, id, ending.clone());
        let before = job_of(&memory, id);
        assert_eq!(before.state, ending);
        assert_eq!(before.delivery, library::Delivery::Pasted);

        let requeued = execute(
            &memory,
            operations::Input::Requeue(library::JobId(id.into())),
            400,
            None,
        );
        assert!(matches!(
            requeued.output,
            operations::Output::Requeueing(operations::Requeueing::JobId(_))
        ));
        let after = job_of(&memory, id);
        assert_eq!(after.state, library::State::Transcribing);
        assert_eq!(after.delivery, library::Delivery::Copied);
    }
}

#[test]
fn the_retranscription_delivery_is_set_and_changes_what_a_requeue_takes() {
    let directory = tempfile::tempdir().unwrap();
    let memory = definition(directory.path())
        .create(configuration())
        .unwrap();
    let applied = execute(
        &memory,
        operations::Input::Apply(meta_signal_listener::Set::RetranscriptionDelivery(
            library::RetranscriptionDelivery(library::Delivery::Pasted),
        )),
        300,
        None,
    );
    assert!(matches!(
        applied.output,
        operations::Output::Applying(operations::Applying::Set(
            meta_signal_listener::Set::RetranscriptionDelivery(library::RetranscriptionDelivery(
                library::Delivery::Pasted
            ))
        ))
    ));
    let mut expected = configuration();
    expected.retranscription_delivery = library::RetranscriptionDelivery(library::Delivery::Pasted);
    let configured = memory.inspect().unwrap().configuration;
    assert_eq!(configured, expected);
    // The delivery of a new job is its own setting.
    assert_eq!(configured.delivery, library::Delivery::Kept);

    ended(&memory, "failed", library::State::Failed);
    execute(
        &memory,
        operations::Input::Requeue(library::JobId("failed".into())),
        400,
        None,
    );
    assert_eq!(
        job_of(&memory, "failed").delivery,
        library::Delivery::Pasted
    );
}
