//! The one supported Listener store upgrade: the 1.1.0 store.
//!
//! 1.1.0 kept its state in the bare `memory` kernel, one table `listener`,
//! one row `state`, in the file `listener.memory`. The engine copies that file
//! to `listener.matrix` on open and leaves the table readable. The row is
//! decoded with Listener 1.1.0's own types (`previous`, frozen in
//! `ethos/previous.ethos`, importing nothing), then converted into the current
//! types field by field and arm by arm: every struct field is named and no
//! enum match has a wildcard arm, so a later change to a current type breaks
//! this module at compile time instead of misreading an old row.

use crate::previous;
use crate::state;
use listener_library as current;
use matrix_engine::StorageKernelTable;

/// The kernel table 1.1.0 wrote.
pub(super) const LEGACY_TABLE: &str = "listener";
/// The row 1.1.0 wrote in it.
pub(super) const LEGACY_KEY: &str = "state";

pub(super) const LEGACY: StorageKernelTable<&'static str, previous::Record> =
    StorageKernelTable::new(LEGACY_TABLE);

/// A value as 1.1.0 kept it, turned into the value the store keeps now.
pub(super) trait Upgrading {
    type Current;
    fn upgrade(self) -> Self::Current;
}

/// Plain values keep themselves.
impl Upgrading for String {
    type Current = String;
    fn upgrade(self) -> Self::Current {
        self
    }
}

impl Upgrading for i64 {
    type Current = i64;
    fn upgrade(self) -> Self::Current {
        self
    }
}

impl<Previous: Upgrading> Upgrading for Vec<Previous> {
    type Current = Vec<Previous::Current>;
    fn upgrade(self) -> Self::Current {
        self.into_iter().map(Upgrading::upgrade).collect()
    }
}

impl<Previous: Upgrading> Upgrading for Option<Previous> {
    type Current = Option<Previous::Current>;
    fn upgrade(self) -> Self::Current {
        self.map(Upgrading::upgrade)
    }
}

/// A newtype becomes the current newtype of the same name, by its inner value.
macro_rules! upgrading_newtypes {
    ($($module:ident :: $name:ident),* $(,)?) => {
        $(
            impl Upgrading for previous::$name {
                type Current = $module::$name;
                fn upgrade(self) -> Self::Current {
                    $module::$name(self.0.upgrade())
                }
            }
        )*
    };
}

/// An enum of arms that carry nothing becomes the current enum, arm by arm.
macro_rules! upgrading_unit_enums {
    ($($name:ident { $($arm:ident)* })*) => {
        $(
            impl Upgrading for previous::$name {
                type Current = current::$name;
                fn upgrade(self) -> Self::Current {
                    match self {
                        $(Self::$arm => current::$name::$arm,)*
                    }
                }
            }
        )*
    };
}

upgrading_newtypes! {
    current::JobId, current::Text, current::Moment, current::BackendName, current::ModelName,
    current::Milliseconds, current::Decibels, current::Stall, current::Reopenings,
    current::StartDeadline, current::DesktopDeadline, current::ServiceAddress,
    current::SecretEntry, current::Language, current::Instruction, current::Term,
    current::Failure, current::Program, current::SourceName, current::ProviderId,
    current::Seconds, current::Days, current::Kilobits, current::HistoryLength,
    current::Directory, current::Chunk, current::Shortest, current::Quiet, current::Pause,
    current::Longest, current::Joiner, current::AudioServerAddress,
    current::PulseApplicationName, current::SampleRate, current::CaptureFragmentBytes,
    current::CaptureBufferBytes, current::PendingPcmFrames, current::EncodingComplexity,
    current::ExpectedPacketLoss, current::PagePackets, current::Timeout, current::Order,
    current::AudioKept, current::TextKept, current::PasteProgram, current::CopyProgram,
    current::SecretProgram, current::AudioDirectory, current::LiveDirectory,
    current::Budget, state::ImportedText, state::DeliveryClaim,
}

