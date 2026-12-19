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
pub struct Listen {
    pub program: listener_library::Program,
    pub live_location: listener_library::LiveLocation,
    pub live_format: listener_library::LiveFormat,
    pub backend: listener_library::Backend,
    pub term_vector: alloc::vec::Vec<listener_library::Term>,
    pub segmenting: listener_library::Segmenting,
    pub stall: listener_library::Stall,
    pub reopenings: listener_library::Reopenings,
    pub sample_position_option: core::option::Option<SamplePosition>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Transcribe {
    pub program: listener_library::Program,
    pub audio_location: listener_library::AudioLocation,
    pub backend: listener_library::Backend,
    pub term_vector: alloc::vec::Vec<listener_library::Term>,
    pub segmenting: listener_library::Segmenting,
    pub reopenings: listener_library::Reopenings,
    pub sample_position_option: core::option::Option<SamplePosition>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct TranscribeSpan {
    pub program: listener_library::Program,
    pub span_source: SpanSource,
    pub sample_span: SampleSpan,
    pub backend: listener_library::Backend,
    pub term_vector: alloc::vec::Vec<listener_library::Term>,
    pub reopenings: listener_library::Reopenings,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Paste {
    pub program: listener_library::Program,
    pub text: listener_library::Text,
    pub desktop_deadline: listener_library::DesktopDeadline,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Copy {
    pub program: listener_library::Program,
    pub text: listener_library::Text,
    pub desktop_deadline: listener_library::DesktopDeadline,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct NoticeTitle(pub listener_library::Text);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct NoticeBody(pub listener_library::Text);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Notify {
    pub application_name: listener_library::ApplicationName,
    pub notice_title: NoticeTitle,
    pub notice_body: NoticeBody,
    pub desktop_deadline: listener_library::DesktopDeadline,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct First(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SamplePosition {
    pub sample_rate: listener_library::SampleRate,
    pub first: First,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Count(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SampleSpan {
    pub sample_rate: listener_library::SampleRate,
    pub first: First,
    pub count: Count,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Live_Data {
    pub live_location: listener_library::LiveLocation,
    pub live_format: listener_library::LiveFormat,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum SpanSource {
    Live(Live_Data),
    Kept(listener_library::AudioLocation),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum SegmentResult {
    Completed(listener_library::Text),
    Missing(SampleSpan),
    Remaining(SamplePosition),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Incomplete {
    pub failure: listener_library::Failure,
    pub segment_result_vector: alloc::vec::Vec<SegmentResult>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct DeliveryFailed_Data {
    pub job_id: listener_library::JobId,
    pub delivery: listener_library::Delivery,
    pub failing: listener_library::Failing,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RecordingInterrupted_Data {
    pub job_id: listener_library::JobId,
    pub interruption_cause: InterruptionCause,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Notice {
    BackendFailed(listener_library::Try),
    Exhausted(listener_library::JobId),
    Copied(listener_library::JobId),
    DeliveryFailed(DeliveryFailed_Data),
    RecordingInterrupted(RecordingInterrupted_Data),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum InterruptionCause {
    MicrophoneLost,
    Unwritable,
    Gap,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct WatchUnarmed_Data {
    pub job_id: listener_library::JobId,
    pub detail: listener_library::Detail,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct WatchUnread_Data {
    pub job_id: listener_library::JobId,
    pub detail: listener_library::Detail,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum WatchLoss {
    WatchUnarmed(WatchUnarmed_Data),
    WatchUnread(WatchUnread_Data),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Emission {
    Listen(Listen),
    Transcribe(Transcribe),
    TranscribeSpan(TranscribeSpan),
    Paste(Paste),
    Copy(Copy),
    Notify(Notify),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Listening_Data_Heard_Data {
    pub text: listener_library::Text,
    pub provider_id_option: core::option::Option<listener_library::ProviderId>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Listening_Data {
    Heard(Listening_Data_Heard_Data),
    Partial(Incomplete),
    Failure(listener_library::Failure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Transcription_Data_Heard_Data {
    pub text: listener_library::Text,
    pub provider_id_option: core::option::Option<listener_library::ProviderId>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Transcription_Data {
    Heard(Transcription_Data_Heard_Data),
    Partial(Incomplete),
    Failure(listener_library::Failure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct SpanTranscription_Data_Heard_Data {
    pub text: listener_library::Text,
    pub provider_id_option: core::option::Option<listener_library::ProviderId>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum SpanTranscription_Data {
    Heard(SpanTranscription_Data_Heard_Data),
    Failure(listener_library::Failure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Pasting_Data {
    Pasted,
    Failure(listener_library::Failure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Copying_Data {
    Copied,
    Failure(listener_library::Failure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Notifying_Data {
    Notified,
    Failure(listener_library::Failure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Outcome {
    Listening(Listening_Data),
    Transcription(Transcription_Data),
    SpanTranscription(SpanTranscription_Data),
    Pasting(Pasting_Data),
    Copying(Copying_Data),
    Notifying(Notifying_Data),
}
#[rustfmt::skip]
pub trait Emitted {
    type Outcome;
}
#[rustfmt::skip]
impl Emitted for Listen {
    type Outcome = Listening_Data;
}
#[rustfmt::skip]
impl Emitted for Transcribe {
    type Outcome = Transcription_Data;
}
#[rustfmt::skip]
impl Emitted for TranscribeSpan {
    type Outcome = SpanTranscription_Data;
}
#[rustfmt::skip]
impl Emitted for Paste {
    type Outcome = Pasting_Data;
}
#[rustfmt::skip]
impl Emitted for Copy {
    type Outcome = Copying_Data;
}
#[rustfmt::skip]
impl Emitted for Notify {
    type Outcome = Notifying_Data;
}
#[rustfmt::skip]
impl ::signal::Contracted for Listen {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-4650944008855542013i64),
        &[
            <::listener_library::Program as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::LiveLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::LiveFormat as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Backend as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Term as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Segmenting as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Stall as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Reopenings as ::signal::Contracted>::CONTRACT_DIGEST,
            <SamplePosition as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Transcribe {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7875099499073559100i64),
        &[
            <::listener_library::Program as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Backend as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Term as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Segmenting as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Reopenings as ::signal::Contracted>::CONTRACT_DIGEST,
            <SamplePosition as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for TranscribeSpan {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3439739494736027297i64),
        &[
            <::listener_library::Program as ::signal::Contracted>::CONTRACT_DIGEST,
            <SpanSource as ::signal::Contracted>::CONTRACT_DIGEST,
            <SampleSpan as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Backend as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Term as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Reopenings as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Paste {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(7354932151837066982i64),
        &[
            <::listener_library::Program as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::DesktopDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Copy {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(8254245132804410362i64),
        &[
            <::listener_library::Program as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::DesktopDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Notify {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(3560500535332337640i64),
        &[
            <::listener_library::ApplicationName as ::signal::Contracted>::CONTRACT_DIGEST,
            <NoticeTitle as ::signal::Contracted>::CONTRACT_DIGEST,
            <NoticeBody as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::DesktopDeadline as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for NoticeTitle {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5748722346445696781i64),
        &[<::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for NoticeBody {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1053566851284704179i64),
        &[<::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for First {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(5844532689535711446i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for SamplePosition {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(303940692878676609i64),
        &[
            <::listener_library::SampleRate as ::signal::Contracted>::CONTRACT_DIGEST,
            <First as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for SampleSpan {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-7830733811181863395i64),
        &[
            <::listener_library::SampleRate as ::signal::Contracted>::CONTRACT_DIGEST,
            <First as ::signal::Contracted>::CONTRACT_DIGEST,
            <Count as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Count {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3811572419948971159i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for SpanSource {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1050307698154737116i64),
        &[
            <::listener_library::LiveLocation as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::LiveFormat as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::AudioLocation as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for SegmentResult {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-5261510173595273639i64),
        &[
            <::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <SampleSpan as ::signal::Contracted>::CONTRACT_DIGEST,
            <SamplePosition as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Incomplete {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-8664669731365030523i64),
        &[
            <::listener_library::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
            <SegmentResult as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Notice {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-4826147485596211571i64),
        &[
            <::listener_library::Try as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Delivery as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Failing as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <InterruptionCause as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for InterruptionCause {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(2387498160875298705i64),
        &[],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for WatchLoss {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(8000857778830734011i64),
        &[
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::JobId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Detail as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Emission {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(1033527493420560749i64),
        &[
            <Listen as ::signal::Contracted>::CONTRACT_DIGEST,
            <Transcribe as ::signal::Contracted>::CONTRACT_DIGEST,
            <TranscribeSpan as ::signal::Contracted>::CONTRACT_DIGEST,
            <Paste as ::signal::Contracted>::CONTRACT_DIGEST,
            <Copy as ::signal::Contracted>::CONTRACT_DIGEST,
            <Notify as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
#[rustfmt::skip]
impl ::signal::Contracted for Outcome {
    const CONTRACT_DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
        ::signal::ContractDigest(-3077623779807475002i64),
        &[
            <::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::ProviderId as ::signal::Contracted>::CONTRACT_DIGEST,
            <Incomplete as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::ProviderId as ::signal::Contracted>::CONTRACT_DIGEST,
            <Incomplete as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Text as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::ProviderId as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
            <::listener_library::Failure as ::signal::Contracted>::CONTRACT_DIGEST,
        ],
    );
}
