//! What is done on the desktop: a text given to a program, a notice shown.
use crate::{CopyCall, NotifyCall, PasteCall, Programs, StorePath, Words, words::Said};
use listener_library::{
    CopyCallEnd, CopyExit, DesktopDeadline, FailedTool, PasteCallEnd, PasteExit, Seconds,
};
use std::error::Error;
use translator::Calling;
use translator_contract::{
    Ending, ExitCode, InputTaken, PROGRAMS, ProcessCallEnd, ProcessCallable, ProcessReturn,
    Resting, Timeout,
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
    type End = Result<(), Box<dyn Error>>;

    fn run(&self) -> Self::End {
        show(Words::of_place()?.said(&self.notice), self.desktop_deadline)
    }
}

pub(crate) fn truncated_store(store: &StorePath) -> Result<(), Box<dyn Error>> {
    let words = Words::of_place()?;
    let deadline = words.desktop_deadline;
    show(words.truncated_store(store), deadline)
}

fn show(said: Said, deadline: DesktopDeadline) -> Result<(), Box<dyn Error>> {
    let programs = PROGRAMS.read::<Programs>()?;
    let program = programs.notify.0.ok_or("no notify program is set")?;
    let words = [said.title.0, said.sentence.0];
    match program.call(&words, "", deadline.timeout()) {
        ProcessCallEnd::ProcessReturn(ProcessReturn {
            ending: Ending::ExitCode(ExitCode(0)),
            ..
        }) => Ok(()),
        end => Err(format!("{end:?}").into()),
    }
}
