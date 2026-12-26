//! One owner serializes the durable transitions and their live publication.
//! Hearing and desktop effects return to it as events; they hold no store lock.
use crate::{
    effects::{AudioEnd, Effects, HearingWork},
    journal::{ConfigurationChange, Journal, PublishingListener},
};
use listener_emission::{InterruptionCause, Notice};
use listener_library::{AudioLocation, Hearing, JobId, Level, Moment, Options, Ready, State};
use listener_memory::{
    ExecutingMemory, InspectingMemory, Memory, operations as memory,
    state::{Audio, Job},
};
use listener_recording::{
    AudioLocating, Capture, ControllingRecording, End, Refusal, RestoringAudio, StartingRecording,
    random_bytes,
};
use meta_signal_listener as meta;
use signal_listener as ordinary;
use std::{
    collections::HashMap,
    error::Error,
    fs, io,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::AbortHandle,
    time::timeout,
};

// A meta input can carry a whole Configuration; each event is moved once,
// through the owner's channel.
#[allow(clippy::large_enum_variant)]
pub enum Event {
    Ordinary(ordinary::Input, oneshot::Sender<ordinary::Answer>),
    Meta(meta::Input, oneshot::Sender<meta::Answer>),
    /// The kept audio of an unfinished job is whole again.
    Recovered(JobId),
    Heard(JobId, Hearing),
    Handed(JobId, ordinary::Handed),
    Started(JobId, BeginReply, Result<(), ordinary::Refused_Data>),
    CaptureEnded(JobId, End),
    Measured(Level),
    /// The store refused a write; it takes no other until it is opened again.
    Unstored(listener_memory::Error),
}

pub struct BeginReply {
    output: fn(ordinary::Beginning) -> ordinary::Output,
    answer: oneshot::Sender<ordinary::Answer>,
}
/// A recording that runs; dropping it stops the recorder.
struct CaptureTask {
    stop: Option<oneshot::Sender<()>>,
    whole: watch::Sender<bool>,
    hearing: Option<AbortHandle>,
}
pub struct Owner {
    memory: Memory,
    journal: Journal,
    events: mpsc::UnboundedSender<Event>,
    effects: Arc<Effects>,
    recordings: HashMap<JobId, CaptureTask>,
    /// Each Retranscribe waits here, by its job, until the job settles.
    retranscriptions: HashMap<JobId, oneshot::Sender<ordinary::Answer>>,
}

trait Committing {
    fn commit(&self, input: memory::Input) -> Result<memory::Output, listener_memory::Error>;
}
impl Committing for Owner {
    fn commit(&self, input: memory::Input) -> Result<memory::Output, listener_memory::Error> {
        let committed = match self.memory.execute(input.execution()?) {
            Err(listener_memory::Error::Storage(error)) => {
                let _ = self.events.send(Event::Unstored(error.into()));
                return Err(listener_memory::Error::Poisoned);
            }
            committed => committed?,
        };
        for change in committed.changes.job_change_vector {
            self.journal.job_changed(change);
        }
        if let Some(set) = committed.changes.set_option {
            let configuration = self.memory.inspect()?.configuration;
            self.journal
                .settings_changed(ConfigurationChange { configuration, set });
        }
        Ok(committed.output)
    }
}

trait Executing {
    fn execution(self) -> Result<memory::Execution, io::Error>;
}
impl Executing for memory::Input {
    fn execution(self) -> Result<memory::Execution, io::Error> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs();
        let moment = Moment(i64::try_from(seconds).map_err(io::Error::other)?);
        let job_id_option = if matches!(self, Self::Admit(_) | Self::Import(_)) {
            Some(JobId(format!(
                "{:032x}",
                u128::from_ne_bytes(random_bytes()?)
            )))
        } else {
            None
        };
        Ok(memory::Execution {
            input: self,
            moment,
            job_id_option,
        })
    }
}

