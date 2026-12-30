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
pub struct Capture {
    pub kilobits: listener_library::Kilobits,
    pub source: listener_library::Source,
    pub audio_location: listener_library::AudioLocation,
    pub recording_settings: listener_library::RecordingSettings,
    pub waiting_sound: meta_signal_listener::WaitingSound,
}
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(-1982902910312969779i64),
    &[::listener_library::DIGEST, ::meta_signal_listener::DIGEST],
);
