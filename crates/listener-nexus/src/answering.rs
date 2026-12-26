//! What is done with one connection to the Nexus: the owner is asked, and what
//! it answers is said, once or for as long as there is a change to say.
use crate::owner::Event;
use futures_util::StreamExt;
use meta_signal_listener as meta;
use signal::{Frame, Signalizable, Stream};
use signal_listener as ordinary;
use std::{io, os::unix::net::UnixStream};
use tokio::{
    runtime::Handle,
    sync::{mpsc, oneshot},
};
use translator_contract::Speaking;

#[derive(Clone)]
pub struct Asked {
    pub events: mpsc::UnboundedSender<Event>,
    pub runtime: Handle,
}

pub trait Answering {
    fn ordinary(&self, stream: UnixStream) -> io::Result<()>;
    fn meta(&self, stream: UnixStream) -> io::Result<()>;
}
impl Answering for Asked {
    fn ordinary(&self, mut stream: UnixStream) -> io::Result<()> {
        use ordinary::{Answer, Output};
        let input = stream.hear()?;
        match self.ask(|answer| Event::Ordinary(input, answer))? {
            Answer::Once(output) => stream.say(&output),
            Answer::Subscribed(jobs) => self.follow(stream, jobs, Output::Subscribed),
            Answer::Level(levels) => self.follow(stream, levels, Output::Level),
        }
    }

    fn meta(&self, mut stream: UnixStream) -> io::Result<()> {
        use meta::{Answer, Output};
        let input = stream.hear()?;
        match self.ask(|answer| Event::Meta(input, answer))? {
            Answer::Once(output) => stream.say(&output),
            Answer::Subscribed(settings) => self.follow(stream, settings, Output::Subscribed),
        }
    }
}

trait Asking {
    /// What the owner answers; an error when it has ended.
    fn ask<Answer>(
        &self,
        event: impl FnOnce(oneshot::Sender<Answer>) -> Event,
    ) -> io::Result<Answer>;
    /// Each frame said as it comes, until the client is gone.
    fn follow<State, Change, Output: Signalizable>(
        &self,
        stream: UnixStream,
        frames: Stream<State, Change>,
        said: fn(Frame<State, Change>) -> Output,
    ) -> io::Result<()>;
}
impl Asking for Asked {
    fn ask<Answer>(
        &self,
        event: impl FnOnce(oneshot::Sender<Answer>) -> Event,
    ) -> io::Result<Answer> {
        let (answer, wait) = oneshot::channel();
        self.events.send(event(answer)).map_err(io::Error::other)?;
        wait.blocking_recv().map_err(io::Error::other)
    }

    fn follow<State, Change, Output: Signalizable>(
        &self,
        mut stream: UnixStream,
        mut frames: Stream<State, Change>,
        said: fn(Frame<State, Change>) -> Output,
    ) -> io::Result<()> {
        while let Some(frame) = self.runtime.block_on(frames.next()) {
            stream.say(&said(frame))?;
        }
        Ok(())
    }
}
