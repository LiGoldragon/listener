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
pub struct RecordingSettings {
    pub pulse_server: listener_library::PulseServer,
    pub pulse_application_name: listener_library::PulseApplicationName,
    pub sample_rate: listener_library::SampleRate,
    pub channels: listener_library::Channels,
    pub capture_fragment_bytes: listener_library::CaptureFragmentBytes,
    pub capture_buffer_bytes: listener_library::CaptureBufferBytes,
    pub pending_pcm_frames: listener_library::PendingPcmFrames,
    pub opus_frame_duration: listener_library::OpusFrameDuration,
    pub opus_application: listener_library::OpusApplication,
    pub bitrate_control: listener_library::BitrateControl,
    pub encoding_complexity: listener_library::EncodingComplexity,
    pub audio_signal: listener_library::AudioSignal,
    pub audio_bandwidth: listener_library::AudioBandwidth,
    pub discontinuous_transmission: listener_library::DiscontinuousTransmission,
    pub forward_error_correction: listener_library::ForwardErrorCorrection,
    pub expected_packet_loss: listener_library::ExpectedPacketLoss,
    pub page_packets: listener_library::PagePackets,
    pub audio_durability: listener_library::AudioDurability,
    pub gap_handling: listener_library::GapHandling,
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
    pub recording_settings: RecordingSettings,
    pub wording: super::previous_1_4::Wording,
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
    pub try_vector: alloc::vec::Vec<super::previous_1_4::Try>,
    pub handing_option: core::option::Option<listener_library::Handing>,
    pub audio: Audio,
    pub live_location_option: core::option::Option<listener_library::LiveLocation>,
    pub recording_settings: RecordingSettings,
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
    ::signal::ContractDigest(-8313602577529688204i64),
    &[::listener_library::DIGEST, super::previous_1_4::DIGEST],
);
