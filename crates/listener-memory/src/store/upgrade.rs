//! The supported Listener store upgrades from 1.1.0 through 1.5.x.
//!
//! 1.5.x kept its state in Matrix format 4, the record of schema
//! `listener-state-v4` (`previous_1_5`, frozen in `ethos/previous-1-5.ethos`).
//! Every upgrade adds a snapshot to each active job from the saved configuration
//! and the job's saved backend names. Settled jobs have no snapshot.
//!
//! 1.4.x kept its state in Matrix format 3, the record of schema
//! `listener-state-v3`. The engine reads it with Listener 1.4's own types
//! (`previous_1_4`, frozen in `ethos/previous-1-4.ethos`), and this module
//! moves them over into the current types, giving the configuration the
//! `RetranscriptionDelivery` and its Wording the `NothingHeardWords` 1.4 did
//! not keep: the delivery frozen as a datom in
//! `upgrade/retranscription-1.5.datom` and the phrase in
//! `upgrade/nothing-heard-1.5.datom`, each decoded here. Every earlier format
//! is carried into the 1.4 types first, then completed so.
//!
//! 1.3.x kept its state in Matrix format 2, the record of schema
//! `listener-state-v2`. The engine reads it with Listener 1.3's own types
//! (`previous_1_3`, frozen in `ethos/previous-1-3.ethos`), and this module
//! moves them over into the current types, giving every `RecordingSettings`,
//! the configuration's and each job's, the `LevelInterval` 1.3 did not keep:
//! the interval frozen as a datom in `upgrade/level-1.4.datom` and decoded
//! here; the result is the 1.4 record.
//!
//! 1.2.x kept its state in Matrix format 1, the record of schema
//! `listener-state-v1`. The engine reads it with Listener 1.2's own types
//! (`previous_1_2`, frozen in `ethos/previous-1-2.ethos`), and this module
//! converts them into the current types field by field and arm by arm. A
//! failure 1.2 kept as prose becomes `Failure::Described`, its words kept; the
//! Wording 1.2 did not keep is the words 1.2.0 showed, frozen as a datom in
//! `upgrade/wording-1.2.datom` and decoded here, as the 1.4 Wording it was
//! written in; its recording settings take the level interval as 1.3's do; the
//! result is the 1.4 record.
//!
//! 1.1.0 kept its state in the bare `memory` kernel, one table `listener`,
//! one row `state`, in the file `listener.memory`. The engine copies that file
//! to `listener.matrix` on open and leaves the table readable. The row is
//! decoded with Listener 1.1.0's own types (`previous`, frozen in
//! `ethos/previous.ethos`, importing nothing), carried into 1.2's types, then
//! upgraded as a 1.2 record is.
//!
//! Every struct is built with each of its fields named, and every match over a
//! frozen enum names each of its arms, with no wildcard. So a field or an arm
//! removed or renamed in a current type, or a field added to a current struct,
//! breaks this module at compile time instead of misreading an old record. An
//! arm added to a current enum does not: the matches run over the frozen arms,
//! and no old record holds the new one.

use crate::previous;
use crate::previous_1_2;
use crate::previous_1_3;
use crate::previous_1_4;
use crate::previous_1_5;
use crate::{ViewingJob as _, state};
use listener_library as current;
use matrix_engine::StorageKernelTable;

/// The kernel table 1.1.0 wrote.
pub(super) const LEGACY_TABLE: &str = "listener";
/// The row 1.1.0 wrote in it.
pub(super) const LEGACY_KEY: &str = "state";

pub(super) const LEGACY: StorageKernelTable<&'static str, previous::Record> =
    StorageKernelTable::new(LEGACY_TABLE);

/// The words Listener 1.2.0 showed, as a `Wording` datom: a store from before
/// the words were kept takes these.
const WORDING_1_2: &str = include_str!("../../upgrade/wording-1.2.datom");

/// The interval an upgraded store takes for its level, as a `LevelInterval`
/// datom: a store from before the level was kept takes this.
const LEVEL_1_4: &str = include_str!("../../upgrade/level-1.4.datom");

