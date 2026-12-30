//! The Listener's translator: text on one side, signal on the other, and what
//! the Nexus has it do in the world. It runs in the place, beside the Nexus.
use listener_emission::{Emission, Programs, Words};
use meta_signal_listener as meta;
use nexus::Unobserved;
use rustix::event::{PollFd, PollFlags, poll};
use signal::{Restorable, Signal, Signalizable};
use signal_listener as ordinary;
use std::io::{self, ErrorKind};
use translator::{Translating, Worded};
use translator_contract::{
    CLASSIC_STOCK_LIMITS, Connection, FirstAnswer, NEXUS, NEXUS_META, Serving, Socket, Speaking,
    TRANSLATOR, TRANSLATOR_META, TUNING,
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
    fn stays_until(&self, nexus: &Connection) -> io::Result<bool>;
}
impl Waiting for Connection {
    /// A client that has only said all it had to say is still there: a hang-up is both ways.
    fn stays_until(&self, nexus: &Connection) -> io::Result<bool> {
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
impl Carrying for Connection {
    fn carry_all<I, O>(self, nexus: &Socket) -> io::Result<()>
    where
        I: Worded + Signalizable,
        O: Worded + Continuing,
        Signal<O>: Restorable<O>,
    {
        let input = match self.read_request::<I>()? {
            Ok(input) => input,
            Err(error) => return self.write_text(&error.word()),
        };
        let Ok(mut nexus) = Connection::connect(nexus.0, FirstAnswer::Unbounded, self.limits())
        else {
            return self.write_text(&Unobserved::Unsubmitted.word());
        };
        let mut answer = nexus.say(&input).and_then(|()| nexus.hear::<O>());
        loop {
            let output = match answer {
                Ok(output) => output,
                Err(error) => {
                    self.write_text(&Unobserved::Unanswered.word())?;
                    return Err(error);
                }
            };
            if !output.goes_on() {
                return self.write_text(&output.word());
            }
            self.write_text(&format!("{}\n", output.word()))?;
            if !self.stays_until(&nexus)? {
                return Ok(());
            }
            answer = nexus.hear();
        }
    }
}

/// It does not start without its words.
fn main() -> io::Result<()> {
    Words::of_place()?;
    TUNING
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(|stream| stream.tune::<Programs>().or_gone())?;
    TRANSLATOR_META
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(|stream| {
            let carried = stream.carry_all::<meta::Input, meta::Output>(&NEXUS_META);
            carried.or_gone()
        })?;
    TRANSLATOR
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(|stream| match stream.brings_signal()? {
            true => stream.emit::<Emission>(),
            false => stream
                .carry_all::<ordinary::Input, ordinary::Output>(&NEXUS)
                .or_gone(),
        })?
        .join()
        .map_err(|_| io::Error::other("translator"))
}
