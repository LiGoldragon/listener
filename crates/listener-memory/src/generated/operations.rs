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
    pub quality_warning_vector: alloc::vec::Vec<signal_listener::QualityWarning>,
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
pub struct RememberFailure_Data {
    pub job_id: listener_library::JobId,
    pub r#try: listener_library::Try,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Length_Data {
    pub job_id: listener_library::JobId,
    pub milliseconds: listener_library::Milliseconds,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Input {
    Admit,
    Seal,
    Drop,
    Interrupt(listener_library::JobId),
    Requeue(listener_library::JobId),
    Record(Record_Data),
    Finish(listener_library::JobId),
    Prune,
    Forget(alloc::vec::Vec<listener_library::AudioLocation>),
    Last,
    Find(listener_library::JobId),
    Pending,
    Recollect,
    Apply(meta_signal_listener::Set),
    Import(Import_Data),
    Recover,
    AbortStart(listener_library::JobId),
    Advance,
    RememberFailure(RememberFailure_Data),
    Length(Length_Data),
    SetContinuity(meta_signal_listener::Continuity),
    SetRepeatLimit(core::option::Option<meta_signal_listener::RepeatLimit>),
    SetHearingRules(meta_signal_listener::HearingRules),
    SetWaitingSound(meta_signal_listener::WaitingSound),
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
    Requeueing(Requeueing),
    Next(Next),
    Pruned(alloc::vec::Vec<listener_library::AudioLocation>),
    Forgotten,
    Lasting(Lasting),
    Finding(Finding),
    Standing(alloc::vec::Vec<listener_library::JobState>),
    Recollected(alloc::vec::Vec<listener_library::Past>),
    Applying(Applying),
    Imported(listener_library::JobId),
    Recovered(Recovery),
    StartAborted(listener_library::JobId),
    FailureRemembered,
    LengthKept,
    ContinuitySetting(ContinuitySetting),
    RepeatLimitSetting(RepeatLimitSetting),
    HearingRulesSetting(HearingRulesSetting),
    WaitingSoundSetting(WaitingSoundSetting),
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
pub struct Interrupted(pub core::option::Option<listener_library::JobId>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Recovery {
    pub hear: Hear,
    pub interrupted: Interrupted,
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
    pub recording_settings: listener_library::RecordingSettings,
    pub start_deadline: listener_library::StartDeadline,
    pub waiting_sound: meta_signal_listener::WaitingSound,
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
    JobId(listener_library::JobId),
    Idle,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Dropping {
    JobId(listener_library::JobId),
    NothingRecording,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Interrupting {
    JobId(listener_library::JobId),
    NothingRecording,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Requeueing {
    JobId(listener_library::JobId),
    NoSuchJob(signal_listener::NoSuchJob),
    NoAudio(signal_listener::NoAudio),
    JobState(listener_library::JobState),
    NoBackend,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Ready_Data {
    pub ready: listener_library::Ready,
    pub quality_warning_vector: alloc::vec::Vec<signal_listener::QualityWarning>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Next {
    Ready(Ready_Data),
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
    Set(meta_signal_listener::Set),
    UnknownBackend(listener_library::UnknownBackend),
    InvalidValue,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum ContinuitySetting {
    Continuity(meta_signal_listener::Continuity),
    InvalidValue,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum RepeatLimitSetting {
    Accepted(core::option::Option<meta_signal_listener::RepeatLimit>),
    InvalidValue,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum HearingRulesSetting {
    HearingRules(meta_signal_listener::HearingRules),
    InvalidValue,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum WaitingSoundSetting {
    WaitingSound(meta_signal_listener::WaitingSound),
    InvalidValue,
}
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(6470453718742792518i64),
    &[
        ::listener_library::DIGEST,
        ::meta_signal_listener::DIGEST,
        ::signal_listener::DIGEST,
    ],
);