/// The delivery an upgraded store takes for retranscribing, as a
/// `RetranscriptionDelivery` datom: a store from before it was kept takes this.
const RETRANSCRIPTION_1_5: &str = include_str!("../../upgrade/retranscription-1.5.datom");

/// The words an upgraded store takes for a failure of nothing heard, as a
/// `NothingHeardWords` datom: a store from before the failure existed takes
/// these.
const NOTHING_HEARD_1_5: &str = include_str!("../../upgrade/nothing-heard-1.5.datom");

/// A frozen datom did not decode: the words, the level interval, the
/// retranscription delivery or the nothing-heard words.
#[derive(Debug)]
pub enum Unreadable {
    Wording,
    Level,
    Retranscription,
    NothingHeard,
}

/// A frozen datom, decoded.
fn decoded<Decoded: datom_codec::Composing>(source: &str) -> Option<Decoded> {
    use datom_codec::{Actualizing, Budget, Potential};
    // One step per character bounds both how much is read and how deep.
    let steps = source.len().saturating_add(1);
    let bound = i64::try_from(steps).ok()?;
    let mut budget = Budget {
        remaining: bound,
        reader: protos::ReaderBudget::try_from(steps).ok()?,
        depth: 0,
        maximum_depth: bound,
    };
    Potential::<Decoded>::from(source.to_owned())
        .actualize(&mut budget)
        .ok()
}

/// The words Listener 1.2.0 showed, decoded from their frozen datom as the
/// Wording 1.4 kept, which had no nothing-heard words.
pub(super) fn wording_1_2() -> Result<previous_1_4::Wording, Unreadable> {
    decoded(WORDING_1_2).ok_or(Unreadable::Wording)
}

/// The level interval an upgraded store takes, decoded from its frozen datom.
pub(super) fn level_1_4() -> Result<current::LevelInterval, Unreadable> {
    decoded(LEVEL_1_4).ok_or(Unreadable::Level)
}

/// What format 4 keeps and format 3 did not: the delivery of a retranscription
/// and the words of a failure of nothing heard.
#[derive(Clone)]
pub(super) struct Additions {
    pub(super) retranscription_delivery: current::RetranscriptionDelivery,
    pub(super) nothing_heard_words: current::NothingHeardWords,
}

/// The two values an upgraded store takes, decoded from their frozen datoms.
pub(super) fn additions_1_5() -> Result<Additions, Unreadable> {
    Ok(Additions {
        retranscription_delivery: decoded(RETRANSCRIPTION_1_5)
            .ok_or(Unreadable::Retranscription)?,
        nothing_heard_words: decoded(NOTHING_HEARD_1_5).ok_or(Unreadable::NothingHeard)?,
    })
}

/// A value as 1.1.0 kept it, turned into the value 1.2 kept.
pub(super) trait Advancing {
    type Next;
    fn advance(self) -> Self::Next;
}

impl<Previous: Advancing> Advancing for Vec<Previous> {
    type Next = Vec<Previous::Next>;
    fn advance(self) -> Self::Next {
        self.into_iter().map(Advancing::advance).collect()
    }
}

/// A value as 1.1.0, 1.2 or 1.4 kept it, turned into the value the next format
/// keeps: a 1.4 value into the current one, an earlier one into the 1.4 one.
pub(super) trait Upgrading {
    type Current;
    fn upgrade(self) -> Self::Current;
}

/// A value as 1.1.0, 1.2 or 1.3 kept it that holds recording settings, turned
/// into the value 1.4 kept, each recording settings taking the level interval
/// the earlier formats did not keep.
pub(super) trait Leveling {
    type Current;
    fn leveled(self, level_interval: current::LevelInterval) -> Self::Current;
}

