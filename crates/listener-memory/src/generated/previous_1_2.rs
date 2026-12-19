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
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct NodeLimit(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct DepthLimit(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TextBudget {
    pub node_limit: NodeLimit,
    pub depth_limit: DepthLimit,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Budget(pub TextBudget);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Configuration {
    pub backend_vector: alloc::vec::Vec<super::previous::Backend>,
    pub order: super::previous::Order,
    pub delivery: super::previous::Delivery,
    pub sequence: super::previous::Sequence,
    pub audio_kept: super::previous::AudioKept,
    pub text_kept: super::previous::TextKept,
    pub term_vector: alloc::vec::Vec<super::previous::Term>,
    pub kilobits: super::previous::Kilobits,
    pub source: super::previous::Source,
    pub history_length: super::previous::HistoryLength,
    pub paste_program: super::previous::PasteProgram,
    pub copy_program: super::previous::CopyProgram,
    pub secret_program: super::previous::SecretProgram,
    pub audio_directory: super::previous::AudioDirectory,
    pub live_directory: super::previous::LiveDirectory,
    pub segmenting: super::previous::Segmenting,
    pub stall: super::previous::Stall,
    pub reopenings: super::previous::Reopenings,
    pub start_deadline: super::previous::StartDeadline,
    pub desktop_deadline: super::previous::DesktopDeadline,
    pub budget: Budget,
    pub recording_settings: super::previous::RecordingSettings,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Rejection {
    Unadmitted,
    Undecodable,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Unobserved {
    Unsubmitted,
    Rejected(Rejection),
    Unanswered,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Failing {
    Failure(super::previous::Failure),
    Unobserved(Unobserved),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Try {
    pub backend_name: super::previous::BackendName,
    pub failing: Failing,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Job {
    pub job_id: super::previous::JobId,
    pub moment: super::previous::Moment,
    pub state: super::previous::State,
    pub delivery: super::previous::Delivery,
    pub backend_name_vector: alloc::vec::Vec<super::previous::BackendName>,
    pub transcript_vector: alloc::vec::Vec<super::previous::Transcript>,
    pub try_vector: alloc::vec::Vec<Try>,
    pub handing_option: core::option::Option<super::previous::Handing>,
    pub audio_keeping: super::previous::AudioKeeping,
    pub live_location_option: core::option::Option<super::previous::LiveLocation>,
    pub recording_settings: super::previous::RecordingSettings,
    pub imported_text: super::previous::ImportedText,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Record {
    pub job_vector: alloc::vec::Vec<Job>,
    pub configuration: Configuration,
    pub delivery_claim: super::previous::DeliveryClaim,
}
#[rustfmt::skip]
impl ::signal::Contracted for NodeLimit {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-7170262161124084019i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for DepthLimit {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-1980007094570116458i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for TextBudget {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5291532895349753849i64),
        &[
            <NodeLimit as ::signal::Contracted>::CONTRACT_DIGEST,
            <DepthLimit as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Configuration {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1049413261952810910i64),
        &[
            <super::previous::Backend as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Order as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Delivery as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Sequence as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::AudioKept as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::TextKept as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Term as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Kilobits as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Source as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::HistoryLength as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::PasteProgram as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::CopyProgram as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::SecretProgram as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::AudioDirectory as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::LiveDirectory as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Segmenting as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Stall as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Reopenings as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::StartDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::DesktopDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
            <Budget as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::RecordingSettings as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Budget {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5251248425813250251i64),
        &[<TextBudget as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Rejection {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2193387504629122470i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Unobserved {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5254027738176316670i64),
        &[<Rejection as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Failing {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-1381743144708766197i64),
        &[
            <super::previous::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
            <Unobserved as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Try {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(8222197352592709506i64),
        &[
            <super::previous::BackendName as ::signal::Contracted>::CONTRACT_DIGEST,
            <Failing as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Job {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-4397832760111614181i64),
        &[
            <super::previous::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Moment as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::State as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Delivery as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::BackendName as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Transcript as ::signal::Contracted>::CONTRACT_DIGEST,
            <Try as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::Handing as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::AudioKeeping as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::LiveLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::RecordingSettings as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::ImportedText as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Record {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3802222422447565485i64),
        &[
            <Job as ::signal::Contracted>::CONTRACT_DIGEST,
            <Configuration as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous::DeliveryClaim as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