pub trait Running {
    fn recover(
        memory: Memory,
        events: mpsc::UnboundedSender<Event>,
    ) -> Result<(Self, memory::Recovery), Box<dyn Error + Send + Sync>>
    where
        Self: Sized;
    /// Runs until the store cannot be written; that error ends the Nexus.
    async fn run(
        self,
        recovery: memory::Recovery,
        inbox: mpsc::UnboundedReceiver<Event>,
    ) -> Result<(), listener_memory::Error>;
}
impl Running for Owner {
    fn recover(
        memory: Memory,
        events: mpsc::UnboundedSender<Event>,
    ) -> Result<(Self, memory::Recovery), Box<dyn Error + Send + Sync>> {
        let memo = memory.execute(memory::Input::Recover.execution()?)?;
        let memory::Output::Recovered(recovery) = memo.output else {
            return Err(io::Error::from(io::ErrorKind::InvalidData).into());
        };
        let jobs = memory.execute(memory::Input::Pending.execution()?)?;
        let memory::Output::Standing(jobs) = jobs.output else {
            return Err(io::Error::from(io::ErrorKind::InvalidData).into());
        };
        let configuration = memory.inspect()?.configuration;
        let journal = Journal::start(jobs, configuration)
            .ok_or(io::Error::from(io::ErrorKind::InvalidInput))?;
        Ok((
            Self {
                memory,
                journal,
                events,
                effects: Arc::default(),
                recordings: HashMap::new(),
                retranscriptions: HashMap::new(),
            },
            recovery,
        ))
    }

    async fn run(
        mut self,
        recovery: memory::Recovery,
        mut inbox: mpsc::UnboundedReceiver<Event>,
    ) -> Result<(), listener_memory::Error> {
        for job_id in recovery.hear.0 {
            if let Some(location) = self.audio(&job_id) {
                let events = self.events.clone();
                tokio::task::spawn_blocking(move || {
                    location.recover_audio();
                    let _ = events.send(Event::Recovered(job_id));
                });
            }
        }
        self.deliver(recovery.next);

        while let Some(event) = inbox.recv().await {
            match event {
                Event::Ordinary(input, answer) => self.ordinary(input, answer),
                Event::Meta(input, answer) => {
                    let _ = answer.send(self.meta(input));
                }
                Event::Recovered(id) => self.heard(id),
                Event::Heard(job_id, hearing) => {
                    let exhausted = match &hearing {
                        Hearing::Exhausted(tries) => Some(tries.clone()),
                        Hearing::Transcript(_) => None,
                    };
                    self.next(self.commit(memory::Input::Record(memory::Record_Data {
                        job_id: job_id.clone(),
                        hearing,
                    })));
                    if let Some(tries) = exhausted {
                        self.retranscribed(
                            &job_id,
                            ordinary::Retranscription::Untranscribed(tries),
                        );
                    }
                }
                Event::Handed(job_id, handed) => {
                    self.next(self.commit(memory::Input::Finish(job_id.clone())));
                    self.retranscribed(&job_id, ordinary::Retranscription::Handed(handed));
                }
                Event::Started(id, reply, started) => match started {
                    Err(refusal) => {
                        self.recordings.remove(&id);
                        let _ = self.commit(memory::Input::AbortStart(id));
                        let refused = ordinary::Output::Refused(refusal);
                        let _ = reply.answer.send(ordinary::Answer::Once(refused));
                        self.next(self.commit(memory::Input::Advance));
                    }
                    // The press is answered as soon as capture is known to
                    // have begun: what follows adds nothing to its latency.
                    Ok(()) => {
                        let begun = (reply.output)(ordinary::Beginning::JobId(id.clone()));
                        let _ = reply.answer.send(ordinary::Answer::Once(begun));
                        self.heard(id);
                    }
                },
                Event::Measured(level) => self.journal.level_measured(level),
                Event::Unstored(error) => return Err(error),
                Event::CaptureEnded(id, end) => {
                    self.journal.level_measured(Level(0));
                    if let Some(capture) = self.recordings.remove(&id) {
                        let _ = self.commit(memory::Input::Interrupt(id));
                        capture.whole.send_replace(true);
                        self.interrupted(end);
                    }
                }
            }
        }
        Ok(())
    }
}

trait Dispatching {
    /// Begins to hear a job.
    fn heard(&mut self, id: JobId);
    fn prune(&self);
    fn next(&self, output: Result<memory::Output, listener_memory::Error>);
    fn job(&self, id: &JobId) -> Option<Job>;
    fn audio(&self, id: &JobId) -> Option<AudioLocation>;
    fn hear(&self, id: JobId, end: AudioEnd) -> Option<AbortHandle>;
    fn deliver(&self, next: memory::Next);
    fn interrupted(&self, end: End);
}