impl<Previous: Leveling> Leveling for Vec<Previous> {
    type Current = Vec<Previous::Current>;
    fn leveled(self, level_interval: current::LevelInterval) -> Self::Current {
        self.into_iter()
            .map(|previous| previous.leveled(level_interval))
            .collect()
    }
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
    current::Program, current::SourceName, current::ProviderId,
    current::Seconds, current::Days, current::Kilobits, current::HistoryLength,
    current::Directory, current::Chunk, current::Shortest, current::Quiet, current::Pause,
    current::Longest, current::Joiner, current::AudioServerAddress,
    current::PulseApplicationName, current::SampleRate, current::CaptureFragmentBytes,
    current::CaptureBufferBytes, current::PendingPcmFrames, current::EncodingComplexity,
    current::ExpectedPacketLoss, current::PagePackets, current::Timeout, current::Order,
    current::AudioKept, current::TextKept, current::PasteProgram, current::CopyProgram,
    current::SecretProgram, current::AudioDirectory, current::LiveDirectory,
    previous_1_4::ImportedText, previous_1_4::DeliveryClaim,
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
    type Current = previous_1_4::Audio;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Kept(directory) => previous_1_4::Audio::Kept(directory.upgrade()),
            Self::Erased => previous_1_4::Audio::Erased,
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

impl Leveling for previous::RecordingSettings {
    type Current = current::RecordingSettings;
    fn leveled(self, level_interval: current::LevelInterval) -> Self::Current {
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
            level_interval,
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
impl Advancing for previous::DatomReadingBudget {
    type Next = previous_1_2::TextBudget;
    fn advance(self) -> Self::Next {
        previous_1_2::TextBudget {
            node_limit: previous_1_2::NodeLimit(self.reading_steps.0),
            depth_limit: previous_1_2::DepthLimit(self.reading_depth.0),
        }
    }
}

impl Advancing for previous::Configuration {
    type Next = previous_1_2::Configuration;
    fn advance(self) -> Self::Next {
        previous_1_2::Configuration {
            backend_vector: self.backend_vector,
            order: self.order,
            delivery: self.delivery,
            sequence: self.sequence,
            audio_kept: self.audio_kept,
            text_kept: self.text_kept,
            term_vector: self.term_vector,
            kilobits: self.kilobits,
            source: self.source,
            history_length: self.history_length,
            paste_program: self.paste_program,
            copy_program: self.copy_program,
            secret_program: self.secret_program,
            audio_directory: self.audio_directory,
            live_directory: self.live_directory,
            segmenting: self.segmenting,
            stall: self.stall,
            reopenings: self.reopenings,
            start_deadline: self.start_deadline,
            desktop_deadline: self.desktop_deadline,
            budget: previous_1_2::Budget(self.budget.0.advance()),
            recording_settings: self.recording_settings,
        }
    }
}

/// `Unanswered` is variant 1 in 1.1.0 and variant 2 from 1.2 on, so it is
/// converted by name: a later type would read the old bytes as `Rejected`.
impl Advancing for previous::Unobserved {
    type Next = previous_1_2::Unobserved;
    fn advance(self) -> Self::Next {
        match self {
            Self::Unsubmitted => previous_1_2::Unobserved::Unsubmitted,
            Self::Unanswered => previous_1_2::Unobserved::Unanswered,
        }
    }
}

impl Advancing for previous::Failing {
    type Next = previous_1_2::Failing;
    fn advance(self) -> Self::Next {
        match self {
            Self::Failure(failure) => previous_1_2::Failing::Failure(failure),
            Self::Unobserved(unobserved) => previous_1_2::Failing::Unobserved(unobserved.advance()),
        }
    }
}

impl Advancing for previous::Try {
    type Next = previous_1_2::Try;
    fn advance(self) -> Self::Next {
        previous_1_2::Try {
            backend_name: self.backend_name,
            failing: self.failing.advance(),
        }
    }
}

impl Advancing for previous::Job {
    type Next = previous_1_2::Job;
    fn advance(self) -> Self::Next {
        previous_1_2::Job {
            job_id: self.job_id,
            moment: self.moment,
            state: self.state,
            delivery: self.delivery,
            backend_name_vector: self.backend_name_vector,
            transcript_vector: self.transcript_vector,
            try_vector: self.try_vector.advance(),
            handing_option: self.handing_option,
            audio_keeping: self.audio_keeping,
            live_location_option: self.live_location_option,
            recording_settings: self.recording_settings,
            imported_text: self.imported_text,
        }
    }
}

impl Advancing for previous::Record {
    type Next = previous_1_2::Record;
    fn advance(self) -> Self::Next {
        previous_1_2::Record {
            job_vector: self.job_vector.advance(),
            configuration: self.configuration.advance(),
            delivery_claim: self.delivery_claim,
        }
    }
}

impl Upgrading for previous_1_2::TextBudget {
    type Current = current::TextBudget;
    fn upgrade(self) -> Self::Current {
        current::TextBudget {
            node_limit: current::NodeLimit(self.node_limit.0.upgrade()),
            depth_limit: current::DepthLimit(self.depth_limit.0.upgrade()),
        }
    }
}

/// A failure 1.2 kept was prose: it is kept, as words from the world.
impl Upgrading for previous::Failure {
    type Current = previous_1_4::Failure;
    fn upgrade(self) -> Self::Current {
        previous_1_4::Failure::Described(current::Detail(self.0.upgrade()))
    }
}

impl Upgrading for previous_1_2::Unobserved {
    type Current = nexus::Unobserved;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Unsubmitted => nexus::Unobserved::Unsubmitted,
            Self::Rejected(previous_1_2::Rejection::Unadmitted) => {
                nexus::Unobserved::Rejected(nexus::Rejection::Unadmitted)
            }
            Self::Rejected(previous_1_2::Rejection::Undecodable) => {
                nexus::Unobserved::Rejected(nexus::Rejection::Undecodable)
            }
            Self::Unanswered => nexus::Unobserved::Unanswered,
        }
    }
}

impl Upgrading for previous_1_2::Failing {
    type Current = previous_1_4::Failing;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Failure(failure) => previous_1_4::Failing::Failure(failure.upgrade()),
            Self::Unobserved(unobserved) => previous_1_4::Failing::Unobserved(unobserved.upgrade()),
        }
    }
}

