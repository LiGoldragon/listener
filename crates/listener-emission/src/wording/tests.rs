//! Rendering each phrase kind with its slots, and refusing a slot a phrase
//! cannot fill. The words are the test's own, one sentence per phrase.
use super::{CheckingWording, Rendering};
use crate::{
    DeliveryFailed_Data, InterruptionCause, Notice, NoticeBody, NoticeTitle, Notify_Data,
    RecordingInterrupted_Data,
};
use listener_library::Part::{BackendSlot, DetailSlot, FailureSlot, JobSlot, Said, StatusSlot};
use listener_library::*;

fn words(text: &str) -> Words {
    Words(Text(text.into()))
}

fn phrase(parts: &[Part]) -> Phrase {
    Phrase(parts.to_vec())
}

fn notification(title: &str, body: &[Part]) -> Notification {
    Notification {
        summary: Summary(phrase(&[Said(words(title))])),
        body: Body(phrase(body)),
    }
}

/// The test's words: each failure says its arm's name, then its slot.
fn wording() -> Wording {
    Wording {
        application_name: ApplicationName(words("Hearing")),
        notice_wording: NoticeWording {
            backend_failed: BackendFailed(notification(
                "tried",
                &[BackendSlot, Said(words(" said ")), FailureSlot],
            )),
            exhausted: Exhausted(notification("none", &[Said(words("job ")), JobSlot])),
            text_copied: TextCopied(notification("copied", &[JobSlot, Said(words(" copied"))])),
            paste_failed: PasteFailed(notification(
                "unpasted",
                &[JobSlot, Said(words(" / ")), FailureSlot],
            )),
            copy_failed: CopyFailed(notification(
                "uncopied",
                &[JobSlot, Said(words(" / ")), FailureSlot],
            )),
            keep_failed: KeepFailed(notification(
                "unkept",
                &[JobSlot, Said(words(" / ")), FailureSlot],
            )),
            interrupted: Interrupted(notification(
                "interrupted",
                &[JobSlot, Said(words(" because ")), FailureSlot],
            )),
        },
        failure_wording: FailureWording {
            program_unstarted_words: ProgramUnstartedWords(phrase(&[
                Said(words("ProgramUnstarted")),
                DetailSlot,
            ])),
            program_without_input_words: ProgramWithoutInputWords(phrase(&[Said(words(
                "ProgramWithoutInput",
            ))])),
            program_unobserved_words: ProgramUnobservedWords(phrase(&[
                Said(words("ProgramUnobserved")),
                DetailSlot,
            ])),
            text_unsupplied_words: TextUnsuppliedWords(phrase(&[
                Said(words("TextUnsupplied")),
                DetailSlot,
            ])),
            program_ended_words: ProgramEndedWords(phrase(&[
                Said(words("ProgramEnded")),
                DetailSlot,
            ])),
            key_unsupplied_words: KeyUnsuppliedWords(phrase(&[Said(words("KeyUnsupplied"))])),
            audio_unreadable_words: AudioUnreadableWords(phrase(&[Said(words("AudioUnreadable"))])),
            deadline_reached_words: DeadlineReachedWords(phrase(&[Said(words("DeadlineReached"))])),
            address_refused_words: AddressRefusedWords(phrase(&[Said(words("AddressRefused"))])),
            model_invalid_words: ModelInvalidWords(phrase(&[Said(words("ModelInvalid"))])),
            exchange_incomplete_words: ExchangeIncompleteWords(phrase(&[Said(words(
                "ExchangeIncomplete",
            ))])),
            service_status_words: ServiceStatusWords(phrase(&[
                Said(words("ServiceStatus")),
                StatusSlot,
            ])),
            response_malformed_words: ResponseMalformedWords(phrase(&[Said(words(
                "ResponseMalformed",
            ))])),
            live_unsupported_words: LiveUnsupportedWords(phrase(&[Said(words("LiveUnsupported"))])),
            format_invalid_words: FormatInvalidWords(phrase(&[Said(words("FormatInvalid"))])),
            stall_invalid_words: StallInvalidWords(phrase(&[Said(words("StallInvalid"))])),
            reopenings_invalid_words: ReopeningsInvalidWords(phrase(&[Said(words(
                "ReopeningsInvalid",
            ))])),
            live_audio_unreadable_words: LiveAudioUnreadableWords(phrase(&[Said(words(
                "LiveAudioUnreadable",
            ))])),
            live_address_refused_words: LiveAddressRefusedWords(phrase(&[Said(words(
                "LiveAddressRefused",
            ))])),
            live_event_malformed_words: LiveEventMalformedWords(phrase(&[Said(words(
                "LiveEventMalformed",
            ))])),
            stream_stalled_words: StreamStalledWords(phrase(&[Said(words("StreamStalled"))])),
            live_deadline_reached_words: LiveDeadlineReachedWords(phrase(&[Said(words(
                "LiveDeadlineReached",
            ))])),
            service_closed_opening_words: ServiceClosedOpeningWords(phrase(&[Said(words(
                "ServiceClosedOpening",
            ))])),
            service_closed_segments_words: ServiceClosedSegmentsWords(phrase(&[Said(words(
                "ServiceClosedSegments",
            ))])),
            session_rejected_words: SessionRejectedWords(phrase(&[Said(words("SessionRejected"))])),
            network_words: NetworkWords(phrase(&[Said(words("Network")), DetailSlot])),
            service_words: ServiceWords(phrase(&[Said(words("Service")), DetailSlot])),
            runtime_unbuilt_words: RuntimeUnbuiltWords(phrase(&[
                Said(words("RuntimeUnbuilt")),
                DetailSlot,
            ])),
            bus_unreachable_words: BusUnreachableWords(phrase(&[
                Said(words("BusUnreachable")),
                DetailSlot,
            ])),
            notification_failed_words: NotificationFailedWords(phrase(&[
                Said(words("NotificationFailed")),
                DetailSlot,
            ])),
            notification_unidentified_words: NotificationUnidentifiedWords(phrase(&[Said(words(
                "NotificationUnidentified",
            ))])),
            described_words: DescribedWords(phrase(&[Said(words("Described")), DetailSlot])),
            nothing_heard_words: NothingHeardWords(phrase(&[Said(words("NothingHeard"))])),
        },
        unobserved_wording: UnobservedWording {
            unsubmitted: Unsubmitted(phrase(&[Said(words("unsubmitted"))])),
            unadmitted: Unadmitted(phrase(&[Said(words("unadmitted"))])),
            undecodable: Undecodable(phrase(&[Said(words("undecodable"))])),
            unanswered: Unanswered(phrase(&[Said(words("unanswered"))])),
        },
        interruption_wording: InterruptionWording {
            microphone_lost: MicrophoneLost(phrase(&[Said(words("unplugged"))])),
            unwritable: Unwritable(phrase(&[Said(words("full"))])),
            gap: Gap(phrase(&[Said(words("gapped"))])),
        },
    }
}