impl Dispatching for Owner {
    fn heard(&mut self, id: JobId) {
        let end = match self.recordings.get(&id) {
            Some(capture) => capture.whole.subscribe(),
            None => watch::channel(true).1,
        };
        let hearing = self.hear(id.clone(), AudioEnd(end));
        if let Some(capture) = self.recordings.get_mut(&id) {
            capture.hearing = hearing;
        }
        self.prune();
    }
    fn prune(&self) {
        if let Ok(memory::Output::Pruned(locations)) = self.commit(memory::Input::Prune) {
            let erased = locations
                .into_iter()
                .filter(|location| match fs::remove_file(location.audio_path()) {
                    Ok(()) => true,
                    Err(error) => error.kind() == io::ErrorKind::NotFound,
                })
                .collect();
            let _ = self.commit(memory::Input::Forget(erased));
        }
    }
    fn next(&self, output: Result<memory::Output, listener_memory::Error>) {
        if let Ok(memory::Output::Next(next)) = output {
            self.deliver(next);
        }
    }
    fn audio(&self, id: &JobId) -> Option<AudioLocation> {
        let job = self.job(id)?;
        match job.audio {
            Audio::Directory(directory) => Some(AudioLocation {
                directory,
                job_id: job.job_id,
            }),
            Audio::Erased => None,
        }
    }
    fn job(&self, id: &JobId) -> Option<Job> {
        self.memory
            .inspect()
            .ok()?
            .job_vector
            .into_iter()
            .find(|job| &job.job_id == id)
    }
    fn hear(&self, id: JobId, end: AudioEnd) -> Option<AbortHandle> {
        let location = self.audio(&id)?;
        let job = self.job(&id)?;
        // One cancelled meanwhile is not heard.
        if !matches!(job.state, State::Recording | State::Transcribing) {
            return None;
        }
        let configuration = self.journal.settings();
        let backends = (job.backend_name_vector.iter())
            .filter_map(|name| {
                (configuration.backend_vector.iter())
                    .find(|backend| &backend.backend_name == name)
                    .cloned()
            })
            .collect();
        let work = HearingWork {
            location,
            backends,
            configuration,
            end,
        };
        let effects = self.effects.clone();
        let events = self.events.clone();
        Some(
            tokio::spawn(async move {
                let hearing = effects.hear(work).await;
                let _ = events.send(Event::Heard(id, hearing));
            })
            .abort_handle(),
        )
    }
    fn deliver(&self, next: memory::Next) {
        if let memory::Next::Ready(ready) = next {
            let effects = self.effects.clone();
            let events = self.events.clone();
            let configuration = self.journal.settings();
            tokio::spawn(async move {
                let id = ready.job_id.clone();
                let handed = effects.hand(ready, configuration).await;
                let _ = events.send(Event::Handed(id, handed));
            });
        }
    }
    fn interrupted(&self, end: End) {
        let cause = match end {
            End::Stopped => return,
            End::MicrophoneLost => InterruptionCause::MicrophoneLost,
            End::Unwritable => InterruptionCause::Unwritable,
            End::Gap => InterruptionCause::Gap,
        };
        self.effects.notify(
            Notice::InterruptionCause(cause),
            self.journal.settings().desktop_deadline,
        );
    }
}