impl Upgrading for previous_1_2::Try {
    type Current = previous_1_4::Try;
    fn upgrade(self) -> Self::Current {
        previous_1_4::Try {
            backend_name: self.backend_name.upgrade(),
            failing: self.failing.upgrade(),
        }
    }
}

impl Leveling for previous_1_2::Job {
    type Current = previous_1_4::Job;
    fn leveled(self, level_interval: current::LevelInterval) -> Self::Current {
        previous_1_4::Job {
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
            recording_settings: self.recording_settings.leveled(level_interval),
            imported_text: self.imported_text.upgrade(),
        }
    }
}

/// A 1.2 value the 1.4 one holds more of: the Wording and the level interval
/// 1.2 did not keep.
pub(super) trait Rewording {
    type Current;
    fn reworded(
        self,
        wording: previous_1_4::Wording,
        level_interval: current::LevelInterval,
    ) -> Self::Current;
}

impl Rewording for previous_1_2::Configuration {
    type Current = previous_1_4::Configuration;
    fn reworded(
        self,
        wording: previous_1_4::Wording,
        level_interval: current::LevelInterval,
    ) -> Self::Current {
        previous_1_4::Configuration {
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
            budget: current::Budget(self.budget.0.upgrade()),
            recording_settings: self.recording_settings.leveled(level_interval),
            wording,
        }
    }
}

impl Rewording for previous_1_2::Record {
    type Current = previous_1_4::Record;
    fn reworded(
        self,
        wording: previous_1_4::Wording,
        level_interval: current::LevelInterval,
    ) -> Self::Current {
        previous_1_4::Record {
            job_vector: self.job_vector.leveled(level_interval),
            configuration: self.configuration.reworded(wording, level_interval),
            delivery_claim: self.delivery_claim.upgrade(),
        }
    }
}

impl Leveling for previous_1_3::RecordingSettings {
    type Current = current::RecordingSettings;
    fn leveled(self, level_interval: current::LevelInterval) -> Self::Current {
        current::RecordingSettings {
            pulse_server: self.pulse_server,
            pulse_application_name: self.pulse_application_name,
            sample_rate: self.sample_rate,
            channels: self.channels,
            capture_fragment_bytes: self.capture_fragment_bytes,
            capture_buffer_bytes: self.capture_buffer_bytes,
            pending_pcm_frames: self.pending_pcm_frames,
            opus_frame_duration: self.opus_frame_duration,
            opus_application: self.opus_application,
            bitrate_control: self.bitrate_control,
            encoding_complexity: self.encoding_complexity,
            audio_signal: self.audio_signal,
            audio_bandwidth: self.audio_bandwidth,
            discontinuous_transmission: self.discontinuous_transmission,
            forward_error_correction: self.forward_error_correction,
            expected_packet_loss: self.expected_packet_loss,
            page_packets: self.page_packets,
            audio_durability: self.audio_durability,
            gap_handling: self.gap_handling,
            level_interval,
        }
    }
}

