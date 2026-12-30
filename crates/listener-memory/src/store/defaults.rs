//! What a store begins with, from `defaults.datom`, read when this is built.
use listener_library::{Milliseconds, Seconds};
use meta_signal_listener::{
    AnswerFlaw, AudibleTime, BrokenAnswer, Continuity, HearingRules, HeldBytes, LongNotice,
    Loudness, NoticeBytes, PauseLength, PauseSearch, PieceLimit, SessionLength, WaitingSound,
};

include!(concat!(env!("OUT_DIR"), "/defaults.rs"));

/// The limits an older store held; one it did not hold is given here.
pub(super) fn completed(held: Continuity) -> Continuity {
    let given = continuity();
    Continuity {
        piece_limit: PieceLimit(held.piece_limit.0.or(given.piece_limit.0)),
        long_notice: LongNotice(held.long_notice.0.or(given.long_notice.0)),
        session_length: SessionLength(held.session_length.0.or(given.session_length.0)),
    }
}
