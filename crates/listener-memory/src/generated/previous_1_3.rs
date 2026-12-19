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
impl ::signal::Contracted for RecordingSettings {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7292734028235780327i64),
        &[
            <::listener_library::PulseServer as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::PulseApplicationName as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::SampleRate as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Channels as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::CaptureFragmentBytes as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::CaptureBufferBytes as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::PendingPcmFrames as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::OpusFrameDuration as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::OpusApplication as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::BitrateControl as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::EncodingComplexity as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioSignal as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioBandwidth as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::DiscontinuousTransmission as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::ForwardErrorCorrection as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::ExpectedPacketLoss as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::PagePackets as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioDurability as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::GapHandling as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Configuration {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5171086144757107976i64),
        &[
            <::listener_library::Backend as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Order as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Delivery as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Sequence as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioKept as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::TextKept as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Term as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Kilobits as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Source as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::HistoryLength as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::PasteProgram as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::CopyProgram as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::SecretProgram as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioDirectory as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::LiveDirectory as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Segmenting as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Stall as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Reopenings as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::StartDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::DesktopDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Budget as ::signal::Contracted>::CONTRACT_DIGEST,
            <RecordingSettings as ::signal::Contracted>::CONTRACT_DIGEST,
            <super::previous_1_4::Wording as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Audio {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-6553190711533066839i64),
        &[<::listener_library::Directory as ::signal::Contracted>::CONTRACT_DIGEST],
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
            <super::previous_1_4::Try as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Handing as ::signal::Contracted>::CONTRACT_DIGEST,
            <Audio as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::LiveLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <RecordingSettings as ::signal::Contracted>::CONTRACT_DIGEST,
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
impl ::signal::Contracted for Record {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-1224859871175114096i64),
        &[
            <Job as ::signal::Contracted>::CONTRACT_DIGEST,
            <Configuration as ::signal::Contracted>::CONTRACT_DIGEST,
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
