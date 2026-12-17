use super::sample::{
    configuration, configuration_1_1_0, configuration_1_3, configuration_1_4, level_interval,
    nothing_heard_words, recording_settings_1_3, retranscription_delivery, wording,
};
use super::upgrade::{Advancing as _, LEGACY, LEGACY_KEY};
use super::{Asserting as _, STATE_FAMILY, STATE_KEY, STATE_TABLE, StagedMemory, StagingMemory};
use crate::{
    CreatingMemory as _, Error, ExecutingMemory as _, InspectingMemory as _, MemoryDefinition,
    OpeningMemory as _, operations, previous, previous_1_2, previous_1_3, previous_1_4,
    previous_1_5, state,
};
use listener_emission::{
    CheckingWording as _, DeliveryFailed_Data, InterruptionCause, Notice,
    RecordingInterrupted_Data, Rendering as _,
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

/// The 1.2 record sits under the one key, as the 1.2 store kept it.
impl EngineRecord for previous_1_2::Record {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(STATE_KEY)
    }
}

/// The delivery and the words an upgrade gives, written out as they were frozen:
/// a store from before either was kept has them.
fn assert_additions(configuration: &library::Configuration) {
    assert_eq!(
        configuration.retranscription_delivery,
        library::RetranscriptionDelivery(library::Delivery::Copied)
    );
    assert_eq!(
        configuration.wording.failure_wording.nothing_heard_words,
        library::NothingHeardWords(library::Phrase(vec![library::Part::Said(library::Words(
            library::Text("No speech was heard in the audio.".into())
        ))]))
    );
}

/// A job as 1.1.0 kept it, heard once after three failed tries.
fn job_1_1_0(id: &str) -> previous::Job {
    let configuration = configuration_1_1_0();
    let realtime = || previous::BackendName("realtime".into());
    previous::Job {
        job_id: previous::JobId(id.into()),
        moment: previous::Moment(100),
        state: previous::State::Delivered,
        delivery: previous::Delivery::Kept,
        backend_name_vector: vec![realtime()],
        transcript_vector: vec![previous::Transcript {
            backend_name: realtime(),
            provider_id_option: None,
            text: previous::Text("kept text".into()),
        }],
        try_vector: vec![
            previous::Try {
                backend_name: realtime(),
                failing: previous::Failing::Unobserved(previous::Unobserved::Unanswered),
            },
            previous::Try {
                backend_name: realtime(),
                failing: previous::Failing::Unobserved(previous::Unobserved::Unsubmitted),
            },
            previous::Try {
                backend_name: realtime(),
                failing: previous::Failing::Failure(previous::Failure("closed".into())),
            },
        ],
        handing_option: Some(previous::Handing::Kept),
        audio_keeping: previous::AudioKeeping::Kept(previous::Directory("/a".into())),
        live_location_option: None,
        recording_settings: configuration.recording_settings,
        imported_text: previous::ImportedText(None),
    }
}

fn record_1_1_0() -> previous::Record {
    let mut active = job_1_1_0("active");
    active.state = previous::State::Recording;
    active.transcript_vector.clear();
    active.try_vector.clear();
    active.handing_option = None;
    previous::Record {
        job_vector: vec![job_1_1_0("kept"), active],
        configuration: configuration_1_1_0(),
        delivery_claim: previous::DeliveryClaim(Some(previous::JobId("kept".into()))),
    }
}

fn assert_upgraded_recording(record: &state::Record) {
    let job = &record.job_vector[1];
    assert_eq!(job.job_id.0, "active");
    assert_eq!(job.state, library::State::Recording);
    let snapshot = job.job_settings_option.as_ref().unwrap();
    assert_eq!(snapshot.backend_vector, record.configuration.backend_vector);
    assert_eq!(
        snapshot.desktop_settings.wording,
        record.configuration.wording
    );
    assert!(record.job_vector[0].job_settings_option.is_none());
}

/// The tries of `job_1_1_0`, as the store keeps them now: each kept by name,
/// the prose failure as `Described`.
fn upgraded_tries() -> Vec<library::Try> {
    let realtime = || library::BackendName("realtime".into());
    vec![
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
            failing: library::Failing::Failure(library::Failure::Described(library::Detail(
                "closed".into(),
            ))),
        },
    ]
}