impl Leveling for previous_1_3::Configuration {
    type Current = previous_1_4::Configuration;
    fn leveled(self, level_interval: current::LevelInterval) -> Self::Current {
        previous_1_4::Configuration {
            backend_vector: self.backend_vector,
            order: self.order,
            delivery: self.delivery,
            sequence: self.sequence,
            audio_kept: self.audio_kept,
            text_kept: self.text_kept,
            term_vector: self.term_vector,
            kilobits: self.kilobits,
            source: self.source,
            history_length: self.history_length,
            paste_program: self.paste_program,
            copy_program: self.copy_program,
            secret_program: self.secret_program,
            audio_directory: self.audio_directory,
            live_directory: self.live_directory,
            segmenting: self.segmenting,
            stall: self.stall,
            reopenings: self.reopenings,
            start_deadline: self.start_deadline,
            desktop_deadline: self.desktop_deadline,
            budget: self.budget,
            recording_settings: self.recording_settings.leveled(level_interval),
            wording: self.wording,
        }
    }
}

impl Upgrading for previous_1_3::Audio {
    type Current = previous_1_4::Audio;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Kept(directory) => previous_1_4::Audio::Kept(directory),
            Self::Erased => previous_1_4::Audio::Erased,
        }
    }
}

impl Leveling for previous_1_3::Job {
    type Current = previous_1_4::Job;
    fn leveled(self, level_interval: current::LevelInterval) -> Self::Current {
        previous_1_4::Job {
            job_id: self.job_id,
            moment: self.moment,
            state: self.state,
            delivery: self.delivery,
            backend_name_vector: self.backend_name_vector,
            transcript_vector: self.transcript_vector,
            try_vector: self.try_vector,
            handing_option: self.handing_option,
            audio: self.audio.upgrade(),
            live_location_option: self.live_location_option,
            recording_settings: self.recording_settings.leveled(level_interval),
            imported_text: previous_1_4::ImportedText(self.imported_text.0),
        }
    }
}

impl Leveling for previous_1_3::Record {
    type Current = previous_1_4::Record;
    fn leveled(self, level_interval: current::LevelInterval) -> Self::Current {
        previous_1_4::Record {
            job_vector: self.job_vector.leveled(level_interval),
            configuration: self.configuration.leveled(level_interval),
            delivery_claim: previous_1_4::DeliveryClaim(self.delivery_claim.0),
        }
    }
}

/// A failure as 1.4 kept it, as the current one: the arms 1.4 had, none of
/// which carries `NothingHeard`.
impl Upgrading for previous_1_4::Failure {
    type Current = current::Failure;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::ProgramUnstarted(value) => current::Failure::ProgramUnstarted(value),
            Self::ProgramWithoutInput => current::Failure::ProgramWithoutInput,
            Self::ProgramUnobserved(value) => current::Failure::ProgramUnobserved(value),
            Self::TextUnsupplied(value) => current::Failure::TextUnsupplied(value),
            Self::ProgramEnded(value) => current::Failure::ProgramEnded(value),
            Self::KeyUnsupplied => current::Failure::KeyUnsupplied,
            Self::AudioUnreadable => current::Failure::AudioUnreadable,
            Self::DeadlineReached => current::Failure::DeadlineReached,
            Self::AddressRefused => current::Failure::AddressRefused,
            Self::ModelInvalid => current::Failure::ModelInvalid,
            Self::ExchangeIncomplete => current::Failure::ExchangeIncomplete,
            Self::ServiceStatus(value) => current::Failure::ServiceStatus(value),
            Self::ResponseMalformed => current::Failure::ResponseMalformed,
            Self::LiveUnsupported => current::Failure::LiveUnsupported,
            Self::FormatInvalid => current::Failure::FormatInvalid,
            Self::StallInvalid => current::Failure::StallInvalid,
            Self::ReopeningsInvalid => current::Failure::ReopeningsInvalid,
            Self::LiveAudioUnreadable => current::Failure::LiveAudioUnreadable,
            Self::LiveAddressRefused => current::Failure::LiveAddressRefused,
            Self::LiveEventMalformed => current::Failure::LiveEventMalformed,
            Self::StreamStalled => current::Failure::StreamStalled,
            Self::LiveDeadlineReached => current::Failure::LiveDeadlineReached,
            Self::ServiceClosedOpening => current::Failure::ServiceClosedOpening,
            Self::ServiceClosedSegments => current::Failure::ServiceClosedSegments,
            Self::SessionRejected => current::Failure::SessionRejected,
            Self::Network(value) => current::Failure::Network(value),
            Self::Service(value) => current::Failure::Service(value),
            Self::RuntimeUnbuilt(value) => current::Failure::RuntimeUnbuilt(value),
            Self::BusUnreachable(value) => current::Failure::BusUnreachable(value),
            Self::NotificationFailed(value) => current::Failure::NotificationFailed(value),
            Self::NotificationUnidentified => current::Failure::NotificationUnidentified,
            Self::Described(value) => current::Failure::Described(value),
        }
    }
}

