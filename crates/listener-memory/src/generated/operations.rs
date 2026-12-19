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
impl ::signal::Contracted for Input {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(5636200565689046574i64),
        &[
            <::listener_library::Options as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Hearing as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Handing as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::meta_signal_listener::Set as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Moment as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Output {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-830248213227248149i64),
        &[
            <Admitting as ::signal::Contracted>::CONTRACT_DIGEST,
            <Sealing as ::signal::Contracted>::CONTRACT_DIGEST,
            <Dropping as ::signal::Contracted>::CONTRACT_DIGEST,
            <Interrupting as ::signal::Contracted>::CONTRACT_DIGEST,
            <Requeueing as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Backend as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Term as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::LiveLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Segmenting as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Stall as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Reopenings as ::signal::Contracted>::CONTRACT_DIGEST,
            <Next as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <Lasting as ::signal::Contracted>::CONTRACT_DIGEST,
            <Finding as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobState as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Past as ::signal::Contracted>::CONTRACT_DIGEST,
            <Applying as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Configuration as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <Recovery as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Execution {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3900535227636285433i64),
        &[
            <Input as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Moment as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Changes {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-7522008968886204638i64),
        &[
            <::signal_listener::JobChange as ::signal::Contracted>::CONTRACT_DIGEST,
            <::meta_signal_listener::Set as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Committed {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6483383940758072018i64),
        &[
            <Output as ::signal::Contracted>::CONTRACT_DIGEST,
            <Changes as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Recovery {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(5274485215093730695i64),
        &[
            <Hear as ::signal::Contracted>::CONTRACT_DIGEST,
            <Next as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Hear {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(8432366635836886387i64),
        &[<::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Admitting {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-36601525501990070i64),
        &[
            <::listener_library::Kilobits as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Source as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::LiveLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::RecordingSettings as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::StartDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::UnknownBackend as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Sealing {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-8074190644603803302i64),
        &[<::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Dropping {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6748518705101343411i64),
        &[<::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Interrupting {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3666634140441584513i64),
        &[<::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Requeueing {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-9039630556719260388i64),
        &[
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_listener::NoSuchJob as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_listener::NoAudio as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobState as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Next {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-2498004083034808478i64),
        &[
            <::listener_library::Ready as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::PasteProgram as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::CopyProgram as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::DesktopDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Wording as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Lasting {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-394772355870020250i64),
        &[<::listener_library::Ready as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Finding {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5299713823629955468i64),
        &[
            <::listener_library::Ready as ::signal::Contracted>::CONTRACT_DIGEST,
            <::signal_listener::NoSuchJob as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Applying {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(60959366288100527i64),
        &[
            <::meta_signal_listener::Set as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::UnknownBackend as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
