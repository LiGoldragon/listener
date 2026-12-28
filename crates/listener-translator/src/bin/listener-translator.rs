//! The Listener's translator: text on one side, signal on the other, and what
//! the Nexus has it do in the world. It runs in the place, beside the Nexus.
use listener_emission::{Emission, Programs, Words};
use meta_signal_listener as meta;
use nexus::Unobserved;
use rustix::event::{PollFd, PollFlags, poll};
use signal::{Restorable, Signal, Signalizable};
use signal_listener as ordinary;
use std::{
    io::{self, ErrorKind, Read, Write},
    os::unix::net::UnixStream,
};
use translator::{Translating, Worded};
use translator_contract::{
    NEXUS, NEXUS_META, Serving, Socket, Speaking, TRANSLATOR, TRANSLATOR_META, TUNING,
};

/// Whether another answer can follow this one.
trait Continuing {
    fn goes_on(&self) -> bool;
}
impl Continuing for ordinary::Output {
    fn goes_on(&self) -> bool {
        matches!(self, Self::Subscribed(_) | Self::Level(_))
    }
}
impl Continuing for meta::Output {
    fn goes_on(&self) -> bool {
        matches!(self, Self::Subscribed(_))
    }
}

/// Waits until the Nexus has more to say, or the client has gone.
trait Waiting {
    fn stays_until(&self, nexus: &UnixStream) -> io::Result<bool>;
}
impl Waiting for UnixStream {
    /// A client that has only said all it had to say is still there: a hang-up is both ways.
    fn stays_until(&self, nexus: &UnixStream) -> io::Result<bool> {
        let mut ends = [
            PollFd::new(self, PollFlags::empty()),
            PollFd::new(nexus, PollFlags::IN),
        ];
        poll(&mut ends, None)?;
        Ok(ends[0].revents().is_empty())
    }
}

/// A client that has gone is not a failure.
trait Leaving {
    fn or_gone(self) -> Self;
}
impl Leaving for io::Result<()> {
    fn or_gone(self) -> Self {
        self.or_else(|error| match error.kind() {
            ErrorKind::BrokenPipe | ErrorKind::ConnectionReset => Ok(()),
            _ => Err(error),
        })
    }
}

/// Reads an input, a datom; says it to the Nexus; writes each answer, a datom,
/// and those of a stream on a line each.
trait Carrying {
    fn carry_all<I, O>(self, nexus: &Socket) -> io::Result<()>
    where
        I: Worded + Signalizable,
        O: Worded + Continuing,
        Signal<O>: Restorable<O>;
}
impl Carrying for UnixStream {
    fn carry_all<I, O>(mut self, nexus: &Socket) -> io::Result<()>
    where
        I: Worded + Signalizable,
        O: Worded + Continuing,
        Signal<O>: Restorable<O>,
    {
        let mut text = String::new();
        self.read_to_string(&mut text)?;
        let input = match I::read(&text) {
            Ok(input) => input,
            Err(error) => return self.write_all(error.word().as_bytes()),
        };
        let Ok(mut nexus) = UnixStream::connect(nexus.0) else {
            return self.write_all(Unobserved::Unsubmitted.word().as_bytes());
        };
        let mut answer = nexus.say(&input).and_then(|()| nexus.hear::<O>());
        if answer.is_err() {
            self.write_all(Unobserved::Unanswered.word().as_bytes())?;
        }
        while let Ok(output) = answer {
            self.write_all(output.word().as_bytes())?;
            if !output.goes_on() {
                break;
            }
            self.write_all(b"\n")?;
            if !self.stays_until(&nexus)? {
                break;
            }
            answer = nexus.hear();
        }
        Ok(())
    }
}

/// It does not start without its words.
fn main() -> io::Result<()> {
    Words::of_place()?;
    TUNING.serve(|stream| stream.tune::<Programs>().or_gone())?;
    TRANSLATOR_META.serve(|stream| {
        let carried = stream.carry_all::<meta::Input, meta::Output>(&NEXUS_META);
        carried.or_gone()
    })?;
    TRANSLATOR
        .serve(|stream| match stream.brings_signal()? {
            true => stream.emit::<Emission>(),
            false => stream
                .carry_all::<ordinary::Input, ordinary::Output>(&NEXUS)
                .or_gone(),
        })?
        .join()
        .map_err(|_| io::Error::other("translator"))
}