impl Upgrading for previous_1_4::Failing {
    type Current = current::Failing;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Failure(failure) => current::Failing::Failure(failure.upgrade()),
            Self::Unobserved(unobserved) => current::Failing::Unobserved(unobserved),
        }
    }
}

impl Upgrading for previous_1_4::Try {
    type Current = current::Try;
    fn upgrade(self) -> Self::Current {
        current::Try {
            backend_name: self.backend_name,
            failing: self.failing.upgrade(),
        }
    }
}

/// A 1.4 value the current one holds more of: the retranscription delivery and
/// the nothing-heard words 1.4 did not keep.
pub(super) trait Completing {
    type Current;
    fn completed(self, additions: Additions) -> Self::Current;
}

impl Completing for previous_1_4::FailureWording {
    type Current = current::FailureWording;
    fn completed(self, additions: Additions) -> Self::Current {
        current::FailureWording {
            program_unstarted_words: self.program_unstarted_words,
            program_without_input_words: self.program_without_input_words,
            program_unobserved_words: self.program_unobserved_words,
            text_unsupplied_words: self.text_unsupplied_words,
            program_ended_words: self.program_ended_words,
            key_unsupplied_words: self.key_unsupplied_words,
            audio_unreadable_words: self.audio_unreadable_words,
            deadline_reached_words: self.deadline_reached_words,
            address_refused_words: self.address_refused_words,
            model_invalid_words: self.model_invalid_words,
            exchange_incomplete_words: self.exchange_incomplete_words,
            service_status_words: self.service_status_words,
            response_malformed_words: self.response_malformed_words,
            live_unsupported_words: self.live_unsupported_words,
            format_invalid_words: self.format_invalid_words,
            stall_invalid_words: self.stall_invalid_words,
            reopenings_invalid_words: self.reopenings_invalid_words,
            live_audio_unreadable_words: self.live_audio_unreadable_words,
            live_address_refused_words: self.live_address_refused_words,
            live_event_malformed_words: self.live_event_malformed_words,
            stream_stalled_words: self.stream_stalled_words,
            live_deadline_reached_words: self.live_deadline_reached_words,
            service_closed_opening_words: self.service_closed_opening_words,
            service_closed_segments_words: self.service_closed_segments_words,
            session_rejected_words: self.session_rejected_words,
            network_words: self.network_words,
            service_words: self.service_words,
            runtime_unbuilt_words: self.runtime_unbuilt_words,
            bus_unreachable_words: self.bus_unreachable_words,
            notification_failed_words: self.notification_failed_words,
            notification_unidentified_words: self.notification_unidentified_words,
            described_words: self.described_words,
            nothing_heard_words: additions.nothing_heard_words,
        }
    }
}

