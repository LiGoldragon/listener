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
pub enum Sound {
    Growing(listener_library::Stall),
    Whole,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PasteCall {
    pub text: listener_library::Text,
    pub desktop_deadline: listener_library::DesktopDeadline,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct CopyCall {
    pub text: listener_library::Text,
    pub desktop_deadline: listener_library::DesktopDeadline,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct NotifyCall {
    pub notice: Notice,
    pub desktop_deadline: listener_library::DesktopDeadline,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Notice {
    Try(listener_library::Try),
    Exhausted,
    Copied,
    NotPasted(listener_library::NotPasted),
    NotCopied(listener_library::NotCopied),
    InterruptionCause(InterruptionCause),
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
pub enum NotifyExit {
    Notified,
    FailedTool(listener_library::FailedTool),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum NotifyCallEnd {
    Wordless,
    Untuned,
    Unstarted(translator_contract::Unstarted),
    Stopped(translator_contract::Stopped),
    NotifyExit(NotifyExit),
    ProcessSignal(translator_contract::ProcessSignal),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Hear_Data {
    pub audio_location: listener_library::AudioLocation,
    pub sound: Sound,
    pub backend: listener_library::Backend,
    pub term_vector: alloc::vec::Vec<listener_library::Term>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Emission {
    Hear(Hear_Data),
    Paste(PasteCall),
    Copy(CopyCall),
    Notify(NotifyCall),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Hearing_Data {
    Text(listener_library::Text),
    Failure(listener_library::Failure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Outcome {
    Hearing(Hearing_Data),
    Pasting(listener_library::PasteCallEnd),
    Copying(listener_library::CopyCallEnd),
    Notifying(NotifyCallEnd),
}
#[rustfmt::skip]
pub trait Emitted {
    type Outcome;
}
#[rustfmt::skip]
impl Emitted for Hear_Data {
    type Outcome = Hearing_Data;
}
#[rustfmt::skip]
impl Emitted for PasteCall {
    type Outcome = listener_library::PasteCallEnd;
}
#[rustfmt::skip]
impl Emitted for CopyCall {
    type Outcome = listener_library::CopyCallEnd;
}
#[rustfmt::skip]
impl Emitted for NotifyCall {
    type Outcome = NotifyCallEnd;
}
