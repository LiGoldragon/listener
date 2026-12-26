//! What is done on the desktop: a text given to a program, a notice shown.
use crate::{CopyCall, NotifyCall, NotifyCallEnd, NotifyExit, PasteCall, Programs, Words};
use listener_library::{
    CopyCallEnd, CopyExit, DesktopDeadline, FailedTool, PasteCallEnd, PasteExit, Seconds,
};
use translator::Calling;
use translator_contract::{
    Ending, InputTaken, PROGRAMS, ProcessCallEnd, ProcessCallable, ProcessReturn, Resting, Timeout,
};

/// The seconds some call has, as it is told them.
pub trait Timing {
    fn timeout(self) -> Option<Timeout>;
}
impl Timing for Seconds {
    fn timeout(self) -> Option<Timeout> {
        Some(Timeout(self.0.saturating_mul(1000)))
    }
}
impl Timing for DesktopDeadline {
    fn timeout(self) -> Option<Timeout> {
        self.0.timeout()
    }
}

impl ProcessCallable for PasteCall {
    type End = PasteCallEnd;

    fn run(&self) -> PasteCallEnd {
        let programs = PROGRAMS.read::<Programs>().ok();
        let Some(program) = programs.and_then(|programs| programs.paste.0) else {
            return PasteCallEnd::Untuned;
        };
        let ProcessReturn {
            ending,
            input_taken,
            standard_error,
            ..
        } = match program.call(&[], &self.text.0, self.desktop_deadline.timeout()) {
            ProcessCallEnd::Unstarted(unstarted) => return PasteCallEnd::Unstarted(unstarted),
            ProcessCallEnd::Stopped(stopped) => return PasteCallEnd::Stopped(stopped),
            ProcessCallEnd::ProcessReturn(returned) => returned,
        };
        let exit_code = match ending {
            Ending::ProcessSignal(signal) => return PasteCallEnd::ProcessSignal(signal),
            Ending::ExitCode(code) => code,
        };
        PasteCallEnd::PasteExit(match exit_code.0 {
            0 if input_taken == InputTaken::Partly => return PasteCallEnd::TextNotTakenWhole,
            0 => PasteExit::Delivered,
            2 => PasteExit::WrongArguments,
            3 => PasteExit::NoFocusedWindow,
            4 => PasteExit::FocusUnknown,
            5 => PasteExit::FocusMoved,
            _ => PasteExit::FailedTool(FailedTool {
                exit_code,
                standard_error,
            }),
        })
    }
}

impl ProcessCallable for CopyCall {
    type End = CopyCallEnd;

    fn run(&self) -> CopyCallEnd {
        let programs = PROGRAMS.read::<Programs>().ok();
        let Some(program) = programs.and_then(|programs| programs.copy.0) else {
            return CopyCallEnd::Untuned;
        };
        let ProcessReturn {
            ending,
            input_taken,
            standard_error,
            ..
        } = match program.call(&[], &self.text.0, self.desktop_deadline.timeout()) {
            ProcessCallEnd::Unstarted(unstarted) => return CopyCallEnd::Unstarted(unstarted),
            ProcessCallEnd::Stopped(stopped) => return CopyCallEnd::Stopped(stopped),
            ProcessCallEnd::ProcessReturn(returned) => returned,
        };
        let exit_code = match ending {
            Ending::ProcessSignal(signal) => return CopyCallEnd::ProcessSignal(signal),
            Ending::ExitCode(code) => code,
        };
        CopyCallEnd::CopyExit(match exit_code.0 {
            0 if input_taken == InputTaken::Partly => return CopyCallEnd::TextNotTakenWhole,
            0 => CopyExit::Copied,
            _ => CopyExit::FailedTool(FailedTool {
                exit_code,
                standard_error,
            }),
        })
    }
}

/// A notice is told in the words as they are when it is shown.
impl ProcessCallable for NotifyCall {
    type End = NotifyCallEnd;

    fn run(&self) -> NotifyCallEnd {
        let Ok(words) = Words::of_place() else {
            return NotifyCallEnd::Wordless;
        };
        let programs = PROGRAMS.read::<Programs>().ok();
        let Some(program) = programs.and_then(|programs| programs.notify.0) else {
            return NotifyCallEnd::Untuned;
        };
        let said = words.said(&self.notice);
        // A desktop may read the sentence as markup.
        let sentence = (said.sentence.0)
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let words = [said.title.0, sentence];
        let returned = match program.call(&words, "", self.desktop_deadline.timeout()) {
            ProcessCallEnd::Unstarted(unstarted) => return NotifyCallEnd::Unstarted(unstarted),
            ProcessCallEnd::Stopped(stopped) => return NotifyCallEnd::Stopped(stopped),
            ProcessCallEnd::ProcessReturn(returned) => returned,
        };
        match returned.ending {
            Ending::ProcessSignal(signal) => NotifyCallEnd::ProcessSignal(signal),
            Ending::ExitCode(exit_code) => NotifyCallEnd::NotifyExit(match exit_code.0 {
                0 => NotifyExit::Notified,
                _ => NotifyExit::FailedTool(FailedTool {
                    exit_code,
                    standard_error: returned.standard_error,
                }),
            }),
        }
    }
}
