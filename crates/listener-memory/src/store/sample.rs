//! The configuration the tests keep: the one the 1.1.0 fixture was written
//! with (listener-tests, fixtures/writer-1.1.0), with the words 1.2.0 showed,
//! which an upgraded store takes, and the level interval, the retranscription
//! delivery and the nothing-heard words it takes too.

use super::upgrade::Completing as _;
use crate::{previous, previous_1_3, previous_1_4};
use listener_library as current;

pub(super) fn configuration() -> current::Configuration {
    current::Configuration {
        backend_vector: vec![current::Backend {
            backend_name: current::BackendName("realtime".into()),
            protocol: current::Protocol::OpenAiRealtimeTranscription(current::Streaming {
                sample_rate: current::SampleRate(24000),
                chunk: current::Chunk(current::Milliseconds(100)),
                shortest: current::Shortest(current::Milliseconds(100)),
            }),
            service_address: current::ServiceAddress("wss://realtime.invalid".into()),
            model_name: current::ModelName("m".into()),
            secret_entry: current::SecretEntry("k".into()),
            language: current::Language("en".into()),
            instruction: current::Instruction("verbatim".into()),
            timeout: current::Timeout(current::Seconds(13)),
        }],
        order: current::Order(vec![current::BackendName("realtime".into())]),
        delivery: current::Delivery::Kept,
        retranscription_delivery: retranscription_delivery(),
        sequence: current::Sequence::AsRecorded,
        audio_kept: current::AudioKept(current::Retention::Forever),
        text_kept: current::TextKept(current::Retention::Forever),
        term_vector: vec![current::Term("Listener".into())],
        kilobits: current::Kilobits(24),
        source: current::Source::Named(current::SourceName("fixture.monitor".into())),
        history_length: current::HistoryLength(20),
        paste_program: current::PasteProgram(current::Program("/p".into())),
        copy_program: current::CopyProgram(current::Program("/c".into())),
        secret_program: current::SecretProgram(current::Program("/s".into())),
        audio_directory: current::AudioDirectory(current::Directory("/a".into())),
        live_directory: current::LiveDirectory(current::Directory("/l".into())),
        segmenting: current::Segmenting {
            quiet: current::Quiet(current::Decibels(-50)),
            pause: current::Pause(current::Milliseconds(600)),
            longest: current::Longest(current::Seconds(30)),
            joiner: current::Joiner(current::Text(" ".into())),
        },
        stall: current::Stall(current::Seconds(5)),
        reopenings: current::Reopenings(3),
        start_deadline: current::StartDeadline(current::Seconds(2)),
        desktop_deadline: current::DesktopDeadline(current::Seconds(5)),
        budget: current::Budget(current::TextBudget {
            node_limit: current::NodeLimit(1024),
            depth_limit: current::DepthLimit(64),
        }),
        recording_settings: current::RecordingSettings {
            pulse_server: current::PulseServer::Default,
            pulse_application_name: current::PulseApplicationName("fixture".into()),
            sample_rate: current::SampleRate(48000),
            channels: current::Channels::Mono,
            capture_fragment_bytes: current::CaptureFragmentBytes(3840),
            capture_buffer_bytes: current::CaptureBufferBytes(15360),
            pending_pcm_frames: current::PendingPcmFrames(9600),
            opus_frame_duration: current::OpusFrameDuration::TwentyMilliseconds,
            opus_application: current::OpusApplication::Voice,
            bitrate_control: current::BitrateControl::Variable,
            encoding_complexity: current::EncodingComplexity(5),
            audio_signal: current::AudioSignal::Voice,
            audio_bandwidth: current::AudioBandwidth::Fullband,
            discontinuous_transmission: current::DiscontinuousTransmission::Disabled,
            forward_error_correction: current::ForwardErrorCorrection::Disabled,
            expected_packet_loss: current::ExpectedPacketLoss(0),
            page_packets: current::PagePackets(1),
            audio_durability: current::AudioDurability::SyncEachPage,
            gap_handling: current::GapHandling::Interrupt,
            level_interval: level_interval(),
        },
        wording: wording(),
    }
}

/// The words 1.2.0 showed, as the 1.4 store kept them: without the words of
/// nothing heard.
pub(super) fn wording_1_4() -> previous_1_4::Wording {
    super::upgrade::wording_1_2().unwrap_or_else(|_| panic!("the frozen words decode"))
}