/// The tries of `job_1_1_0`, as 1.4 kept them.
fn tries_1_4() -> Vec<previous_1_4::Try> {
    let realtime = || library::BackendName("realtime".into());
    vec![
        previous_1_4::Try {
            backend_name: realtime(),
            failing: previous_1_4::Failing::Unobserved(nexus::Unobserved::Unanswered),
        },
        previous_1_4::Try {
            backend_name: realtime(),
            failing: previous_1_4::Failing::Unobserved(nexus::Unobserved::Unsubmitted),
        },
        previous_1_4::Try {
            backend_name: realtime(),
            failing: previous_1_4::Failing::Failure(previous_1_4::Failure::Described(
                library::Detail("closed".into()),
            )),
        },
    ]
}

/// Writes `record` as 1.2.x kept it: Matrix format 1 in `listener.matrix`.
fn write_1_2(directory: &Path, record: previous_1_2::Record) {
    let descriptor = || {
        TableDescriptor::<previous_1_2::Record>::new(
            STATE_TABLE,
            FamilyName::new(STATE_FAMILY),
            previous_1_2::Record::schema_hash(),
        )
    };
    let mut engine = Engine::open(
        EngineOpen::new(directory.join("listener.matrix"), SchemaVersion::new(2))
            .with_family(&descriptor()),
    )
    .unwrap();
    let table = engine.register_table(descriptor()).unwrap();
    let commit = engine.begin_atomic_commit().assert(table, record);
    engine.commit_atomic(commit).unwrap();
}

#[test]
fn a_1_2_store_is_upgraded_its_prose_described_and_its_words_those_1_2_0_showed() {
    let directory = tempfile::tempdir().unwrap();
    let mut record = record_1_1_0().advance();
    // A 1.2 try the translator could not read stays as it was.
    record.job_vector[0].try_vector.push(previous_1_2::Try {
        backend_name: previous::BackendName("realtime".into()),
        failing: previous_1_2::Failing::Unobserved(previous_1_2::Unobserved::Rejected(
            previous_1_2::Rejection::Undecodable,
        )),
    });
    write_1_2(directory.path(), record);

    let memory = definition(directory.path()).open().unwrap();
    let upgraded = memory.inspect().unwrap();
    assert_upgraded_recording(&upgraded);
    assert_eq!(upgraded.configuration, configuration());
    assert_eq!(upgraded.configuration.wording, wording());
    assert_additions(&upgraded.configuration);
    assert_eq!(
        upgraded.job_vector[0].recording_settings.level_interval,
        level_interval()
    );
    let mut tries = upgraded_tries();
    tries.push(library::Try {
        backend_name: library::BackendName("realtime".into()),
        failing: library::Failing::Unobserved(nexus::Unobserved::Rejected(
            nexus::Rejection::Undecodable,
        )),
    });
    let kept = &upgraded.job_vector[0];
    assert_eq!(kept.try_vector, tries);
    assert_eq!(kept.transcript_vector[0].text.0, "kept text");
    assert_eq!(
        kept.audio,
        state::Audio::Kept(library::Directory("/a".into()))
    );
    assert_eq!(
        upgraded.delivery_claim,
        state::DeliveryClaim(Some(library::JobId("kept".into())))
    );

    // The record is kept in the current format: it opens as it is.
    import(&memory, "later", "later text");
    let written = memory.inspect().unwrap();
    drop(memory);
    let reopened = definition(directory.path()).open().unwrap();
    assert_eq!(reopened.inspect().unwrap(), written);
}

#[test]
fn a_1_1_0_row_is_read_through_1_2_into_the_current_record() {
    let directory = tempfile::tempdir().unwrap();
    let legacy = directory.path().join("listener.memory");
    let kernel = matrix::Matrix::open_with_schema(
        &legacy,
        &matrix::Schema {
            version: SchemaVersion::new(2),
        },
    )
    .unwrap();
    kernel
        .write(|transaction| LEGACY.insert(transaction, LEGACY_KEY, &record_1_1_0()))
        .unwrap();
    drop(kernel);
    let before = fs::read(&legacy).unwrap();

    let memory = definition(directory.path()).open().unwrap();
    let record = memory.inspect().unwrap();
    assert_eq!(record.configuration, configuration());
    assert_additions(&record.configuration);
    assert_eq!(record.job_vector.len(), 2);
    assert_upgraded_recording(&record);
    assert_eq!(
        record.job_vector[0].recording_settings.level_interval,
        level_interval()
    );
    assert_eq!(record.job_vector[0].try_vector, upgraded_tries());
    assert_eq!(
        record.delivery_claim,
        state::DeliveryClaim(Some(library::JobId("kept".into())))
    );
    // The 1.1.0 file is left as it was.
    assert_eq!(fs::read(&legacy).unwrap(), before);
}