trait Answering {
    fn ordinary(&mut self, input: ordinary::Input, answer: oneshot::Sender<ordinary::Answer>);
    fn meta(&self, input: meta::Input) -> meta::Answer;
    fn begin(&mut self, options: Options, reply: BeginReply);
    fn end(&mut self) -> ordinary::Output;
    fn cancel(&mut self, answer: oneshot::Sender<ordinary::Answer>);
    fn recall(
        &self,
        request: memory::Input,
        output: fn(ordinary::Handed) -> ordinary::Output,
        answer: oneshot::Sender<ordinary::Answer>,
    );
    fn retranscribe(&mut self, id: JobId, answer: oneshot::Sender<ordinary::Answer>);
    fn retranscribed(&mut self, id: &JobId, retranscription: ordinary::Retranscription);
}
impl Answering for Owner {
    fn ordinary(&mut self, input: ordinary::Input, answer: oneshot::Sender<ordinary::Answer>) {
        use ordinary::{Answer, Input, Output, Refused_Data as Refusal};
        let said = match input {
            Input::Begin => {
                let options = Options {
                    delivery_option: None,
                    backend_name_vector_option: None,
                };
                let output = Output::Begun;
                return self.begin(options, BeginReply { output, answer });
            }
            Input::BeginCustom(options) => {
                let output = Output::CustomBegun;
                return self.begin(options, BeginReply { output, answer });
            }
            Input::Cancel => return self.cancel(answer),
            Input::Recall => {
                return self.recall(memory::Input::Last, Output::Recalled, answer);
            }
            Input::RecallJob(id) => {
                return self.recall(memory::Input::Find(id), Output::JobRecalled, answer);
            }
            Input::Retranscribe(id) => return self.retranscribe(id, answer),
            Input::End => Answer::Once(self.end()),
            Input::Jobs => Answer::Once(Output::JobsListed(self.journal.jobs())),
            Input::History => Answer::Once(match self.commit(memory::Input::Recollect) {
                Ok(memory::Output::Recollected(history)) => Output::HistoryListed(history),
                _ => Output::Refused(Refusal::Unwritable),
            }),
            Input::Subscribe => Answer::Subscribed(self.journal.job_subscription()),
            Input::Levels => Answer::Level(self.journal.level_subscription()),
        };
        let _ = answer.send(said);
    }
    fn end(&mut self) -> ordinary::Output {
        use ordinary::{Ending, Output, Refused_Data as Refusal};
        match self.commit(memory::Input::Seal) {
            Ok(memory::Output::Sealing(memory::Sealing::JobId(id))) => {
                if let Some(capture) = self.recordings.get_mut(&id) {
                    capture.stop.take();
                }
                Output::Ended(Ending::JobId(id))
            }
            Ok(memory::Output::Sealing(memory::Sealing::Idle)) => Output::Ended(Ending::Unchanged),
            _ => Output::Refused(Refusal::Unwritable),
        }
    }
    fn cancel(&mut self, answer: oneshot::Sender<ordinary::Answer>) {
        use ordinary::{Answer, Output, Refused_Data as Refusal};
        let refusal = match self.commit(memory::Input::Drop) {
            Ok(memory::Output::Dropping(memory::Dropping::JobId(id))) => {
                if let Some(hearing) =
                    (self.recordings.remove(&id)).and_then(|capture| capture.hearing)
                {
                    hearing.abort();
                }
                let _ = answer.send(Answer::Once(Output::Cancelled(id)));
                return self.next(self.commit(memory::Input::Advance));
            }
            Ok(memory::Output::Dropping(memory::Dropping::NothingRecording)) => {
                Refusal::NothingRecording
            }
            _ => Refusal::Unwritable,
        };
        let _ = answer.send(Answer::Once(Output::Refused(refusal)));
    }
    fn meta(&self, input: meta::Input) -> meta::Answer {
        use meta::{Answer, Input, Output, Refused_Data as Refusal};
        Answer::Once(match input {
            Input::Configure(set) => match self.commit(memory::Input::Apply(set)) {
                Ok(memory::Output::Applying(memory::Applying::Set(set))) => Output::Configured(set),
                Ok(memory::Output::Applying(memory::Applying::UnknownBackend(name))) => {
                    Output::Refused(Refusal::UnknownBackend(name))
                }
                Ok(memory::Output::Applying(memory::Applying::InvalidValue)) => {
                    Output::Refused(Refusal::InvalidValue)
                }
                _ => Output::Refused(Refusal::Unwritable),
            },
            Input::Configuration => Output::Configuration(self.journal.settings()),
            Input::Remember(remember) => {
                match self.commit(memory::Input::Import(memory::Import_Data {
                    moment: remember.moment,
                    text: remember.text,
                })) {
                    Ok(memory::Output::Imported(id)) => Output::Remembered(id),
                    _ => Output::Refused(Refusal::Unwritable),
                }
            }
            Input::Subscribe => return Answer::Subscribed(self.journal.settings_subscription()),
        })
    }
    fn recall(
        &self,
        request: memory::Input,
        output: fn(ordinary::Handed) -> ordinary::Output,
        answer: oneshot::Sender<ordinary::Answer>,
    ) {
        use ordinary::{Answer, Output, Refused_Data as Refusal};
        let ready: Result<Ready, _> = match self.commit(request) {
            Ok(
                memory::Output::Lasting(memory::Lasting::Ready(ready))
                | memory::Output::Finding(memory::Finding::Ready(ready)),
            ) => Ok(ready),
            Ok(memory::Output::Finding(memory::Finding::NoSuchJob(id))) => {
                Err(Refusal::NoSuchJob(id))
            }
            Ok(
                memory::Output::Lasting(memory::Lasting::NothingKept)
                | memory::Output::Finding(memory::Finding::NothingKept),
            ) => Err(Refusal::NothingKept),
            _ => Err(Refusal::Unwritable),
        };
        match ready {
            Ok(ready) => {
                let effects = self.effects.clone();
                let configuration = self.journal.settings();
                tokio::spawn(async move {
                    let handed = effects.hand(ready, configuration).await;
                    let _ = answer.send(Answer::Once(output(handed)));
                });
            }
            Err(refusal) => {
                let _ = answer.send(Answer::Once(Output::Refused(refusal)));
            }
        }
    }
    /// A requeued job is heard again from its kept audio. Its caller is
    /// answered when the job settles: Exhausted, or handed by the job's
    /// delivery, which Requeue took from the retranscription delivery.
    fn retranscribe(&mut self, id: JobId, answer: oneshot::Sender<ordinary::Answer>) {
        use ordinary::{Answer, Output, Refused_Data as Refusal};
        let refusal = match self.commit(memory::Input::Requeue(id)) {
            Ok(memory::Output::Requeueing(memory::Requeueing::JobId(id))) => {
                self.retranscriptions.insert(id.clone(), answer);
                self.hear(id, AudioEnd(watch::channel(true).1));
                return;
            }
            Ok(memory::Output::Requeueing(memory::Requeueing::NoSuchJob(id))) => {
                Refusal::NoSuchJob(id)
            }
            Ok(memory::Output::Requeueing(memory::Requeueing::NoAudio(id))) => Refusal::NoAudio(id),
            Ok(memory::Output::Requeueing(memory::Requeueing::JobState(job))) => {
                Refusal::JobState(job)
            }
            Ok(memory::Output::Requeueing(memory::Requeueing::NoBackend)) => Refusal::NoBackend,
            _ => Refusal::Unwritable,
        };
        let _ = answer.send(Answer::Once(Output::Refused(refusal)));
    }
    fn retranscribed(&mut self, id: &JobId, retranscription: ordinary::Retranscription) {
        if let Some(answer) = self.retranscriptions.remove(id) {
            let settled = ordinary::Output::Retranscribed(retranscription);
            let _ = answer.send(ordinary::Answer::Once(settled));
        }
    }
    fn begin(&mut self, options: Options, reply: BeginReply) {
        use ordinary::{Beginning, Output, Refused_Data};
        let response = match self.commit(memory::Input::Admit(options)) {
            Ok(memory::Output::Admitting(memory::Admitting::Fresh(fresh))) => {
                let id = fresh.audio_location.job_id.clone();
                let (stop, stopping) = oneshot::channel();
                let (whole, _) = watch::channel(false);
                self.recordings.insert(
                    id.clone(),
                    CaptureTask {
                        stop: Some(stop),
                        whole,
                        hearing: None,
                    },
                );
                let request = Capture {
                    audio_location: fresh.audio_location,
                    kilobits: fresh.kilobits,
                    source: fresh.source,
                    recording_settings: fresh.recording_settings,
                };
                // The configuration is validated before it enters the Matrix.
                let deadline = Duration::from_secs(fresh.start_deadline.0.0 as u64);
                let events = self.events.clone();
                tokio::spawn(async move {
                    let begun = match timeout(deadline, request.begin()).await {
                        Ok(Ok(recording)) => Ok(recording),
                        Ok(Err(Refusal::NoMicrophone)) => Err(Refused_Data::NoMicrophone),
                        Ok(Err(Refusal::Unwritable)) => Err(Refused_Data::Unwritable),
                        Err(_) => Err(Refused_Data::StartDeadline(fresh.start_deadline)),
                    };
                    match begun {
                        Ok(mut recording) => {
                            if events
                                .send(Event::Started(id.clone(), reply, Ok(())))
                                .is_err()
                            {
                                return;
                            }
                            let mut stopping = stopping;
                            let mut ending = recording.ending();
                            // Each level the recorder measures is published
                            // while the capture runs.
                            let ended = loop {
                                tokio::select! {
                                    _ = &mut stopping => break None,
                                    end = ending.wait_for(Option::is_some) => {
                                        break Some(end.ok().and_then(|end| *end)
                                            .unwrap_or(End::Unwritable));
                                    }
                                    level = recording.level() => {
                                        let _ = events.send(Event::Measured(level));
                                    }
                                }
                            };
                            let end = match ended {
                                Some(end) => end,
                                None => recording.stop().await,
                            };
                            let _ = events.send(Event::CaptureEnded(id, end));
                        }
                        Err(reason) => {
                            let _ = events.send(Event::Started(id, reply, Err(reason)));
                        }
                    }
                });
                return;
            }
            Ok(memory::Output::Admitting(memory::Admitting::Running)) => {
                (reply.output)(Beginning::Unchanged)
            }
            Ok(memory::Output::Admitting(memory::Admitting::NoBackend)) => {
                Output::Refused(Refused_Data::NoBackend)
            }
            Ok(memory::Output::Admitting(memory::Admitting::UnknownBackend(name))) => {
                Output::Refused(Refused_Data::UnknownBackend(name))
            }
            _ => Output::Refused(Refused_Data::Unwritable),
        };
        let _ = reply.answer.send(ordinary::Answer::Once(response));
    }
}
