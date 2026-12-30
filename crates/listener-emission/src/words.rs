//! The words he reads. They are in the file `words.datom` of the place; a
//! notice finds there its title and its whole sentence, by what happened.
#[rustfmt::skip]
#[path = "generated/words.rs"]
mod generated;
use crate::Notice;
use datom_codec::{Datomizable, Form, FormVariant};
use generated::{Cause, Sentence, Title, Told};
pub use generated::{Said, Words};
use std::{fs, io};
use translator::Worded;

impl Words {
    /// As the file stands now: read for every notice, so they change while the
    /// Listener runs.
    pub fn of_place() -> io::Result<Self> {
        let words = Self::read(&fs::read_to_string("words.datom")?)
            .map_err(|error| io::Error::other(error.word()))?;
        if !crate::quality::valid_repeat_limit(&words.repeat_limit) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "words.datom: repeat limit needs at least two copies and a positive phrase length",
            ));
        }
        Ok(words)
    }

    pub(crate) fn truncated_store(self, store: &crate::StorePath) -> Said {
        let path = store
            .0
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        self.truncated_store.0.filled("{store}", &path)
    }

    /// The title and the whole sentence for what happened.
    pub fn said(self, notice: &Notice) -> Said {
        match notice {
            Notice::Try(attempt) => (self.backend_failed.0)
                .said(&attempt.failing)
                .filled("{backend}", &attempt.backend_name.0),
            Notice::Copied => self.copied.0,
            Notice::NotPasted(cause) => self.not_pasted.0.said(cause),
            Notice::NotCopied(cause) => self.not_copied.0.said(cause),
            Notice::InterruptionCause(cause) => self.recording_interrupted.0.said(cause),
            Notice::SoundWaiting => self.sound_waiting.0,
            Notice::RecordingLong(time) => self
                .recording_long
                .0
                .filled("{seconds}", &time.0.to_string()),
            Notice::AlreadyRecording => self.already_recording.0,
            Notice::NotBegun(cause) => self.not_begun.0.said(cause),
            Notice::QualityWarning(warning) => self.suspect.0.said(warning),
        }
    }
}

impl Told {
    /// The sentence of what happened; what has none is said by its names.
    fn said(self, happened: &impl Datomizable) -> Said {
        let happened = happened.datomize(Vec::new());
        let (sentence, detail) = (self.sentence(&happened.form))
            .unwrap_or_else(|| (Sentence(happened.form.told()), String::new()));
        Said {
            title: self.title,
            sentence,
        }
        .filled("{detail}", &detail)
    }

    /// The sentence of the first name that has one, from the outside in, and
    /// what that name carries.
    fn sentence(&self, form: &Form) -> Option<(Sentence, String)> {
        let (name, carried) = match form {
            Form::FormVariant(FormVariant { symbol, datom }) => (&symbol.0, Some(&datom.form)),
            Form::Bare(name) => (name, None),
            _ => return None,
        };
        match self.cause_sentence_map.get(&Cause(name.clone())) {
            Some(sentence) => Some((
                sentence.clone(),
                carried.map(Form::told).unwrap_or_default(),
            )),
            None => self.sentence(carried?),
        }
    }
}

