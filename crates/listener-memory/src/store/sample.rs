//! The configuration the tests keep, and the one the 1.1.0 fixture was
//! written with (tests/fixtures/writer-1.1.0).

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
    }
}