/// The 1.3 record sits under the one key, as the 1.3 store kept it.
impl EngineRecord for previous_1_3::Record {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(STATE_KEY)
    }
}

/// Writes `record` as 1.3.x kept it: Matrix format 2 in `listener.matrix`.
fn write_1_3(directory: &Path, record: previous_1_3::Record) {
    let descriptor = || {
        TableDescriptor::<previous_1_3::Record>::new(
            STATE_TABLE,
            FamilyName::new(STATE_FAMILY),
            previous_1_3::Record::schema_hash(),
        )
    };
    let mut engine = Engine::open(
        EngineOpen::new(directory.join("listener.matrix"), SchemaVersion::new(2))
            .with_family(&descriptor()),
    )
    .unwrap();
    let table = engine.register_table(descriptor()).unwrap();
    let commit = engine.begin_atomic_commit().assert(table, record);
    engine.commit_atomic(commit).unwrap();
}

/// A job as 1.3 kept it, with recording settings of its own.
fn job_1_3(id: &str) -> previous_1_3::Job {
    let mut settings = configuration().recording_settings;
    settings.sample_rate = library::SampleRate(16000);
    previous_1_3::Job {
        job_id: library::JobId(id.into()),
        moment: library::Moment(100),
        state: library::State::Delivered,
        delivery: library::Delivery::Kept,
        backend_name_vector: vec![library::BackendName("realtime".into())],
        transcript_vector: Vec::new(),
        try_vector: tries_1_4(),
        handing_option: Some(library::Handing::Kept),
        audio: previous_1_3::Audio::Kept(library::Directory("/a".into())),
        live_location_option: None,
        recording_settings: recording_settings_1_3(settings),
        imported_text: previous_1_3::ImportedText(Some(library::Text("imported".into()))),
    }
}

#[test]
fn a_1_3_store_is_upgraded_each_recording_settings_taking_the_level_interval() {
    let directory = tempfile::tempdir().unwrap();
    let mut active = job_1_3("active");
    active.state = library::State::Recording;
    active.try_vector.clear();
    active.handing_option = None;
    active.imported_text = previous_1_3::ImportedText(None);
    write_1_3(
        directory.path(),
        previous_1_3::Record {
            job_vector: vec![job_1_3("kept"), active],
            configuration: configuration_1_3(),
            delivery_claim: previous_1_3::DeliveryClaim(Some(library::JobId("kept".into()))),
        },
    );

    let memory = definition(directory.path()).open().unwrap();
    let upgraded = memory.inspect().unwrap();
    assert_upgraded_recording(&upgraded);
    assert_eq!(upgraded.configuration, configuration());
    assert_additions(&upgraded.configuration);
    assert_eq!(
        upgraded.configuration.recording_settings.level_interval,
        library::LevelInterval(library::Milliseconds(50))
    );
    let kept = &upgraded.job_vector[0];
    assert_eq!(kept.recording_settings.level_interval, level_interval());
    assert_eq!(
        kept.recording_settings.sample_rate,
        library::SampleRate(16000)
    );
    assert_eq!(kept.try_vector, upgraded_tries());
    assert_eq!(
        kept.audio,
        state::Audio::Kept(library::Directory("/a".into()))
    );
    assert_eq!(
        kept.imported_text,
        state::ImportedText(Some(library::Text("imported".into())))
    );
    assert_eq!(
        upgraded.delivery_claim,
        state::DeliveryClaim(Some(library::JobId("kept".into())))
    );

    // The record is kept in the current format: it opens as it is.
    import(&memory, "later", "later text");
    let written = memory.inspect().unwrap();
    drop(memory);
    let reopened = definition(directory.path()).open().unwrap();
    assert_eq!(reopened.inspect().unwrap(), written);
}

