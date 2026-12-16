//! The words a notification is made of, rendered from the Nexus's Wording.
//!
//! A phrase is its parts joined: fixed words as they are, each slot filled
//! from what the phrase is about. Nothing here parses text. The slots each
//! phrase may hold are listed beside the phrase, and the same lists refuse a
//! Wording that holds a slot its phrase cannot fill, when it is set and when a
//! Create brings it in.
use crate::{InterruptionCause, Notice, NoticeBody, NoticeTitle, Notify_Data};
use listener_library::{
    BackendName, Delivery, DesktopDeadline, Detail, Failing, Failure, FailureWording,
    InterruptionWording, JobId, NoticeWording, Notification, Part, Phrase, Text, UnobservedWording,
    Wording,
};

/// A slot a phrase may hold, named for what fills it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Job,
    Backend,
    Failure,
    Detail,
    Status,
}

/// The slots a phrase may hold: those its context can fill.
type Slots = &'static [Slot];
const NO_SLOT: Slots = &[];
const JOB: Slots = &[Slot::Job];
const JOB_AND_FAILURE: Slots = &[Slot::Job, Slot::Failure];
const BACKEND_AND_FAILURE: Slots = &[Slot::Backend, Slot::Failure];
const DETAIL: Slots = &[Slot::Detail];
const STATUS: Slots = &[Slot::Status];

/// The values one phrase's slots are filled from; a slot its context leaves
/// empty is said as nothing, which validation keeps from happening.
#[derive(Default)]
struct Filling<'a> {
    job: Option<&'a JobId>,
    backend: Option<&'a BackendName>,
    failure: Option<String>,
    detail: Option<&'a Detail>,
    status: Option<i64>,
}

trait Slotted {
    /// The slot this part is, if it is one.
    fn slot(&self) -> Option<Slot>;
}
impl Slotted for Part {
    fn slot(&self) -> Option<Slot> {
        match self {
            Self::Said(_) => None,
            Self::JobSlot => Some(Slot::Job),
            Self::BackendSlot => Some(Slot::Backend),
            Self::FailureSlot => Some(Slot::Failure),
            Self::DetailSlot => Some(Slot::Detail),
            Self::StatusSlot => Some(Slot::Status),
        }
    }
}

