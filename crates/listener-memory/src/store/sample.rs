//! The configuration the tests keep: the one the 1.1.0 fixture was written
//! with (listener-tests, fixtures/writer-1.1.0), with the words 1.2.0 showed,
//! which an upgraded store takes.

use crate::previous;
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
        },
        wording: wording(),
    }
}

/// The words 1.2.0 showed, as the upgrade decodes them.
pub(super) fn wording() -> current::Wording {
    super::upgrade::wording_1_2().unwrap_or_else(|_| panic!("the frozen words decode"))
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
