use super::previous;
use super::sample::configuration;
use super::{STATE_FAMILY, STATE_KEY, STATE_TABLE};
use crate::{
    CreatingMemory as _, Error, ExecutingMemory as _, InspectingMemory as _, MemoryDefinition,
    OpeningMemory as _, operations, state,
};
use listener_library as library;
use matrix_engine::{
    Engine, EngineOpen, EngineRecord, FamilyName, MatrixDefinition as _, RecordKey, SchemaVersion,
    TableDescriptor,
};
use std::path::Path;

fn empty_record() -> state::Record {
    state::Record {
        job_vector: Vec::new(),
        configuration: configuration(),
        delivery_claim: state::DeliveryClaim(None),
        continuity: super::defaults::continuity(),
        repeat_limit_option: None,
        hearing_rules: super::defaults::hearing_rules(),
        waiting_sound: super::defaults::waiting_sound(),
    }
}

fn definition(directory: &Path) -> MemoryDefinition {
    MemoryDefinition {
        path: directory.join("listener.matrix"),
    }
}

fn execute(
    memory: &mut crate::Memory,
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

fn import(memory: &mut crate::Memory, job_id: &str, text: &str) {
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
fn created_store_reads_back_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let mut memory = definition(directory.path())
        .create(configuration())
        .unwrap();
    assert_eq!(memory.inspect().unwrap(), empty_record());
    import(&mut memory, "first", "first text");
    execute(&mut memory, operations::Input::Admit, 300, Some("second"));
    let written = memory.inspect().unwrap();
    assert_eq!(written.job_vector.len(), 2);
    drop(memory);

    let reopened = definition(directory.path()).open().unwrap();
    assert_eq!(reopened.inspect().unwrap(), written);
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
fn a_registered_family_with_no_state_is_refused_without_writing() {
    let directory = tempfile::tempdir().unwrap();
    let path = definition(directory.path()).path;
    let engine = Engine::open(
        EngineOpen::new(&path, SchemaVersion::new(2)).with_family(&super::descriptor()),
    )
    .unwrap();
    drop(engine);
    let bytes = std::fs::read(&path).unwrap();
    assert!(matches!(
        definition(directory.path()).open(),
        Err(Error::MissingRecord)
    ));
    assert!(std::fs::read(&path).unwrap() == bytes);
}

#[test]
fn a_store_that_is_open_is_not_opened_again() {
    let directory = tempfile::tempdir().unwrap();
    let memory = definition(directory.path())
        .create(configuration())
        .unwrap();
    assert!(matches!(
        definition(directory.path()).open(),
        Err(Error::Storage(_))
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
            previous::Protocol::OpenAiRealtimeTranscription(previous::Streaming {
                sample_rate: streaming.sample_rate,
                chunk: streaming.chunk,
                shortest: 100,
            }),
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
                    secret_program: "/s".into(),
                    sequence: sequence.clone(),
                    paste_program: "/p".into(),
                    copy_program: "/c".into(),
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
            paste_program: "/p".into(),
            copy_program: "/c".into(),
            secret_program: "/s".into(),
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
        milliseconds_option: None,
        failed_try_vector: Vec::new(),
        legacy_try_vector: vec![signal_listener::LegacyTry {
            backend_name: library::BackendName("realtime".into()),
            legacy_reason: signal_listener::LegacyReason::Failure(previous::Failure::Service(
                library::Detail("quota".into()),
            )),
        }],
        quality_warning_vector: Vec::new(),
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
        continuity: super::defaults::continuity(),
        repeat_limit_option: None,
        hearing_rules: super::defaults::hearing_rules(),
        waiting_sound: super::defaults::waiting_sound(),
    };
    let mut memory = definition(directory.path()).open().unwrap();
    assert_eq!(memory.inspect().unwrap(), expected);
    // It is kept in the current format: it opens as it is.
    import(&mut memory, "later", "later text");
    let written = memory.inspect().unwrap();
    drop(memory);
    let reopened = definition(directory.path()).open().unwrap();
    assert_eq!(reopened.inspect().unwrap(), written);
}

/// A job ended in `ending`: failed, or heard and then handed over.
fn ended(memory: &mut crate::Memory, id: &str, ending: library::State) {
    execute(memory, operations::Input::Admit, 300, Some(id));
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
            quality_warning_vector: Vec::new(),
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
    let mut settings = configuration();
    settings.delivery = library::Delivery::Pasted;
    let mut memory = definition(directory.path()).create(settings).unwrap();
    for (id, ending) in [
        ("delivered", library::State::Delivered),
        ("failed", library::State::Failed),
    ] {
        ended(&mut memory, id, ending.clone());
        let before = job_of(&memory, id);
        assert_eq!(before.state, ending);
        assert_eq!(before.delivery, library::Delivery::Pasted);

        let requeued = execute(
            &mut memory,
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
    let mut memory = definition(directory.path())
        .create(configuration())
        .unwrap();
    let applied = execute(
        &mut memory,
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

    ended(&mut memory, "failed", library::State::Failed);
    execute(
        &mut memory,
        operations::Input::Requeue(library::JobId("failed".into())),
        400,
        None,
    );
    assert_eq!(
        job_of(&memory, "failed").delivery,
        library::Delivery::Pasted
    );
}
