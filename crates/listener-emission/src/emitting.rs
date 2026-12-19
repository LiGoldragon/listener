//! How each emission is carried out in the world: the translator's end of the
//! contract, under the `emitting` feature.
use crate::desktop::{Delivering, NotifyingDesktop};
use crate::transcription::{Listening, Transcribing, TranscribingSpan};
use crate::{
    Copying_Data, Emission, Listening_Data, Notifying_Data, Outcome, Pasting_Data,
    SpanTranscription_Data, Transcription_Data,
};
use listener_library::{Detail, Failure};
use nexus::Unobserved;
use std::future::Future;

/// A body is driven to its end on a runtime built for the one emission.
trait Driving<Success>: Future<Output = Result<Success, Failure>> + Sized {
    /// The body's own result, or the failure of a runtime that could not be
    /// built.
    fn driven(self) -> Result<Success, Failure>;
}
impl<Success, Body: Future<Output = Result<Success, Failure>>> Driving<Success> for Body {
    fn driven(self) -> Result<Success, Failure> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| Failure::RuntimeUnbuilt(Detail(error.to_string())))?;
        runtime.block_on(self)
    }
}

/// Ethos Zero generates each emission's outcome, but no dispatch body. None of
/// these emissions ends unobserved: each carries its own failure.
impl translator_contract::Emittable for Emission {
    type Outcome = Outcome;

    fn emit(&self) -> Result<Outcome, Unobserved> {
        Ok(match self {
            Self::Listen(request) => Outcome::Listening(
                request
                    .clone()
                    .listen()
                    .driven()
                    .unwrap_or_else(Listening_Data::Failure),
            ),
            Self::Transcribe(request) => Outcome::Transcription(
                request
                    .clone()
                    .transcribe()
                    .driven()
                    .unwrap_or_else(Transcription_Data::Failure),
            ),
            Self::TranscribeSpan(request) => {
                Outcome::SpanTranscription(request.clone().transcribe_span().driven().map_or_else(
                    SpanTranscription_Data::Failure,
                    SpanTranscription_Data::Heard,
                ))
            }
            Self::Paste(request) => Outcome::Pasting(
                request
                    .program
                    .clone()
                    .deliver(request.text.clone(), request.desktop_deadline)
                    .driven()
                    .map_or_else(Pasting_Data::Failure, |()| Pasting_Data::Pasted),
            ),
            Self::Copy(request) => Outcome::Copying(
                request
                    .program
                    .clone()
                    .deliver(request.text.clone(), request.desktop_deadline)
                    .driven()
                    .map_or_else(Copying_Data::Failure, |()| Copying_Data::Copied),
            ),
            Self::Notify(words) => Outcome::Notifying(
                words
                    .clone()
                    .notify()
                    .driven()
                    .map_or_else(Notifying_Data::Failure, |()| Notifying_Data::Notified),
            ),
        })
    }
}