upgrading_unit_enums! {
    Channels { Mono Stereo }
    OpusFrameDuration {
        TwoAndHalfMilliseconds FiveMilliseconds TenMilliseconds
        TwentyMilliseconds FortyMilliseconds SixtyMilliseconds
    }
    OpusApplication { Voice Audio RestrictedLowDelay }
    BitrateControl { Constant Variable ConstrainedVariable }
    AudioSignal { Automatic Voice Music }
    AudioBandwidth { Automatic Narrowband Mediumband Wideband Superwideband Fullband }
    DiscontinuousTransmission { Enabled Disabled }
    ForwardErrorCorrection { Enabled Disabled }
    AudioDurability { SyncEachPage SyncAtStop }
    GapHandling { Silence Interrupt }
    Delivery { Pasted Copied Kept }
    Sequence { AsRecorded AsReady }
    State { Recording Transcribing Waiting Delivered Failed Cancelled }
    Handing { Pasted Copied Kept }
}

impl Upgrading for previous::PulseServer {
    type Current = current::PulseServer;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Default => current::PulseServer::Default,
            Self::Named(address) => current::PulseServer::Named(address.upgrade()),
        }
    }
}

impl Upgrading for previous::Protocol {
    type Current = current::Protocol;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::OpenAiTranscription => current::Protocol::OpenAiTranscription,
            Self::Gemini => current::Protocol::Gemini,
            Self::OpenAiRealtimeTranscription(streaming) => {
                current::Protocol::OpenAiRealtimeTranscription(streaming.upgrade())
            }
        }
    }
}

impl Upgrading for previous::Retention {
    type Current = current::Retention;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Forever => current::Retention::Forever,
            Self::Days(days) => current::Retention::Days(days.upgrade()),
        }
    }
}

impl Upgrading for previous::Source {
    type Current = current::Source;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Default => current::Source::Default,
            Self::Named(name) => current::Source::Named(name.upgrade()),
        }
    }
}

impl Upgrading for previous::AudioKeeping {
    type Current = state::Audio;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Kept(directory) => state::Audio::Kept(directory.upgrade()),
            Self::Erased => state::Audio::Erased,
        }
    }
}

impl Upgrading for previous::LiveLocation {
    type Current = current::LiveLocation;
    fn upgrade(self) -> Self::Current {
        current::LiveLocation {
            directory: self.directory.upgrade(),
            job_id: self.job_id.upgrade(),
        }
    }
}

impl Upgrading for previous::Streaming {
    type Current = current::Streaming;
    fn upgrade(self) -> Self::Current {
        current::Streaming {
            sample_rate: self.sample_rate.upgrade(),
            chunk: self.chunk.upgrade(),
            shortest: self.shortest.upgrade(),
        }
    }
}

impl Upgrading for previous::Segmenting {
    type Current = current::Segmenting;
    fn upgrade(self) -> Self::Current {
        current::Segmenting {
            quiet: self.quiet.upgrade(),
            pause: self.pause.upgrade(),
            longest: self.longest.upgrade(),
            joiner: self.joiner.upgrade(),
        }
    }
}

impl Upgrading for previous::RecordingSettings {
    type Current = current::RecordingSettings;
    fn upgrade(self) -> Self::Current {
        current::RecordingSettings {
            pulse_server: self.pulse_server.upgrade(),
            pulse_application_name: self.pulse_application_name.upgrade(),
            sample_rate: self.sample_rate.upgrade(),
            channels: self.channels.upgrade(),
            capture_fragment_bytes: self.capture_fragment_bytes.upgrade(),
            capture_buffer_bytes: self.capture_buffer_bytes.upgrade(),
            pending_pcm_frames: self.pending_pcm_frames.upgrade(),
            opus_frame_duration: self.opus_frame_duration.upgrade(),
            opus_application: self.opus_application.upgrade(),
            bitrate_control: self.bitrate_control.upgrade(),
            encoding_complexity: self.encoding_complexity.upgrade(),
            audio_signal: self.audio_signal.upgrade(),
            audio_bandwidth: self.audio_bandwidth.upgrade(),
            discontinuous_transmission: self.discontinuous_transmission.upgrade(),
            forward_error_correction: self.forward_error_correction.upgrade(),
            expected_packet_loss: self.expected_packet_loss.upgrade(),
            page_packets: self.page_packets.upgrade(),
            audio_durability: self.audio_durability.upgrade(),
            gap_handling: self.gap_handling.upgrade(),
        }
    }
}