/// What a form holds, its names and texts in a row.
trait Telling {
    fn told(&self) -> String;
}
impl Telling for Form {
    fn told(&self) -> String {
        match self {
            Form::Bare(text) | Form::String(text) => text.clone(),
            Form::FormVariant(FormVariant { symbol, datom }) => {
                format!("{} {}", symbol.0, datom.form.told())
            }
            Form::Struct(parts) | Form::Vector(parts) | Form::Map(parts) => {
                let told: Vec<_> = parts.iter().map(|part| part.form.told()).collect();
                told.join(" ")
            }
        }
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
    use crate::{InterruptionCause, NotBegun};
    use listener_library::{
        BackendName, CopyCallEnd, CopyExit, Detail, FailedTool, Failing, Failure, KeyUnsupplied,
        NotCopied, NotPasted, PasteCallEnd, PasteExit, Seconds, StartDeadline, Try, UnknownBackend,
    };
    use nexus::{Rejection, Unobserved};
    use translator_contract::{ExitCode, ProcessSignal, StandardError, Stopped, Unstarted};

    fn said(notice: &Notice) -> (String, String) {
        let said = Words::read(include_str!("../words.datom"))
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

    fn failed() -> FailedTool {
        FailedTool {
            exit_code: ExitCode(7),
            standard_error: StandardError("what was said".into()),
        }
    }

    fn attempt(failing: Failing) -> Notice {
        Notice::Try(Try {
            backend_name: BackendName("openai".into()),
            failing,
        })
    }

    #[test]
    fn everything_that_can_happen_has_its_whole_sentence() {
        let detail = || Detail("what was said".into());
        let key = [
            KeyUnsupplied::Untuned,
            KeyUnsupplied::Unstarted(Unstarted::NotFound),
            KeyUnsupplied::Stopped(Stopped::TimedOut),
            KeyUnsupplied::NoKey,
            KeyUnsupplied::FailedTool(failed()),
            KeyUnsupplied::ProcessSignal(ProcessSignal::Kill),
        ];
        let heard = [
            Failure::AudioUnreadable,
            Failure::StreamStalled,
            Failure::DeadlineReached,
            Failure::AddressRefused,
            Failure::Network(detail()),
            Failure::Service(detail()),
            Failure::ServiceClosed(detail()),
            Failure::ResponseMalformed,
            Failure::NothingHeard,
            Failure::RuntimeUnbuilt(detail()),
        ];
        for failure in heard.into_iter().chain(key.map(Failure::KeyUnsupplied)) {
            whole(attempt(Failing::Failure(failure)));
        }
        for unobserved in [
            Unobserved::Unsubmitted,
            Unobserved::Rejection(Rejection::Unadmitted),
            Unobserved::Rejection(Rejection::Undecodable),
            Unobserved::Unanswered,
        ] {
            whole(attempt(Failing::Unobserved(unobserved.clone())));
            whole(Notice::NotPasted(NotPasted::Unobserved(unobserved.clone())));
            whole(Notice::NotCopied(NotCopied::Unobserved(unobserved)));
        }
        for end in [
            PasteCallEnd::Untuned,
            PasteCallEnd::Unstarted(Unstarted::NotFound),
            PasteCallEnd::Stopped(Stopped::TimedOut),
            PasteCallEnd::TextNotTakenWhole,
            PasteCallEnd::PasteExit(PasteExit::FailedTool(failed())),
            PasteCallEnd::ProcessSignal(ProcessSignal::Kill),
        ] {
            whole(Notice::NotPasted(NotPasted::PasteCallEnd(end)));
        }
        for end in [
            CopyCallEnd::Untuned,
            CopyCallEnd::Unstarted(Unstarted::NotFound),
            CopyCallEnd::Stopped(Stopped::TimedOut),
            CopyCallEnd::TextNotTakenWhole,
            CopyCallEnd::CopyExit(CopyExit::FailedTool(failed())),
            CopyCallEnd::ProcessSignal(ProcessSignal::Kill),
        ] {
            whole(Notice::NotCopied(NotCopied::CopyCallEnd(end)));
        }
        for cause in [
            InterruptionCause::MicrophoneLost,
            InterruptionCause::Unwritable,
            InterruptionCause::Gap,
            InterruptionCause::DiskSlow,
            InterruptionCause::ListenerStopped,
        ] {
            whole(Notice::InterruptionCause(cause));
        }
        for cause in [
            NotBegun::NoBackend,
            NotBegun::UnknownBackend(UnknownBackend(BackendName("openai".into()))),
            NotBegun::NoMicrophone,
            NotBegun::StartDeadline(StartDeadline(Seconds(2))),
            NotBegun::Unwritable,
        ] {
            whole(Notice::NotBegun(cause));
        }
        whole(Notice::Copied);
        whole(Notice::SoundWaiting);
    }

    #[test]
    fn a_sentence_carries_the_backend_and_what_was_said() {
        let refused = Failure::Service(Detail("500: no".into()));
        assert_eq!(
            said(&attempt(Failing::Failure(refused))),
            (
                "No text from openai".into(),
                "openai refused: 500: no".into()
            )
        );
        let failed = PasteCallEnd::PasteExit(PasteExit::FailedTool(failed()));
        assert_eq!(
            said(&Notice::NotPasted(NotPasted::PasteCallEnd(failed))),
            (
                "Text not pasted".into(),
                "The paste program failed: 7 what was said".into()
            )
        );
    }
}