/// The words an upgraded store has: those 1.2.0 showed, with the words of
/// nothing heard an upgrade gives.
pub(super) fn wording() -> current::Wording {
    wording_1_4().completed(additions())
}

/// The two values an upgrade gives that the 1.4 store did not keep.
fn additions() -> super::upgrade::Additions {
    super::upgrade::additions_1_5().unwrap_or_else(|_| panic!("the frozen additions decode"))
}

/// The delivery an upgraded store takes for retranscribing, as the upgrade
/// decodes it.
pub(super) fn retranscription_delivery() -> current::RetranscriptionDelivery {
    additions().retranscription_delivery
}

/// The words an upgraded store takes for nothing heard, as the upgrade
/// decodes them.
pub(super) fn nothing_heard_words() -> current::NothingHeardWords {
    additions().nothing_heard_words
}

/// The interval an upgraded store takes for its level, as the upgrade decodes it.
pub(super) fn level_interval() -> current::LevelInterval {
    super::upgrade::level_1_4().unwrap_or_else(|_| panic!("the frozen level interval decodes"))
}

/// Recording settings as 1.3 kept them: the current ones without their level
/// interval.
pub(super) fn recording_settings_1_3(
    settings: current::RecordingSettings,
) -> previous_1_3::RecordingSettings {
    previous_1_3::RecordingSettings {
        pulse_server: settings.pulse_server,
        pulse_application_name: settings.pulse_application_name,
        sample_rate: settings.sample_rate,
        channels: settings.channels,
        capture_fragment_bytes: settings.capture_fragment_bytes,
        capture_buffer_bytes: settings.capture_buffer_bytes,
        pending_pcm_frames: settings.pending_pcm_frames,
        opus_frame_duration: settings.opus_frame_duration,
        opus_application: settings.opus_application,
        bitrate_control: settings.bitrate_control,
        encoding_complexity: settings.encoding_complexity,
        audio_signal: settings.audio_signal,
        audio_bandwidth: settings.audio_bandwidth,
        discontinuous_transmission: settings.discontinuous_transmission,
        forward_error_correction: settings.forward_error_correction,
        expected_packet_loss: settings.expected_packet_loss,
        page_packets: settings.page_packets,
        audio_durability: settings.audio_durability,
        gap_handling: settings.gap_handling,
    }
}

/// The same configuration in the 1.3 types: what the upgrade reads.
pub(super) fn configuration_1_3() -> previous_1_3::Configuration {
    let configuration = configuration();
    previous_1_3::Configuration {
        backend_vector: configuration.backend_vector,
        order: configuration.order,
        delivery: configuration.delivery,
        sequence: configuration.sequence,
        audio_kept: configuration.audio_kept,
        text_kept: configuration.text_kept,
        term_vector: configuration.term_vector,
        kilobits: configuration.kilobits,
        source: configuration.source,
        history_length: configuration.history_length,
        paste_program: configuration.paste_program,
        copy_program: configuration.copy_program,
        secret_program: configuration.secret_program,
        audio_directory: configuration.audio_directory,
        live_directory: configuration.live_directory,
        segmenting: configuration.segmenting,
        stall: configuration.stall,
        reopenings: configuration.reopenings,
        start_deadline: configuration.start_deadline,
        desktop_deadline: configuration.desktop_deadline,
        budget: configuration.budget,
        recording_settings: recording_settings_1_3(configuration.recording_settings),
        wording: wording_1_4(),
    }
}

/// The same configuration in the 1.4 types, which hold no retranscription
/// delivery: what the upgrade reads. Its delivery is `delivery`.
pub(super) fn configuration_1_4(delivery: current::Delivery) -> previous_1_4::Configuration {
    let configuration = configuration();
    previous_1_4::Configuration {
        backend_vector: configuration.backend_vector,
        order: configuration.order,
        delivery,
        sequence: configuration.sequence,
        audio_kept: configuration.audio_kept,
        text_kept: configuration.text_kept,
        term_vector: configuration.term_vector,
        kilobits: configuration.kilobits,
        source: configuration.source,
        history_length: configuration.history_length,
        paste_program: configuration.paste_program,
        copy_program: configuration.copy_program,
        secret_program: configuration.secret_program,
        audio_directory: configuration.audio_directory,
        live_directory: configuration.live_directory,
        segmenting: configuration.segmenting,
        stall: configuration.stall,
        reopenings: configuration.reopenings,
        start_deadline: configuration.start_deadline,
        desktop_deadline: configuration.desktop_deadline,
        budget: configuration.budget,
        recording_settings: configuration.recording_settings,
        wording: wording_1_4(),
    }
}