fn notify(title: &str, body: &str) -> Notify_Data {
    Notify_Data {
        application_name: ApplicationName(words("Hearing")),
        notice_title: NoticeTitle(Text(title.into())),
        notice_body: NoticeBody(Text(body.into())),
        desktop_deadline: deadline(),
    }
}

fn deadline() -> DesktopDeadline {
    DesktopDeadline(Seconds(5))
}

fn job() -> JobId {
    JobId("j1".into())
}

#[test]
fn a_try_is_said_with_its_backend_and_its_failure() {
    let attempt = |failing| {
        Notice::BackendFailed(Try {
            backend_name: BackendName("whisper".into()),
            failing,
        })
        .rendered(&wording(), deadline())
    };
    assert_eq!(
        attempt(Failing::Failure(Failure::ServiceStatus(503))),
        notify("tried", "whisper said ServiceStatus503")
    );
    assert_eq!(
        attempt(Failing::Failure(Failure::Network(Detail("reset".into())))),
        notify("tried", "whisper said Networkreset")
    );
    assert_eq!(
        attempt(Failing::Failure(Failure::SessionRejected)),
        notify("tried", "whisper said SessionRejected")
    );
    assert_eq!(
        attempt(Failing::Failure(Failure::Described(Detail(
            "old prose".into()
        )))),
        notify("tried", "whisper said Describedold prose")
    );
    for (unobserved, said) in [
        (nexus::Unobserved::Unsubmitted, "unsubmitted"),
        (
            nexus::Unobserved::Rejected(nexus::Rejection::Unadmitted),
            "unadmitted",
        ),
        (
            nexus::Unobserved::Rejected(nexus::Rejection::Undecodable),
            "undecodable",
        ),
        (nexus::Unobserved::Unanswered, "unanswered"),
    ] {
        assert_eq!(
            attempt(Failing::Unobserved(unobserved)),
            notify("tried", &format!("whisper said {said}"))
        );
    }
}

