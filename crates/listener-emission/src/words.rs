//! The words he reads. The translator is started with the file that holds them;
//! a notice finds there its title and its whole sentence, by what happened.
#[rustfmt::skip]
#[path = "generated/words.rs"]
mod generated;
use crate::Notice;
use datom_codec::{Datom, Datomizable, Form, FormVariant};
pub use generated::Words;
use generated::{Cause, Said, Sentence, Title, Told};
use listener_library::Failing;
use nexus::Unobserved;

impl Words {
    /// Read from the file the translator's one argument names, and again for
    /// every notice, so they change while the Listener runs.
    pub fn of_process() -> Result<Self, Box<dyn std::error::Error>> {
        let file = std::env::args_os().nth(1).unwrap_or_default();
        listener_place::read_datom(std::fs::read_to_string(file)?)
    }

    /// The title and the whole sentence for what happened.
    pub fn said(self, notice: &Notice) -> Said {
        match notice {
            Notice::Try(attempt) => (self.backend_failed.0)
                .said(cause(&attempt.failing))
                .filled("{backend}", &attempt.backend_name.0),
            Notice::Exhausted => self.exhausted.0,
            Notice::Copied => self.copied.0,
            Notice::PasteFailed(failing) => self.paste_failed.0.said(cause(failing)),
            Notice::CopyFailed(failing) => self.copy_failed.0.said(cause(failing)),
            Notice::InterruptionCause(cause) => {
                (self.recording_interrupted.0).said(cause.datomize(Vec::new()))
            }
        }
    }
}

/// What happened: the one variant that names it, with what it carries.
fn cause(failing: &Failing) -> Datom {
    match failing {
        Failing::Failure(failure) => failure.datomize(Vec::new()),
        Failing::Unobserved(Unobserved::Rejection(rejection)) => rejection.datomize(Vec::new()),
        Failing::Unobserved(unobserved) => unobserved.datomize(Vec::new()),
    }
}

impl Told {
    /// The sentence of the cause; a cause that has none is said by its name.
    fn said(mut self, cause: Datom) -> Said {
        let (name, detail) = match &cause.form {
            Form::FormVariant(FormVariant { symbol, datom }) => {
                (symbol.0.clone(), text(&datom.form))
            }
            name => (text(name), String::new()),
        };
        Said {
            title: self.title,
            sentence: (self.cause_sentence_map)
                .remove(&Cause(name.clone()))
                .unwrap_or(Sentence(name)),
        }
        .filled("{detail}", &detail)
    }
}

fn text(form: &Form) -> String {
    match form {
        Form::Bare(text) | Form::String(text) => text.clone(),
        _ => String::new(),
    }
}

impl Said {
    fn filled(self, mark: &str, with: &str) -> Self {
        Self {
            title: Title(self.title.0.replace(mark, with)),
            sentence: Sentence(self.sentence.0.replace(mark, with)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InterruptionCause;
    use listener_library::{BackendName, Detail, Failure, Try};
    use nexus::Rejection;

    fn said(notice: &Notice) -> (String, String) {
        let words = include_str!("../words.datom").to_owned();
        let said = listener_place::read_datom::<Words>(words)
            .expect("the words he is shown")
            .said(notice);
        (said.title.0, said.sentence.0)
    }

    /// Whole: it names nothing by its variant, and leaves no mark unfilled.
    fn whole(notice: Notice) {
        let (title, sentence) = said(&notice);
        for text in [&title, &sentence] {
            assert!(
                text.contains(' ') && !text.contains(['{', '}']),
                "{notice:?}: {text}"
            );
        }
    }

    #[test]
    fn everything_that_can_happen_has_its_whole_sentence() {
        let detail = || Detail("what was said".into());
        let unobserved = || {
            [
                Unobserved::Unsubmitted,
                Unobserved::Rejection(Rejection::Unadmitted),
                Unobserved::Rejection(Rejection::Undecodable),
                Unobserved::Unanswered,
            ]
            .map(Failing::Unobserved)
        };
        let heard = [
            Failure::KeyUnsupplied,
            Failure::AudioUnreadable,
            Failure::DeadlineReached,
            Failure::AddressRefused,
            Failure::ModelInvalid,
            Failure::ExchangeIncomplete,
            Failure::ServiceStatus(500),
            Failure::ResponseMalformed,
            Failure::LiveUnsupported,
            Failure::LiveAudioUnreadable,
            Failure::LiveAddressRefused,
            Failure::LiveEventMalformed,
            Failure::LiveDeadlineReached,
            Failure::StreamStalled,
            Failure::ServiceClosedOpening,
            Failure::ServiceClosedSegments,
            Failure::SessionRejected,
            Failure::Network(detail()),
            Failure::Service(detail()),
            Failure::RuntimeUnbuilt(detail()),
            Failure::NothingHeard,
        ]
        .map(Failing::Failure);
        for failing in heard.into_iter().chain(unobserved()) {
            whole(Notice::Try(Try {
                backend_name: BackendName("openai".into()),
                failing,
            }));
        }
        let ended = || Failing::Failure(Failure::ProgramEnded(detail()));
        for failing in unobserved().into_iter().chain([ended()]) {
            whole(Notice::PasteFailed(failing.clone()));
            whole(Notice::CopyFailed(failing));
        }
        for cause in [
            InterruptionCause::MicrophoneLost,
            InterruptionCause::Unwritable,
            InterruptionCause::Gap,
        ] {
            whole(Notice::InterruptionCause(cause));
        }
        whole(Notice::Exhausted);
        whole(Notice::Copied);
    }

    #[test]
    fn a_sentence_carries_the_backend_and_what_was_said() {
        assert_eq!(
            said(&Notice::Try(Try {
                backend_name: BackendName("openai".into()),
                failing: Failing::Failure(Failure::ServiceStatus(500)),
            })),
            (
                "No text from openai".into(),
                "openai refused with HTTP status 500.".into()
            )
        );
    }
}