#[test]
fn the_frozen_level_interval_is_fifty_milliseconds() {
    assert_eq!(
        level_interval(),
        library::LevelInterval(library::Milliseconds(50))
    );
}

#[test]
fn the_frozen_retranscription_delivery_is_copied() {
    assert_eq!(
        retranscription_delivery(),
        library::RetranscriptionDelivery(library::Delivery::Copied)
    );
}

#[test]
fn the_frozen_nothing_heard_words_say_no_speech_was_heard() {
    assert_eq!(
        nothing_heard_words(),
        library::NothingHeardWords(library::Phrase(vec![library::Part::Said(library::Words(
            library::Text("No speech was heard in the audio.".into())
        ))]))
    );
}

#[test]
fn the_frozen_words_say_what_1_2_0_said() {
    let wording = wording();
    assert!(wording.fillable());
    assert_eq!(wording.application_name.0.0.0, "Listener");
    let said = |notice: Notice| {
        let words = notice.rendered(&wording, library::DesktopDeadline(library::Seconds(5)));
        (words.notice_title.0.0, words.notice_body.0.0)
    };
    let job = || library::JobId("j1".into());
    let attempt = |failing| {
        Notice::BackendFailed(library::Try {
            backend_name: library::BackendName("whisper".into()),
            failing,
        })
    };
    let pair = |title: &str, body: &str| (title.to_owned(), body.to_owned());
    assert_eq!(
        said(attempt(library::Failing::Failure(
            library::Failure::DeadlineReached
        ))),
        pair(
            "Transcription attempt failed",
            "whisper: The transcription deadline was reached."
        )
    );
    assert_eq!(
        said(attempt(library::Failing::Failure(
            library::Failure::ServiceStatus(503)
        ))),
        pair(
            "Transcription attempt failed",
            "whisper: The transcription service returned HTTP 503."
        )
    );
    assert_eq!(
        said(attempt(library::Failing::Failure(
            library::Failure::Service(library::Detail("quota".into()))
        ))),
        pair("Transcription attempt failed", "whisper: quota")
    );
    assert_eq!(
        said(attempt(library::Failing::Unobserved(
            nexus::Unobserved::Unanswered
        ))),
        pair(
            "Transcription attempt failed",
            "whisper: The translator gave no outcome."
        )
    );
    assert_eq!(
        said(Notice::Exhausted(job())),
        pair(
            "No transcription was returned",
            "The audio for job j1 remains available under its retention policy."
        )
    );
    assert_eq!(
        said(Notice::Copied(job())),
        pair("Text copied", "Job j1 is on the clipboard.")
    );
    for (delivery, title) in [
        (library::Delivery::Pasted, "Paste outcome"),
        (library::Delivery::Copied, "Copy outcome"),
        (library::Delivery::Kept, "Delivery outcome"),
    ] {
        assert_eq!(
            said(Notice::DeliveryFailed(DeliveryFailed_Data {
                job_id: job(),
                delivery,
                failing: library::Failing::Failure(library::Failure::ProgramEnded(
                    library::Detail("exit status: 1".into())
                )),
            })),
            pair(
                title,
                "Job j1: The desktop program ended with exit status: 1."
            )
        );
    }
    assert_eq!(
        said(Notice::RecordingInterrupted(RecordingInterrupted_Data {
            job_id: job(),
            interruption_cause: InterruptionCause::Unwritable,
        })),
        pair(
            "Recording interrupted",
            "Job j1: The recording could not be written in full."
        )
    );
}

#[test]
fn a_wording_with_a_slot_its_phrase_cannot_fill_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let memory = definition(directory.path())
        .create(configuration())
        .unwrap();
    let mut unfillable = wording();
    // A copied job has no HTTP status.
    unfillable
        .notice_wording
        .text_copied
        .0
        .body
        .0
        .0
        .push(library::Part::StatusSlot);
    let refused = execute(
        &memory,
        operations::Input::Apply(meta_signal_listener::Set::Wording(unfillable.clone())),
        300,
        None,
    );
    assert!(matches!(
        refused.output,
        operations::Output::Applying(operations::Applying::InvalidValue)
    ));
    assert_eq!(memory.inspect().unwrap().configuration, configuration());

    let mut reworded = wording();
    reworded.application_name =
        library::ApplicationName(library::Words(library::Text("Hearing".into())));
    let applied = execute(
        &memory,
        operations::Input::Apply(meta_signal_listener::Set::Wording(reworded.clone())),
        300,
        None,
    );
    assert!(matches!(
        applied.output,
        operations::Output::Applying(operations::Applying::Applied(_))
    ));
    assert_eq!(memory.inspect().unwrap().configuration.wording, reworded);

    let elsewhere = tempfile::tempdir().unwrap();
    let mut brought = configuration();
    brought.wording = unfillable;
    assert!(matches!(
        definition(elsewhere.path()).create(brought),
        Err(Error::InvalidConfiguration)
    ));
}