#[test]
fn a_job_notice_is_said_with_its_job() {
    assert_eq!(
        Notice::Exhausted(job()).rendered(&wording(), deadline()),
        notify("none", "job j1")
    );
    assert_eq!(
        Notice::Copied(job()).rendered(&wording(), deadline()),
        notify("copied", "j1 copied")
    );
}

#[test]
fn a_failed_delivery_is_said_by_how_it_was_to_be_delivered() {
    for (delivery, title) in [
        (Delivery::Pasted, "unpasted"),
        (Delivery::Copied, "uncopied"),
        (Delivery::Kept, "unkept"),
    ] {
        assert_eq!(
            Notice::DeliveryFailed(DeliveryFailed_Data {
                job_id: job(),
                delivery,
                failing: Failing::Failure(Failure::ProgramEnded(Detail("exit 1".into()))),
            })
            .rendered(&wording(), deadline()),
            notify(title, "j1 / ProgramEndedexit 1")
        );
    }
}

#[test]
fn an_interruption_is_said_with_its_cause() {
    for (interruption_cause, said) in [
        (InterruptionCause::MicrophoneLost, "unplugged"),
        (InterruptionCause::Unwritable, "full"),
        (InterruptionCause::Gap, "gapped"),
    ] {
        assert_eq!(
            Notice::RecordingInterrupted(RecordingInterrupted_Data {
                job_id: job(),
                interruption_cause,
            })
            .rendered(&wording(), deadline()),
            notify("interrupted", &format!("j1 because {said}"))
        );
    }
}

#[test]
fn the_test_words_fill_every_slot() {
    assert!(wording().fillable());
}

#[test]
fn a_slot_its_context_cannot_fill_is_refused() {
    let mut unfillable = wording();
    // An exhausted job has no backend.
    unfillable
        .notice_wording
        .exhausted
        .0
        .summary
        .0
        .0
        .push(BackendSlot);
    assert!(!unfillable.fillable());

    let mut unfillable = wording();
    // A key that was not supplied has no detail.
    unfillable
        .failure_wording
        .key_unsupplied_words
        .0
        .0
        .push(DetailSlot);
    assert!(!unfillable.fillable());

    let mut unfillable = wording();
    // A failure's own phrase cannot hold a failure.
    unfillable
        .failure_wording
        .network_words
        .0
        .0
        .push(FailureSlot);
    assert!(!unfillable.fillable());

    let mut unfillable = wording();
    // What the translator did not answer holds no slot.
    unfillable.unobserved_wording.unanswered.0.0.push(JobSlot);
    assert!(!unfillable.fillable());

    let mut unfillable = wording();
    // Only a status fills a status.
    unfillable
        .failure_wording
        .service_words
        .0
        .0
        .push(StatusSlot);
    assert!(!unfillable.fillable());

    let mut unfillable = wording();
    unfillable.interruption_wording.gap.0.0.push(JobSlot);
    assert!(!unfillable.fillable());
}