impl Upgrading for previous::Backend {
    type Current = current::Backend;
    fn upgrade(self) -> Self::Current {
        current::Backend {
            backend_name: self.backend_name.upgrade(),
            protocol: self.protocol.upgrade(),
            service_address: self.service_address.upgrade(),
            model_name: self.model_name.upgrade(),
            secret_entry: self.secret_entry.upgrade(),
            language: self.language.upgrade(),
            instruction: self.instruction.upgrade(),
            timeout: self.timeout.upgrade(),
        }
    }
}

impl Upgrading for previous::Transcript {
    type Current = current::Transcript;
    fn upgrade(self) -> Self::Current {
        current::Transcript {
            backend_name: self.backend_name.upgrade(),
            provider_id_option: self.provider_id_option.upgrade(),
            text: self.text.upgrade(),
        }
    }
}

/// The translator's reading budget is the text budget: reading steps are
/// node limits and reading depth is depth limit, the same two integers.
impl Upgrading for previous::DatomReadingBudget {
    type Current = current::TextBudget;
    fn upgrade(self) -> Self::Current {
        current::TextBudget {
            node_limit: current::NodeLimit(self.reading_steps.0.upgrade()),
            depth_limit: current::DepthLimit(self.reading_depth.0.upgrade()),
        }
    }
}

impl Upgrading for previous::Configuration {
    type Current = current::Configuration;
    fn upgrade(self) -> Self::Current {
        current::Configuration {
            backend_vector: self.backend_vector.upgrade(),
            order: self.order.upgrade(),
            delivery: self.delivery.upgrade(),
            sequence: self.sequence.upgrade(),
            audio_kept: self.audio_kept.upgrade(),
            text_kept: self.text_kept.upgrade(),
            term_vector: self.term_vector.upgrade(),
            kilobits: self.kilobits.upgrade(),
            source: self.source.upgrade(),
            history_length: self.history_length.upgrade(),
            paste_program: self.paste_program.upgrade(),
            copy_program: self.copy_program.upgrade(),
            secret_program: self.secret_program.upgrade(),
            audio_directory: self.audio_directory.upgrade(),
            live_directory: self.live_directory.upgrade(),
            segmenting: self.segmenting.upgrade(),
            stall: self.stall.upgrade(),
            reopenings: self.reopenings.upgrade(),
            start_deadline: self.start_deadline.upgrade(),
            desktop_deadline: self.desktop_deadline.upgrade(),
            budget: self.budget.upgrade(),
            recording_settings: self.recording_settings.upgrade(),
        }
    }
}

/// `Unanswered` is variant 1 there and variant 2 here, so it is converted by
/// name: the current types would read the old bytes as `Rejected`.
impl Upgrading for previous::Unobserved {
    type Current = nexus::Unobserved;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Unsubmitted => nexus::Unobserved::Unsubmitted,
            Self::Unanswered => nexus::Unobserved::Unanswered,
        }
    }
}

impl Upgrading for previous::Failing {
    type Current = current::Failing;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Failure(failure) => current::Failing::Failure(failure.upgrade()),
            Self::Unobserved(unobserved) => current::Failing::Unobserved(unobserved.upgrade()),
        }
    }
}

impl Upgrading for previous::Try {
    type Current = current::Try;
    fn upgrade(self) -> Self::Current {
        current::Try {
            backend_name: self.backend_name.upgrade(),
            failing: self.failing.upgrade(),
        }
    }
}

impl Upgrading for previous::Job {
    type Current = state::Job;
    fn upgrade(self) -> Self::Current {
        state::Job {
            job_id: self.job_id.upgrade(),
            moment: self.moment.upgrade(),
            state: self.state.upgrade(),
            delivery: self.delivery.upgrade(),
            backend_name_vector: self.backend_name_vector.upgrade(),
            transcript_vector: self.transcript_vector.upgrade(),
            try_vector: self.try_vector.upgrade(),
            handing_option: self.handing_option.upgrade(),
            audio: self.audio_keeping.upgrade(),
            live_location_option: self.live_location_option.upgrade(),
            recording_settings: self.recording_settings.upgrade(),
            imported_text: self.imported_text.upgrade(),
        }
    }
}

impl Upgrading for previous::Record {
    type Current = state::Record;
    fn upgrade(self) -> Self::Current {
        state::Record {
            job_vector: self.job_vector.upgrade(),
            configuration: self.configuration.upgrade(),
            delivery_claim: self.delivery_claim.upgrade(),
        }
    }
}