/// The 1.4 record sits under the one key, as the 1.4 store kept it.
impl EngineRecord for previous_1_4::Record {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(STATE_KEY)
    }
}

/// Writes `record` as 1.4.x kept it: Matrix format 3 in `listener.matrix`.
fn write_1_4(directory: &Path, record: previous_1_4::Record) {
    let descriptor = || {
        TableDescriptor::<previous_1_4::Record>::new(
            STATE_TABLE,
            FamilyName::new(STATE_FAMILY),
            previous_1_4::Record::schema_hash(),
        )
    };
    let mut engine = Engine::open(
        EngineOpen::new(directory.join("listener.matrix"), SchemaVersion::new(2))
            .with_family(&descriptor()),
    )
    .unwrap();
    let table = engine.register_table(descriptor()).unwrap();
    let commit = engine.begin_atomic_commit().assert(table, record);
    engine.commit_atomic(commit).unwrap();
}

/// A failed job as 1.4 kept it, delivered by paste, with recording settings
/// of its own and a failure of each kind of try.
fn job_1_4(id: &str) -> previous_1_4::Job {
    let mut settings = configuration().recording_settings;
    settings.sample_rate = library::SampleRate(16000);
    let mut tries = tries_1_4();
    tries.push(previous_1_4::Try {
        backend_name: library::BackendName("realtime".into()),
        failing: previous_1_4::Failing::Failure(previous_1_4::Failure::ServiceStatus(503)),
    });
    tries.push(previous_1_4::Try {
        backend_name: library::BackendName("realtime".into()),
        failing: previous_1_4::Failing::Failure(previous_1_4::Failure::Service(library::Detail(
            "quota".into(),
        ))),
    });
    previous_1_4::Job {
        job_id: library::JobId(id.into()),
        moment: library::Moment(100),
        state: library::State::Failed,
        delivery: library::Delivery::Pasted,
        backend_name_vector: vec![library::BackendName("realtime".into())],
        transcript_vector: vec![library::Transcript {
            backend_name: library::BackendName("realtime".into()),
            provider_id_option: Some(library::ProviderId("p1".into())),
            text: library::Text("kept text".into()),
        }],
        try_vector: tries,
        handing_option: None,
        audio: previous_1_4::Audio::Kept(library::Directory("/a".into())),
        live_location_option: None,
        recording_settings: settings,
        imported_text: previous_1_4::ImportedText(Some(library::Text("imported".into()))),
    }
}

/// A format-4 job with no snapshot field; used to prove v5 adds snapshots only
/// to active jobs while leaving settled history without one.
fn job_1_5(id: &str, state: library::State) -> previous_1_5::Job {
    let old = upgraded_job_1_4(id);
    previous_1_5::Job {
        job_id: old.job_id,
        moment: old.moment,
        state,
        delivery: old.delivery,
        backend_name_vector: old.backend_name_vector,
        transcript_vector: old.transcript_vector,
        try_vector: old.try_vector,
        handing_option: old.handing_option,
        audio: match old.audio {
            state::Audio::Kept(directory) => previous_1_5::Audio::Kept(directory),
            state::Audio::Erased => previous_1_5::Audio::Erased,
        },
        live_location_option: old.live_location_option,
        recording_settings: old.recording_settings,
        imported_text: previous_1_5::ImportedText(old.imported_text.0),
    }
}

impl EngineRecord for previous_1_5::Record {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(STATE_KEY)
    }
}

