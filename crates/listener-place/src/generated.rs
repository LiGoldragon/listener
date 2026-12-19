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
pub struct Create_Data {
    pub publication_capacity: PublicationCapacity,
    pub configuration: listener_library::Configuration,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Startup {
    Create(Create_Data),
    Open(PublicationCapacity),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PublicationCapacity(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum StartFailure {
    StartupUnreadable,
    StartupInvalid(listener_library::Detail),
    BootstrapUnreadable(listener_library::Detail),
    AdmissionInvalid(listener_library::Detail),
    RuntimeForeign,
    StoreRefused(listener_library::Detail),
    TranslatorUnobservable(listener_library::Detail),
    RuntimeUnwatched,
    PeerCredentialsUnreadable(listener_library::Detail),
    Io(listener_library::Detail),
}
#[rustfmt::skip]
impl ::signal::Contracted for Startup {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7556125724559099299i64),
        &[
            <PublicationCapacity as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Configuration as ::signal::Contracted>::CONTRACT_DIGEST,
            <PublicationCapacity as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for PublicationCapacity {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7501430556676678250i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for StartFailure {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3667062631909863837i64),
        &[
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