/// The same configuration in the 1.1.0 types: what the upgrade reads.
pub(super) fn configuration_1_1_0() -> previous::Configuration {
    previous::Configuration {
        backend_vector: vec![previous::Backend {
            backend_name: previous::BackendName("realtime".into()),
            protocol: previous::Protocol::OpenAiRealtimeTranscription(previous::Streaming {
                sample_rate: previous::SampleRate(24000),
                chunk: previous::Chunk(previous::Milliseconds(100)),
                shortest: previous::Shortest(previous::Milliseconds(100)),
            }),
            service_address: previous::ServiceAddress("wss://realtime.invalid".into()),
            model_name: previous::ModelName("m".into()),
            secret_entry: previous::SecretEntry("k".into()),
            language: previous::Language("en".into()),
            instruction: previous::Instruction("verbatim".into()),
            timeout: previous::Timeout(previous::Seconds(13)),
        }],
        order: previous::Order(vec![previous::BackendName("realtime".into())]),
        delivery: previous::Delivery::Kept,
        sequence: previous::Sequence::AsRecorded,
        audio_kept: previous::AudioKept(previous::Retention::Forever),
        text_kept: previous::TextKept(previous::Retention::Forever),
        term_vector: vec![previous::Term("Listener".into())],
        kilobits: previous::Kilobits(24),
        source: previous::Source::Named(previous::SourceName("fixture.monitor".into())),
        history_length: previous::HistoryLength(20),
        paste_program: previous::PasteProgram(previous::Program("/p".into())),
        copy_program: previous::CopyProgram(previous::Program("/c".into())),
        secret_program: previous::SecretProgram(previous::Program("/s".into())),
        audio_directory: previous::AudioDirectory(previous::Directory("/a".into())),
        live_directory: previous::LiveDirectory(previous::Directory("/l".into())),
        segmenting: previous::Segmenting {
            quiet: previous::Quiet(previous::Decibels(-50)),
            pause: previous::Pause(previous::Milliseconds(600)),
            longest: previous::Longest(previous::Seconds(30)),
            joiner: previous::Joiner(previous::Text(" ".into())),
        },
        stall: previous::Stall(previous::Seconds(5)),
        reopenings: previous::Reopenings(3),
        start_deadline: previous::StartDeadline(previous::Seconds(2)),
        desktop_deadline: previous::DesktopDeadline(previous::Seconds(5)),
        budget: previous::Budget(previous::DatomReadingBudget {
            reading_steps: previous::ReadingSteps(1024),
            reading_depth: previous::ReadingDepth(64),
        }),
        recording_settings: previous::RecordingSettings {
            pulse_server: previous::PulseServer::Default,
            pulse_application_name: previous::PulseApplicationName("fixture".into()),
            sample_rate: previous::SampleRate(48000),
            channels: previous::Channels::Mono,
            capture_fragment_bytes: previous::CaptureFragmentBytes(3840),
            capture_buffer_bytes: previous::CaptureBufferBytes(15360),
            pending_pcm_frames: previous::PendingPcmFrames(9600),
            opus_frame_duration: previous::OpusFrameDuration::TwentyMilliseconds,
            opus_application: previous::OpusApplication::Voice,
            bitrate_control: previous::BitrateControl::Variable,
            encoding_complexity: previous::EncodingComplexity(5),
            audio_signal: previous::AudioSignal::Voice,
            audio_bandwidth: previous::AudioBandwidth::Fullband,
            discontinuous_transmission: previous::DiscontinuousTransmission::Disabled,
            forward_error_correction: previous::ForwardErrorCorrection::Disabled,
            expected_packet_loss: previous::ExpectedPacketLoss(0),
            page_packets: previous::PagePackets(1),
            audio_durability: previous::AudioDurability::SyncEachPage,
            gap_handling: previous::GapHandling::Interrupt,
        },
    }
}
