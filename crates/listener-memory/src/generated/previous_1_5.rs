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
pub struct DeliveryClaim(pub core::option::Option<listener_library::JobId>);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Record {
    pub job_vector: alloc::vec::Vec<Job>,
    pub configuration: listener_library::Configuration,
    pub delivery_claim: DeliveryClaim,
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
    pub try_vector: alloc::vec::Vec<listener_library::Try>,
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
pub enum Audio {
    Kept(listener_library::Directory),
    Erased,
}
#[rustfmt::skip]
impl ::signal::Contracted for Record {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-1224859871175114096i64),
        &[
            <Job as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Configuration as ::signal::Contracted>::CONTRACT_DIGEST,
            <DeliveryClaim as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for DeliveryClaim {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(4223625796567668735i64),
        &[<::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Job {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6922512909349491832i64),
        &[
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Moment as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::State as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Delivery as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::BackendName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Transcript as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Try as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Handing as ::signal::Contracted>::CONTRACT_DIGEST,
            <Audio as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::LiveLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::RecordingSettings as ::signal::Contracted>::CONTRACT_DIGEST,
            <ImportedText as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for ImportedText {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2238003042283670499i64),
        &[<::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Audio {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6553190711533066839i64),
        &[<::listener_library::Directory as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