fn write_1_5(directory: &Path, record: previous_1_5::Record) {
    let descriptor = || {
        TableDescriptor::<previous_1_5::Record>::new(
            STATE_TABLE,
            FamilyName::new(STATE_FAMILY),
            previous_1_5::Record::schema_hash(),
        )
    };
    let mut engine = Engine::open(
        EngineOpen::new(directory.join("listener.matrix"), SchemaVersion::new(2))
            .with_family(&descriptor()),
    )
    .unwrap();
    let table = engine.register_table(descriptor()).unwrap();
    let commit = engine.begin_atomic_commit().assert(table, record);
    engine.commit_atomic(commit).unwrap();
}

#[test]
fn a_format_4_store_gains_snapshots_for_active_jobs_and_keeps_settled_history() {
    let directory = tempfile::tempdir().unwrap();
    let mut config = configuration();
    let first = config.backend_vector[0].clone();
    let renamed = |name: &str| library::Backend {
        backend_name: library::BackendName(name.into()),
        ..first.clone()
    };
    let second = renamed("second");
    let third = renamed("third");
    config
        .backend_vector
        .extend([second.clone(), third.clone()]);
    config.order = library::Order(vec![
        third.backend_name.clone(),
        second.backend_name.clone(),
    ]);
    let gone = library::BackendName("removed".into());
    let mut recording = job_1_5("recording", library::State::Recording);
    recording.backend_name_vector = vec![
        second.backend_name.clone(),
        gone.clone(),
        first.backend_name.clone(),
    ];
    recording.transcript_vector.clear();
    recording.try_vector.clear();
    recording.imported_text = previous_1_5::ImportedText(None);
    let mut waiting = job_1_5("waiting", library::State::Waiting);
    waiting.backend_name_vector = vec![gone];
    write_1_5(
        directory.path(),
        previous_1_5::Record {
            job_vector: vec![
                recording,
                waiting,
                job_1_5("settled", library::State::Failed),
            ],
            configuration: config,
            delivery_claim: previous_1_5::DeliveryClaim(None),
        },
    );
    let memory = definition(directory.path()).open().unwrap();
    let record = memory.inspect().unwrap();
    let active = record
        .job_vector
        .iter()
        .find(|job| job.job_id.0 == "recording")
        .unwrap();
    assert!(active.job_settings_option.is_some());
    let settled = record
        .job_vector
        .iter()
        .find(|job| job.job_id.0 == "settled")
        .unwrap();
    assert!(settled.job_settings_option.is_none());
    assert_eq!(settled, &upgraded_job_1_4("settled"));
    let settings = active.job_settings_option.as_ref().unwrap();
    assert_eq!(settings.backend_vector, vec![second.clone(), first]);
    let waiting = &record.job_vector[1];
    assert_eq!(
        waiting.job_settings_option.as_ref().unwrap().backend_vector,
        vec![third, second]
    );
    assert_eq!(
        settings.desktop_settings.wording,
        record.configuration.wording
    );
    let expected = record.clone();
    drop(memory);
    assert_eq!(
        definition(directory.path())
            .open()
            .unwrap()
            .inspect()
            .unwrap(),
        expected
    );
    let memory = definition(directory.path()).open().unwrap();
    let recovered = execute(&memory, operations::Input::Recover, 300, None);
    let operations::Output::Recovered(recovery) = recovered.output else {
        panic!("Recover did not recover the upgraded jobs")
    };
    let recording = library::JobId("recording".into());
    assert_eq!(recovery.hear.0, vec![recording.clone()]);
    assert_eq!(recovery.next, operations::Next::Nothing);
    let exhausted = execute(
        &memory,
        operations::Input::Record(operations::Record_Data {
            job_id: recording,
            hearing: library::Hearing::Exhausted(Vec::new()),
        }),
        301,
        None,
    );
    assert!(matches!(
        exhausted.output,
        operations::Output::Next(operations::Next::Deliverable(job))
            if job.ready.job_id.0 == "waiting"
    ));
}