trait Saying {
    /// The phrase said, its slots filled.
    fn said(&self, filling: &Filling<'_>) -> String;
    /// Whether every slot the phrase holds is one of `slots`.
    fn fillable(&self, slots: Slots) -> bool;
}
impl Saying for Phrase {
    fn said(&self, filling: &Filling<'_>) -> String {
        self.0
            .iter()
            .map(|part| match part {
                Part::Said(words) => words.0.0.clone(),
                Part::JobSlot => filling.job.map_or_else(String::new, |job| job.0.clone()),
                Part::BackendSlot => filling
                    .backend
                    .map_or_else(String::new, |backend| backend.0.clone()),
                Part::FailureSlot => filling.failure.clone().unwrap_or_default(),
                Part::DetailSlot => filling
                    .detail
                    .map_or_else(String::new, |detail| detail.0.clone()),
                Part::StatusSlot => filling
                    .status
                    .map_or_else(String::new, |status| status.to_string()),
            })
            .collect()
    }
    fn fillable(&self, slots: Slots) -> bool {
        self.0
            .iter()
            .filter_map(Slotted::slot)
            .all(|slot| slots.contains(&slot))
    }
}

/// Each failure's phrase, and the slots it may hold.
trait SayingFailure {
    fn failure(&self, failure: &Failure) -> String;
    fn every(&self) -> [(&Phrase, Slots); 33];
}
impl SayingFailure for FailureWording {
    fn failure(&self, failure: &Failure) -> String {
        let detail = |detail| Filling {
            detail: Some(detail),
            ..Filling::default()
        };
        let none = Filling::default;
        let (phrase, filling) = match failure {
            Failure::ProgramUnstarted(d) => (&self.program_unstarted_words.0, detail(d)),
            Failure::ProgramWithoutInput => (&self.program_without_input_words.0, none()),
            Failure::ProgramUnobserved(d) => (&self.program_unobserved_words.0, detail(d)),
            Failure::TextUnsupplied(d) => (&self.text_unsupplied_words.0, detail(d)),
            Failure::ProgramEnded(d) => (&self.program_ended_words.0, detail(d)),
            Failure::KeyUnsupplied => (&self.key_unsupplied_words.0, none()),
            Failure::AudioUnreadable => (&self.audio_unreadable_words.0, none()),
            Failure::DeadlineReached => (&self.deadline_reached_words.0, none()),
            Failure::AddressRefused => (&self.address_refused_words.0, none()),
            Failure::ModelInvalid => (&self.model_invalid_words.0, none()),
            Failure::ExchangeIncomplete => (&self.exchange_incomplete_words.0, none()),
            Failure::ServiceStatus(status) => (
                &self.service_status_words.0,
                Filling {
                    status: Some(*status),
                    ..Filling::default()
                },
            ),
            Failure::ResponseMalformed => (&self.response_malformed_words.0, none()),
            Failure::LiveUnsupported => (&self.live_unsupported_words.0, none()),
            Failure::FormatInvalid => (&self.format_invalid_words.0, none()),
            Failure::StallInvalid => (&self.stall_invalid_words.0, none()),
            Failure::ReopeningsInvalid => (&self.reopenings_invalid_words.0, none()),
            Failure::LiveAudioUnreadable => (&self.live_audio_unreadable_words.0, none()),
            Failure::LiveAddressRefused => (&self.live_address_refused_words.0, none()),
            Failure::LiveEventMalformed => (&self.live_event_malformed_words.0, none()),
            Failure::StreamStalled => (&self.stream_stalled_words.0, none()),
            Failure::LiveDeadlineReached => (&self.live_deadline_reached_words.0, none()),
            Failure::ServiceClosedOpening => (&self.service_closed_opening_words.0, none()),
            Failure::ServiceClosedSegments => (&self.service_closed_segments_words.0, none()),
            Failure::SessionRejected => (&self.session_rejected_words.0, none()),
            Failure::Network(d) => (&self.network_words.0, detail(d)),
            Failure::Service(d) => (&self.service_words.0, detail(d)),
            Failure::RuntimeUnbuilt(d) => (&self.runtime_unbuilt_words.0, detail(d)),
            Failure::BusUnreachable(d) => (&self.bus_unreachable_words.0, detail(d)),
            Failure::NotificationFailed(d) => (&self.notification_failed_words.0, detail(d)),
            Failure::NotificationUnidentified => (&self.notification_unidentified_words.0, none()),
            Failure::Described(d) => (&self.described_words.0, detail(d)),
            Failure::NothingHeard => (&self.nothing_heard_words.0, none()),
        };
        phrase.said(&filling)
    }
    fn every(&self) -> [(&Phrase, Slots); 33] {
        let Self {
            program_unstarted_words,
            program_without_input_words,
            program_unobserved_words,
            text_unsupplied_words,
            program_ended_words,
            key_unsupplied_words,
            audio_unreadable_words,
            deadline_reached_words,
            address_refused_words,
            model_invalid_words,
            exchange_incomplete_words,
            service_status_words,
            response_malformed_words,
            live_unsupported_words,
            format_invalid_words,
            stall_invalid_words,
            reopenings_invalid_words,
            live_audio_unreadable_words,
            live_address_refused_words,
            live_event_malformed_words,
            stream_stalled_words,
            live_deadline_reached_words,
            service_closed_opening_words,
            service_closed_segments_words,
            session_rejected_words,
            network_words,
            service_words,
            runtime_unbuilt_words,
            bus_unreachable_words,
            notification_failed_words,
            notification_unidentified_words,
            described_words,
            nothing_heard_words,
        } = self;
        [
            (&program_unstarted_words.0, DETAIL),
            (&program_without_input_words.0, NO_SLOT),
            (&program_unobserved_words.0, DETAIL),
            (&text_unsupplied_words.0, DETAIL),
            (&program_ended_words.0, DETAIL),
            (&key_unsupplied_words.0, NO_SLOT),
            (&audio_unreadable_words.0, NO_SLOT),
            (&deadline_reached_words.0, NO_SLOT),
            (&address_refused_words.0, NO_SLOT),
            (&model_invalid_words.0, NO_SLOT),
            (&exchange_incomplete_words.0, NO_SLOT),
            (&service_status_words.0, STATUS),
            (&response_malformed_words.0, NO_SLOT),
            (&live_unsupported_words.0, NO_SLOT),
            (&format_invalid_words.0, NO_SLOT),
            (&stall_invalid_words.0, NO_SLOT),
            (&reopenings_invalid_words.0, NO_SLOT),
            (&live_audio_unreadable_words.0, NO_SLOT),
            (&live_address_refused_words.0, NO_SLOT),
            (&live_event_malformed_words.0, NO_SLOT),
            (&stream_stalled_words.0, NO_SLOT),
            (&live_deadline_reached_words.0, NO_SLOT),
            (&service_closed_opening_words.0, NO_SLOT),
            (&service_closed_segments_words.0, NO_SLOT),
            (&session_rejected_words.0, NO_SLOT),
            (&network_words.0, DETAIL),
            (&service_words.0, DETAIL),
            (&runtime_unbuilt_words.0, DETAIL),
            (&bus_unreachable_words.0, DETAIL),
            (&notification_failed_words.0, DETAIL),
            (&notification_unidentified_words.0, NO_SLOT),
            (&described_words.0, DETAIL),
            (&nothing_heard_words.0, NO_SLOT),
        ]
    }
}

/// What did not come back from the translator, said; it holds no slot.
trait SayingUnobserved {
    fn unobserved(&self, unobserved: &nexus::Unobserved) -> String;
    fn every(&self) -> [&Phrase; 4];
}
impl SayingUnobserved for UnobservedWording {
    fn unobserved(&self, unobserved: &nexus::Unobserved) -> String {
        let phrase = match unobserved {
            nexus::Unobserved::Unsubmitted => &self.unsubmitted.0,
            nexus::Unobserved::Rejected(nexus::Rejection::Unadmitted) => &self.unadmitted.0,
            nexus::Unobserved::Rejected(nexus::Rejection::Undecodable) => &self.undecodable.0,
            nexus::Unobserved::Unanswered => &self.unanswered.0,
        };
        phrase.said(&Filling::default())
    }
    fn every(&self) -> [&Phrase; 4] {
        let Self {
            unsubmitted,
            unadmitted,
            undecodable,
            unanswered,
        } = self;
        [&unsubmitted.0, &unadmitted.0, &undecodable.0, &unanswered.0]
    }
}

/// Why a recording was interrupted, said; it holds no slot.
trait SayingInterruption {
    fn interruption(&self, cause: &InterruptionCause) -> String;
    fn every(&self) -> [&Phrase; 3];
}
impl SayingInterruption for InterruptionWording {
    fn interruption(&self, cause: &InterruptionCause) -> String {
        let phrase = match cause {
            InterruptionCause::MicrophoneLost => &self.microphone_lost.0,
            InterruptionCause::Unwritable => &self.unwritable.0,
            InterruptionCause::Gap => &self.gap.0,
        };
        phrase.said(&Filling::default())
    }
    fn every(&self) -> [&Phrase; 3] {
        let Self {
            microphone_lost,
            unwritable,
            gap,
        } = self;
        [&microphone_lost.0, &unwritable.0, &gap.0]
    }
}

trait SayingFailing {
    /// A failed try said: the failure's own phrase, or what was not observed.
    fn failing(&self, failing: &Failing) -> String;
}
impl SayingFailing for Wording {
    fn failing(&self, failing: &Failing) -> String {
        match failing {
            Failing::Failure(failure) => self.failure_wording.failure(failure),
            Failing::Unobserved(unobserved) => self.unobserved_wording.unobserved(unobserved),
        }
    }
}

/// Each notification, and the slots its title and body may hold.
trait Notifications {
    fn every(&self) -> [(&Notification, Slots); 7];
}
impl Notifications for NoticeWording {
    fn every(&self) -> [(&Notification, Slots); 7] {
        let Self {
            backend_failed,
            exhausted,
            text_copied,
            paste_failed,
            copy_failed,
            keep_failed,
            interrupted,
        } = self;
        [
            (&backend_failed.0, BACKEND_AND_FAILURE),
            (&exhausted.0, JOB),
            (&text_copied.0, JOB),
            (&paste_failed.0, JOB_AND_FAILURE),
            (&copy_failed.0, JOB_AND_FAILURE),
            (&keep_failed.0, JOB_AND_FAILURE),
            (&interrupted.0, JOB_AND_FAILURE),
        ]
    }
}

/// A notice turned into the finished words the translator shows, within the
/// deadline it has to show them.
pub trait Rendering {
    fn rendered(&self, wording: &Wording, desktop_deadline: DesktopDeadline) -> Notify_Data;
}
impl Rendering for Notice {
    fn rendered(&self, wording: &Wording, desktop_deadline: DesktopDeadline) -> Notify_Data {
        let notices = &wording.notice_wording;
        // Each arm: the notification, then what fills it, as `every` lists.
        let (notification, filling) = match self {
            Self::BackendFailed(attempt) => (
                &notices.backend_failed.0,
                Filling {
                    backend: Some(&attempt.backend_name),
                    failure: Some(wording.failing(&attempt.failing)),
                    ..Filling::default()
                },
            ),
            Self::Exhausted(job) => (
                &notices.exhausted.0,
                Filling {
                    job: Some(job),
                    ..Filling::default()
                },
            ),
            Self::Copied(job) => (
                &notices.text_copied.0,
                Filling {
                    job: Some(job),
                    ..Filling::default()
                },
            ),
            Self::DeliveryFailed(failed) => (
                match failed.delivery {
                    Delivery::Pasted => &notices.paste_failed.0,
                    Delivery::Copied => &notices.copy_failed.0,
                    Delivery::Kept => &notices.keep_failed.0,
                },
                Filling {
                    job: Some(&failed.job_id),
                    failure: Some(wording.failing(&failed.failing)),
                    ..Filling::default()
                },
            ),
            Self::RecordingInterrupted(interruption) => (
                &notices.interrupted.0,
                Filling {
                    job: Some(&interruption.job_id),
                    failure: Some(
                        wording
                            .interruption_wording
                            .interruption(&interruption.interruption_cause),
                    ),
                    ..Filling::default()
                },
            ),
        };
        Notify_Data {
            application_name: wording.application_name.clone(),
            notice_title: NoticeTitle(Text(notification.summary.0.said(&filling))),
            notice_body: NoticeBody(Text(notification.body.0.said(&filling))),
            desktop_deadline,
        }
    }
}

/// Whether every phrase of a Wording holds only slots its context can fill.
pub trait CheckingWording {
    fn fillable(&self) -> bool;
}
impl CheckingWording for Wording {
    fn fillable(&self) -> bool {
        let Self {
            application_name: _,
            notice_wording,
            failure_wording,
            unobserved_wording,
            interruption_wording,
        } = self;
        notice_wording
            .every()
            .into_iter()
            .all(|(notification, slots)| {
                notification.summary.0.fillable(slots) && notification.body.0.fillable(slots)
            })
            && failure_wording
                .every()
                .into_iter()
                .all(|(phrase, slots)| phrase.fillable(slots))
            && unobserved_wording
                .every()
                .into_iter()
                .chain(interruption_wording.every())
                .all(|phrase| phrase.fillable(NO_SLOT))
    }
}

#[cfg(test)]
mod tests;
