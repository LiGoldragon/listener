#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    unused_extern_crates,
    clippy::type_complexity
)]
#[rustfmt::skip]
extern crate alloc;
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Failure {
    ProgramUnstarted(listener_library::Detail),
    ProgramWithoutInput,
    ProgramUnobserved(listener_library::Detail),
    TextUnsupplied(listener_library::Detail),
    ProgramEnded(listener_library::Detail),
    KeyUnsupplied,
    AudioUnreadable,
    DeadlineReached,
    AddressRefused,
    ModelInvalid,
    ExchangeIncomplete,
    ServiceStatus(i64),
    ResponseMalformed,
    LiveUnsupported,
    FormatInvalid,
    StallInvalid,
    ReopeningsInvalid,
    LiveAudioUnreadable,
    LiveAddressRefused,
    LiveEventMalformed,
    StreamStalled,
    LiveDeadlineReached,
    ServiceClosedOpening,
    ServiceClosedSegments,
    SessionRejected,
    Network(listener_library::Detail),
    Service(listener_library::Detail),
    RuntimeUnbuilt(listener_library::Detail),
    BusUnreachable(listener_library::Detail),
    NotificationFailed(listener_library::Detail),
    NotificationUnidentified,
    Described(listener_library::Detail),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Failing {
    Failure(Failure),
    Unobserved(nexus::Unobserved),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Try {
    pub backend_name: listener_library::BackendName,
    pub failing: Failing,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct FailureWording {
    pub program_unstarted_words: listener_library::ProgramUnstartedWords,
    pub program_without_input_words: listener_library::ProgramWithoutInputWords,
    pub program_unobserved_words: listener_library::ProgramUnobservedWords,
    pub text_unsupplied_words: listener_library::TextUnsuppliedWords,
    pub program_ended_words: listener_library::ProgramEndedWords,
    pub key_unsupplied_words: listener_library::KeyUnsuppliedWords,
    pub audio_unreadable_words: listener_library::AudioUnreadableWords,
    pub deadline_reached_words: listener_library::DeadlineReachedWords,
    pub address_refused_words: listener_library::AddressRefusedWords,
    pub model_invalid_words: listener_library::ModelInvalidWords,
    pub exchange_incomplete_words: listener_library::ExchangeIncompleteWords,
    pub service_status_words: listener_library::ServiceStatusWords,
    pub response_malformed_words: listener_library::ResponseMalformedWords,
    pub live_unsupported_words: listener_library::LiveUnsupportedWords,
    pub format_invalid_words: listener_library::FormatInvalidWords,
    pub stall_invalid_words: listener_library::StallInvalidWords,
    pub reopenings_invalid_words: listener_library::ReopeningsInvalidWords,
    pub live_audio_unreadable_words: listener_library::LiveAudioUnreadableWords,
    pub live_address_refused_words: listener_library::LiveAddressRefusedWords,
    pub live_event_malformed_words: listener_library::LiveEventMalformedWords,
    pub stream_stalled_words: listener_library::StreamStalledWords,
    pub live_deadline_reached_words: listener_library::LiveDeadlineReachedWords,
    pub service_closed_opening_words: listener_library::ServiceClosedOpeningWords,
    pub service_closed_segments_words: listener_library::ServiceClosedSegmentsWords,
    pub session_rejected_words: listener_library::SessionRejectedWords,
    pub network_words: listener_library::NetworkWords,
    pub service_words: listener_library::ServiceWords,
    pub runtime_unbuilt_words: listener_library::RuntimeUnbuiltWords,
    pub bus_unreachable_words: listener_library::BusUnreachableWords,
    pub notification_failed_words: listener_library::NotificationFailedWords,
    pub notification_unidentified_words: listener_library::NotificationUnidentifiedWords,
    pub described_words: listener_library::DescribedWords,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Wording {
    pub application_name: listener_library::ApplicationName,
    pub notice_wording: listener_library::NoticeWording,
    pub failure_wording: FailureWording,
    pub unobserved_wording: listener_library::UnobservedWording,
    pub interruption_wording: listener_library::InterruptionWording,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Configuration {
    pub backend_vector: alloc::vec::Vec<listener_library::Backend>,
    pub order: listener_library::Order,
    pub delivery: listener_library::Delivery,
    pub sequence: listener_library::Sequence,
    pub audio_kept: listener_library::AudioKept,
    pub text_kept: listener_library::TextKept,
    pub term_vector: alloc::vec::Vec<listener_library::Term>,
    pub kilobits: listener_library::Kilobits,
    pub source: listener_library::Source,
    pub history_length: listener_library::HistoryLength,
    pub paste_program: listener_library::PasteProgram,
    pub copy_program: listener_library::CopyProgram,
    pub secret_program: listener_library::SecretProgram,
    pub audio_directory: listener_library::AudioDirectory,
    pub live_directory: listener_library::LiveDirectory,
    pub segmenting: listener_library::Segmenting,
    pub stall: listener_library::Stall,
    pub reopenings: listener_library::Reopenings,
    pub start_deadline: listener_library::StartDeadline,
    pub desktop_deadline: listener_library::DesktopDeadline,
    pub budget: listener_library::Budget,
    pub recording_settings: listener_library::RecordingSettings,
    pub wording: Wording,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Audio {
    Kept(listener_library::Directory),
    Erased,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ImportedText(pub core::option::Option<listener_library::Text>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Job {
    pub job_id: listener_library::JobId,
    pub moment: listener_library::Moment,
    pub state: listener_library::State,
    pub delivery: listener_library::Delivery,
    pub backend_name_vector: alloc::vec::Vec<listener_library::BackendName>,
    pub transcript_vector: alloc::vec::Vec<listener_library::Transcript>,
    pub try_vector: alloc::vec::Vec<Try>,
    pub handing_option: core::option::Option<listener_library::Handing>,
    pub audio: Audio,
    pub live_location_option: core::option::Option<listener_library::LiveLocation>,
    pub recording_settings: listener_library::RecordingSettings,
    pub imported_text: ImportedText,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct DeliveryClaim(pub core::option::Option<listener_library::JobId>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Record {
    pub job_vector: alloc::vec::Vec<Job>,
    pub configuration: Configuration,
    pub delivery_claim: DeliveryClaim,
}
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(1760131515348510363i64),
    &[::nexus::DIGEST, ::listener_library::DIGEST],
);
