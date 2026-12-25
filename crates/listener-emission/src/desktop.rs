//! What is done on the desktop: a text given to a program, a notice shown.
use crate::{Notify_Data, Words, emitting::Bounding};
use listener_library::{DesktopDeadline, Detail, Failure, Program, Seconds, Text};
use nexus::Unobserved;
use std::collections::HashMap;
use tokio::time::timeout;
use translator_contract::{
    Argument, Arguments, Emittable, Ending, ExitCode, Milliseconds, ProcessCall, ProcessReturn,
    StandardInput, Timeout,
};

/// Whether a program ended as one that did its work does.
pub trait Succeeding {
    fn succeeded(&self) -> bool;
}
impl Succeeding for ProcessReturn {
    fn succeeded(&self) -> bool {
        self.ending == Ending::ExitCode(ExitCode(0))
    }
}

pub trait Giving {
    /// The program run to its end within the time it has.
    fn run(
        &self,
        arguments: Vec<Argument>,
        standard_input: StandardInput,
        limit: Seconds,
    ) -> Result<ProcessReturn, Unobserved>;

    /// Gives the program the text on its standard input: its failure, when it
    /// ends with one.
    fn give(&self, text: &Text, deadline: DesktopDeadline) -> Result<Option<Failure>, Unobserved>;
}
impl Giving for Program {
    fn run(
        &self,
        arguments: Vec<Argument>,
        standard_input: StandardInput,
        limit: Seconds,
    ) -> Result<ProcessReturn, Unobserved> {
        ProcessCall {
            program: translator_contract::Program(self.0.clone()),
            arguments: Arguments(arguments),
            standard_input,
            timeout: Timeout(Milliseconds(limit.0.saturating_mul(1000))),
        }
        .emit()
    }

    fn give(&self, text: &Text, deadline: DesktopDeadline) -> Result<Option<Failure>, Unobserved> {
        let returned = self.run(Vec::new(), StandardInput::Text(text.0.clone()), deadline.0)?;
        Ok((!returned.succeeded())
            .then_some(Failure::ProgramEnded(Detail(returned.standard_error.0))))
    }
}

impl Notify_Data {
    /// Shows the notice in the words the translator was started with.
    pub async fn show(&self) -> Result<(), Failure> {
        let words = Words::of_process()
            .map_err(|error| Failure::NotificationFailed(Detail(error.to_string())))?;
        timeout(self.desktop_deadline.0.bound(), self.shown(words))
            .await
            .unwrap_or(Err(Failure::DeadlineReached))
    }

    async fn shown(&self, words: Words) -> Result<(), Failure> {
        let application = words.application_name.0.clone();
        let said = words.said(&self.notice);
        // The notification standard treats body text as an optional markup fragment.
        let body = said
            .sentence
            .0
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let connection = zbus::Connection::session()
            .await
            .map_err(|error| Failure::BusUnreachable(Detail(error.to_string())))?;
        let message = connection
            .call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    application,
                    0u32,
                    "",
                    said.title.0,
                    body,
                    Vec::<&str>::new(),
                    HashMap::<&str, zbus::zvariant::Value<'_>>::new(),
                    -1i32,
                ),
            )
            .await
            .map_err(|error| Failure::NotificationFailed(Detail(error.to_string())))?;
        message
            .body()
            .deserialize::<u32>()
            .map(|_| ())
            .map_err(|_| Failure::NotificationUnidentified)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus::Rejection;

    #[test]
    fn a_text_is_given_or_its_program_fails_or_goes_unobserved() {
        let give = |program: &str| {
            Program(program.into()).give(&Text("some words".into()), DesktopDeadline(Seconds(5)))
        };
        assert_eq!(give("cat"), Ok(None));
        assert_eq!(
            give("false"),
            Ok(Some(Failure::ProgramEnded(Detail(String::new()))))
        );
        assert_eq!(
            give("/no/such/program"),
            Err(Unobserved::Rejection(Rejection::Unadmitted))
        );
        // It writes for ever, so it is stopped.
        assert_eq!(give("yes"), Err(Unobserved::Unanswered));
    }
}