/// The job `job_1_4` is, as the store keeps it now.
fn upgraded_job_1_4(id: &str) -> state::Job {
    let mut settings = configuration().recording_settings;
    settings.sample_rate = library::SampleRate(16000);
    let mut tries = upgraded_tries();
    tries.push(library::Try {
        backend_name: library::BackendName("realtime".into()),
        failing: library::Failing::Failure(library::Failure::ServiceStatus(503)),
    });
    tries.push(library::Try {
        backend_name: library::BackendName("realtime".into()),
        failing: library::Failing::Failure(library::Failure::Service(library::Detail(
            "quota".into(),
        ))),
    });
    state::Job {
        job_id: library::JobId(id.into()),
        moment: library::Moment(100),
        state: library::State::Failed,
        delivery: library::Delivery::Pasted,
        backend_name_vector: vec![library::BackendName("realtime".into())],
        transcript_vector: vec![library::Transcript {
            backend_name: library::BackendName("realtime".into()),
            provider_id_option: Some(library::ProviderId("p1".into())),
            text: library::Text("kept text".into()),
        }],
        try_vector: tries,
        handing_option: None,
        audio: state::Audio::Kept(library::Directory("/a".into())),
        live_location_option: None,
        recording_settings: settings,
        imported_text: state::ImportedText(Some(library::Text("imported".into()))),
        job_settings_option: None,
    }
}

#[test]
fn a_1_4_store_is_upgraded_its_configuration_taking_the_retranscription_delivery_and_the_words() {
    let directory = tempfile::tempdir().unwrap();
    let mut active = job_1_4("active");
    active.state = library::State::Recording;
    active.transcript_vector.clear();
    active.try_vector.clear();
    active.imported_text = previous_1_4::ImportedText(None);
    write_1_4(
        directory.path(),
        previous_1_4::Record {
            job_vector: vec![job_1_4("kept"), active],
            configuration: configuration_1_4(library::Delivery::Pasted),
            delivery_claim: previous_1_4::DeliveryClaim(Some(library::JobId("kept".into()))),
        },
    );

    let memory = definition(directory.path()).open().unwrap();
    let upgraded = memory.inspect().unwrap();
    assert_upgraded_recording(&upgraded);
    assert_eq!(upgraded.configuration.delivery, library::Delivery::Pasted);
    assert_additions(&upgraded.configuration);
    assert_eq!(
        upgraded.configuration.retranscription_delivery,
        retranscription_delivery()
    );
    assert_eq!(
        upgraded
            .configuration
            .wording
            .failure_wording
            .nothing_heard_words,
        nothing_heard_words()
    );
    // Every other value is the 1.4 record's.
    let mut kept = configuration();
    kept.delivery = library::Delivery::Pasted;
    assert_eq!(upgraded.configuration, kept);
    assert_eq!(upgraded.job_vector[0], upgraded_job_1_4("kept"));
    assert_eq!(
        upgraded.delivery_claim,
        state::DeliveryClaim(Some(library::JobId("kept".into())))
    );

    // The record is kept in the current format: it opens as it is.
    import(&memory, "later", "later text");
    let written = memory.inspect().unwrap();
    drop(memory);
    let engine = Engine::open(
        EngineOpen::new(
            directory.path().join("listener.matrix"),
            SchemaVersion::new(2),
        )
        .with_family(&<state::Record as super::Familial>::descriptor()),
    )
    .unwrap();
    assert_eq!(
        engine
            .catalog()
            .family_identity(&STATE_TABLE)
            .map(|identity| identity.schema_hash()),
        Some(state::Record::schema_hash())
    );
    drop(engine);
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
        _ => library::Hearing::Heard(library::Heard_Data {
            transcript: library::Transcript {
                backend_name: library::BackendName("realtime".into()),
                provider_id_option: None,
                text: library::Text("heard".into()),
            },
            try_vector: Vec::new(),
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
        execute(
            memory,
            operations::Input::Finish(operations::Finish_Data {
                job_id: job_id(),
                handing: library::Handing::Pasted,
            }),
            303,
            None,
        );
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
            operations::Output::Requeueing(operations::Requeueing::Requeued(_))
        ));
        let after = job_of(&memory, id);
        assert_eq!(after.state, library::State::Transcribing);
        assert_eq!(after.delivery, library::Delivery::Copied);
        assert_eq!(after.handing_option, None);
        assert!(after.try_vector.is_empty());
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
            library::Delivery::Pasted,
        )),
        300,
        None,
    );
    assert!(matches!(
        applied.output,
        operations::Output::Applying(operations::Applying::Applied(
            meta_signal_listener::Set::RetranscriptionDelivery(library::Delivery::Pasted)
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
