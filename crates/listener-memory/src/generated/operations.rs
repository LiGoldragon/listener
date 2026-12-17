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
pub struct Record_Data {
    pub job_id: listener_library::JobId,
    pub hearing: listener_library::Hearing,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Finish_Data {
    pub job_id: listener_library::JobId,
    pub handing: listener_library::Handing,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Import_Data {
    pub moment: listener_library::Moment,
    pub text: listener_library::Text,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Input {
    Admit(listener_library::Options),
    Seal,
    Drop,
    Interrupt(listener_library::JobId),
    Requeue(listener_library::JobId),
    Tries(listener_library::JobId),
    Record(Record_Data),
    ForgetLive(listener_library::JobId),
    Finish(Finish_Data),
    Prune,
    Forget(alloc::vec::Vec<listener_library::AudioLocation>),
    Last,
    Find(listener_library::JobId),
    Pending,
    Recollect,
    Apply(meta_signal_listener::Set),
    Settings,
    Import(Import_Data),
    Recover,
    AbortStart(listener_library::JobId),
    Advance,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Trial_Data {
    pub backend_vector: alloc::vec::Vec<listener_library::Backend>,
    pub term_vector: alloc::vec::Vec<listener_library::Term>,
    pub live_location_option: core::option::Option<listener_library::LiveLocation>,
    pub segmenting: listener_library::Segmenting,
    pub stall: listener_library::Stall,
    pub reopenings: listener_library::Reopenings,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Output {
    Admitting(Admitting),
    Sealing(Sealing),
    Dropping(Dropping),
    Interrupting(Interrupting),
    LiveForgotten,
    Requeueing(Requeueing),
    Trial(Trial_Data),
    Next(Next),
    Pruned(alloc::vec::Vec<listener_library::AudioLocation>),
    Forgotten,
    Lasting(Lasting),
    Finding(Finding),
    Standing(alloc::vec::Vec<listener_library::JobState>),
    Recollected(alloc::vec::Vec<listener_library::Past>),
    Applying(Applying),
    Configuration(listener_library::Configuration),
    Imported(listener_library::JobId),
    Recovered(Recovery),
    StartAborted(listener_library::JobId),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Execution {
    pub input: Input,
    pub moment: listener_library::Moment,
    pub job_id_option: core::option::Option<listener_library::JobId>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Changes {
    pub job_change_vector: alloc::vec::Vec<signal_listener::JobChange>,
    pub set_option: core::option::Option<meta_signal_listener::Set>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Committed {
    pub output: Output,
    pub changes: Changes,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Hear(pub alloc::vec::Vec<listener_library::JobId>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Recovery {
    pub hear: Hear,
    pub next: Next,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Fresh_Data {
    pub kilobits: listener_library::Kilobits,
    pub source: listener_library::Source,
    pub audio_location: listener_library::AudioLocation,
    pub live_location_option: core::option::Option<listener_library::LiveLocation>,
    pub recording_settings: listener_library::RecordingSettings,
    pub start_deadline: listener_library::StartDeadline,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Admitting {
    Fresh(Fresh_Data),
    Running,
    NoBackend,
    UnknownBackend(listener_library::UnknownBackend),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Sealing {
    Running(listener_library::JobId),
    Idle,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Dropping {
    Dropped(listener_library::JobId),
    NothingRecording,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Interrupting {
    Interrupted(listener_library::JobId),
    NothingRecording,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Requeueing {
    Requeued(listener_library::JobId),
    NoSuchJob(signal_listener::NoSuchJob),
    NoAudio(signal_listener::NoAudio),
    InProgress(listener_library::JobState),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Deliverable_Data {
    pub ready: listener_library::Ready,
    pub paste_program: listener_library::PasteProgram,
    pub copy_program: listener_library::CopyProgram,
    pub desktop_deadline: listener_library::DesktopDeadline,
    pub wording: listener_library::Wording,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Next {
    Deliverable(Deliverable_Data),
    Nothing,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Lasting {
    Ready(listener_library::Ready),
    NothingKept,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Finding {
    Ready(listener_library::Ready),
    NoSuchJob(signal_listener::NoSuchJob),
    NothingKept,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Applying {
    Applied(meta_signal_listener::Set),
    UnknownBackend(listener_library::UnknownBackend),
    InvalidValue,
}
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(3496903425031151949i64),
    &[
        ::listener_library::DIGEST,
        ::meta_signal_listener::DIGEST,
        ::signal_listener::DIGEST,
    ],
);