impl Completing for previous_1_4::Wording {
    type Current = current::Wording;
    fn completed(self, additions: Additions) -> Self::Current {
        current::Wording {
            application_name: self.application_name,
            notice_wording: self.notice_wording,
            failure_wording: self.failure_wording.completed(additions),
            unobserved_wording: self.unobserved_wording,
            interruption_wording: self.interruption_wording,
        }
    }
}

impl Completing for previous_1_4::Configuration {
    type Current = current::Configuration;
    fn completed(self, additions: Additions) -> Self::Current {
        current::Configuration {
            backend_vector: self.backend_vector,
            order: self.order,
            delivery: self.delivery,
            retranscription_delivery: additions.retranscription_delivery.clone(),
            sequence: self.sequence,
            audio_kept: self.audio_kept,
            text_kept: self.text_kept,
            term_vector: self.term_vector,
            kilobits: self.kilobits,
            source: self.source,
            history_length: self.history_length,
            paste_program: self.paste_program,
            copy_program: self.copy_program,
            secret_program: self.secret_program,
            audio_directory: self.audio_directory,
            live_directory: self.live_directory,
            segmenting: self.segmenting,
            stall: self.stall,
            reopenings: self.reopenings,
            start_deadline: self.start_deadline,
            desktop_deadline: self.desktop_deadline,
            budget: self.budget,
            recording_settings: self.recording_settings,
            wording: self.wording.completed(additions),
        }
    }
}

impl Upgrading for previous_1_5::Audio {
    type Current = state::Audio;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Kept(directory) => state::Audio::Kept(directory),
            Self::Erased => state::Audio::Erased,
        }
    }
}

impl Upgrading for previous_1_5::Job {
    type Current = state::Job;
    fn upgrade(self) -> Self::Current {
        state::Job {
            job_id: self.job_id,
            moment: self.moment,
            state: self.state,
            delivery: self.delivery,
            backend_name_vector: self.backend_name_vector,
            transcript_vector: self.transcript_vector,
            try_vector: self.try_vector,
            handing_option: self.handing_option,
            audio: self.audio.upgrade(),
            live_location_option: self.live_location_option,
            recording_settings: self.recording_settings,
            imported_text: state::ImportedText(self.imported_text.0),
            job_settings_option: None,
        }
    }
}

impl Upgrading for previous_1_5::Record {
    type Current = state::Record;
    fn upgrade(self) -> Self::Current {
        state::Record {
            job_vector: self.job_vector.upgrade(),
            configuration: self.configuration,
            delivery_claim: state::DeliveryClaim(self.delivery_claim.0),
        }
    }
}

impl previous_1_5::Record {
    pub(super) fn snapshotted(self) -> state::Record {
        snapshot_active(self.upgrade())
    }
}

impl Upgrading for previous_1_4::Audio {
    type Current = state::Audio;
    fn upgrade(self) -> Self::Current {
        match self {
            Self::Kept(directory) => state::Audio::Kept(directory),
            Self::Erased => state::Audio::Erased,
        }
    }
}

impl Upgrading for previous_1_4::Job {
    type Current = state::Job;
    fn upgrade(self) -> Self::Current {
        state::Job {
            job_id: self.job_id,
            moment: self.moment,
            state: self.state,
            delivery: self.delivery,
            backend_name_vector: self.backend_name_vector,
            transcript_vector: self.transcript_vector,
            try_vector: self.try_vector.upgrade(),
            handing_option: self.handing_option,
            audio: self.audio.upgrade(),
            live_location_option: self.live_location_option,
            recording_settings: self.recording_settings,
            imported_text: state::ImportedText(self.imported_text.0),
            job_settings_option: None,
        }
    }
}

impl Completing for previous_1_4::Record {
    type Current = state::Record;
    fn completed(self, additions: Additions) -> Self::Current {
        let configuration = self.configuration.completed(additions);
        snapshot_active(state::Record {
            job_vector: self.job_vector.upgrade(),
            configuration,
            delivery_claim: state::DeliveryClaim(self.delivery_claim.0),
        })
    }
}

fn snapshot_active(mut record: state::Record) -> state::Record {
    for job in &mut record.job_vector {
        if !job.terminal() {
            job.job_settings_option = Some(state::JobSettings::snapshot(
                &record.configuration,
                &job.backend_name_vector,
            ));
        }
    }
    record
}
