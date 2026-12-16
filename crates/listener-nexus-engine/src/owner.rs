//! One owner serializes the durable transitions and their live publication.
//! Hearing and desktop effects return to it as events; they hold no store lock.
use crate::{
    Refusing,
    effects::{
        AudioEnd, Effects, HandingText, HandingWork, HearingJob, HearingWork, Notifying, duration,
    },
    journal::{ConfigurationChange, Journal, PublishingListener},
};
use listener_emission::{InterruptionCause, Notice, RecordingInterrupted_Data};
use listener_library::{
    AudioLocation, Handing, Hearing, JobId, Level, LiveFormat, LiveLocation, Moment, Options,
    Ready, Text,
};
use listener_memory::{
    ExecutingMemory, InspectingMemory, Memory, operations as memory, state::Audio,
};
use listener_place::{AudioLocating, ListingLive, StartFailure, random_bytes};
use listener_recording::{
    Capture, ControllingRecording, End, EraseLive, ErasingLive, Refusal, RemovingLiveStreams,
    RestoringAudio, StartingRecording,
};
use meta_signal_listener as meta;
use nexus::Capacity;
use signal_listener as ordinary;
use std::{
    collections::HashMap,
    fs, io,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::AbortHandle,
    time::timeout,
};

// A meta input can carry a whole Wording or Configuration; each event is
// moved once, through the owner's channel.
#[allow(clippy::large_enum_variant)]
pub enum Event {
    Ordinary(ordinary::Input, oneshot::Sender<Reply>),
    Meta(meta::Input, oneshot::Sender<MetaReply>),
    Replied(Deferred),
    Heard(JobId, Hearing),
    Handed(JobId, Text, Handing),
    Started(JobId, BeginReply, Result<(), Refusal>),
    CaptureEnded(JobId, End),
    BeginHearing(JobId),
    Measured(Level),
}

pub enum Deferred {
    Nothing,
    Prune,
    BeginHearing(JobId),
    Advance,
}

pub struct Reply {
    pub answer: ordinary::Answer,
    pub after: Deferred,
}
pub struct MetaReply {
    pub answer: meta::Answer,
    pub after: Deferred,
}
impl From<ordinary::Output> for Reply {
    fn from(output: ordinary::Output) -> Self {
        Self {
            answer: ordinary::Answer::Once(output),
            after: Deferred::Nothing,
        }
    }
}
impl From<meta::Output> for MetaReply {
    fn from(output: meta::Output) -> Self {
        Self {
            answer: meta::Answer::Once(output),
            after: Deferred::Nothing,
        }
    }
}
pub struct BeginReply {
    output: fn(ordinary::Beginning) -> ordinary::Output,
    answer: oneshot::Sender<Reply>,
}
enum Purpose {
    Transcribe,
    Cancelled,
}
struct CaptureTask {
    stop: Option<oneshot::Sender<()>>,
    whole: watch::Sender<bool>,
    hearing: Option<AbortHandle>,
    /// The recording began, but the durable work needed to start its hearing
    /// could not be prepared. It becomes Failed once its audio is whole.
    hearing_unprepared: bool,
    purpose: Purpose,
    live: Option<LiveLocation>,
}
impl CaptureTask {
    fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}
pub struct Owner {
    memory: Memory,
    journal: Journal,
    events: mpsc::UnboundedSender<Event>,
    effects: Arc<Effects>,
    recordings: HashMap<JobId, CaptureTask>,
    /// Each Retranscribe waits here, by its job, until the job settles.
    retranscriptions: HashMap<JobId, oneshot::Sender<Reply>>,
}

trait Committing {
    fn commit(&self, input: memory::Input) -> Result<memory::Output, listener_memory::Error>;
}
impl Committing for Owner {
    fn commit(&self, input: memory::Input) -> Result<memory::Output, listener_memory::Error> {
        let committed = self.memory.execute(input.execution()?)?;
        for change in committed.changes.job_change_vector {
            self.journal.job_changed(change);
        }
        if let Some(set) = committed.changes.set_option {
            let configuration = self.memory.inspect()?.configuration;
            // The next notice is said in the words now kept.
            self.effects
                .wording
                .send_replace(configuration.wording.clone());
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
        capacity: Capacity,
        events: mpsc::UnboundedSender<Event>,
        effects: Effects,
    ) -> Result<(Self, memory::Recovery), StartFailure>
    where
        Self: Sized;
    async fn run(self, recovery: memory::Recovery, inbox: mpsc::UnboundedReceiver<Event>);
}
impl Running for Owner {
    fn recover(
        memory: Memory,
        capacity: Capacity,
        events: mpsc::UnboundedSender<Event>,
        effects: Effects,
    ) -> Result<(Self, memory::Recovery), StartFailure> {
        let memo = memory
            .execute(memory::Input::Recover.execution()?)
            .map_err(Refusing::refused)?;
        let memory::Output::Recovered(recovery) = memo.output else {
            return Err(io::Error::from(io::ErrorKind::InvalidData).into());
        };
        let jobs = memory
            .execute(memory::Input::Pending.execution()?)
            .map_err(Refusing::refused)?;
        let memory::Output::Standing(jobs) = jobs.output else {
            return Err(io::Error::from(io::ErrorKind::InvalidData).into());
        };
        let configuration = memory.inspect().map_err(Refusing::refused)?.configuration;
        // A capacity the publisher refuses is a startup it cannot use.
        let journal =
            Journal::start(jobs, configuration, capacity).ok_or(StartFailure::StartupUnreadable)?;
        Ok((
            Self {
                memory,
                journal,
                events,
                effects: Arc::new(effects),
                recordings: HashMap::new(),
                retranscriptions: HashMap::new(),
            },
            recovery,
        ))
    }

    async fn run(mut self, recovery: memory::Recovery, mut inbox: mpsc::UnboundedReceiver<Event>) {
        // Recover has retired every old recorder. Memory remembers the private
        // directory per job even if configuration changed before the crash.
        if let Ok(record) = self.memory.inspect() {
            let mut abandoned = record
                .configuration
                .live_directory
                .live_locations()
                .unwrap_or_default();
            abandoned.extend(
                record
                    .job_vector
                    .into_iter()
                    .filter_map(|job| job.live_location_option),
            );
            let mut seen = std::collections::HashSet::new();
            abandoned.retain(|location| seen.insert(location.clone()));
            for erased in EraseLive(abandoned).remove() {
                let _ = self.commit(memory::Input::ForgetLive(erased.job_id));
            }
        }
        for job_id in recovery.hear.0 {
            if let Some(location) = self.audio(&job_id) {
                let (completed, end) = watch::channel(false);
                tokio::task::spawn_blocking(move || {
                    location.recover_audio();
                    completed.send_replace(true);
                });
                if self.hear(job_id.clone(), None, AudioEnd(end)).is_err() {
                    self.exhaust_unprepared(job_id);
                }
            } else {
                self.exhaust_unprepared(job_id);
            }
        }
        self.deliver(recovery.next);

        while let Some(event) = inbox.recv().await {
            match event {
                Event::Ordinary(input, answer) => {
                    use ordinary::{Input, Output};
                    match input {
                        Input::Begin => self.begin(
                            Options {
                                delivery_option: None,
                                backend_name_vector_option: None,
                            },
                            BeginReply {
                                output: Output::Begun,
                                answer,
                            },
                        ),
                        Input::BeginCustom(options) => self.begin(
                            options,
                            BeginReply {
                                output: Output::CustomBegun,
                                answer,
                            },
                        ),
                        Input::Recall | Input::RecallJob(_) => self.recall(input, answer),
                        Input::Retranscribe(id) => self.retranscribe(id, answer),
                        _ => {
                            let response = self.ordinary(input);
                            self.reply(answer, response);
                        }
                    }
                }
                Event::Meta(input, answer) => {
                    let response = self.meta(input);
                    if let Err(unsent) = answer.send(response) {
                        self.after(unsent.after);
                    }
                }
                Event::Replied(after) => self.after(after),
                Event::BeginHearing(id) => {
                    let work = self.recordings.get(&id).and_then(|capture| {
                        matches!(capture.purpose, Purpose::Transcribe)
                            .then(|| (capture.live.clone(), AudioEnd(capture.whole.subscribe())))
                    });
                    if let Some((live, end)) = work {
                        match self.hear(id.clone(), live, end) {
                            Ok(task) => {
                                if let Some(capture) = self.recordings.get_mut(&id) {
                                    capture.hearing = Some(task);
                                }
                            }
                            Err(()) => {
                                if let Some(capture) = self.recordings.get_mut(&id) {
                                    capture.hearing_unprepared = true;
                                }
                            }
                        }
                    }
                    self.after(Deferred::Prune);
                }
                Event::Heard(job_id, hearing) => {
                    if let Ok(record) = self.memory.inspect()
                        && let Some(live) = record
                            .job_vector
                            .iter()
                            .find(|job| job.job_id == job_id)
                            .and_then(|job| job.live_location_option.as_ref())
                    {
                        self.erase_live(live);
                    }
                    let exhausted = match &hearing {
                        Hearing::Exhausted(tries) => Some(tries.clone()),
                        Hearing::Heard(_) => None,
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
                Event::Handed(job_id, text, handing) => {
                    self.next(self.commit(memory::Input::Finish(memory::Finish_Data {
                        job_id: job_id.clone(),
                        handing: handing.clone(),
                    })));
                    self.retranscribed(
                        &job_id,
                        ordinary::Retranscription::Transcribed(ordinary::Transcribed_Data {
                            text,
                            handing,
                        }),
                    );
                }
                Event::Started(id, reply, started) => match started {
                    Err(reason) => {
                        self.recordings.remove(&id);
                        let _ = self.commit(memory::Input::AbortStart(id));
                        let refusal = match reason {
                            Refusal::NoMicrophone => ordinary::Refused_Data::NoMicrophone,
                            Refusal::Unwritable => ordinary::Refused_Data::Unwritable,
                        };
                        self.reply(
                            reply.answer,
                            Reply {
                                answer: ordinary::Answer::Once(ordinary::Output::Refused(refusal)),
                                after: Deferred::Advance,
                            },
                        );
                    }
                    Ok(()) => {
                        // The press is answered as soon as capture is known to
                        // have begun. Preparing the independent hearing walk
                        // must not add Matrix reads or writes to that latency.
                        self.reply(
                            reply.answer,
                            Reply {
                                answer: ordinary::Answer::Once((reply.output)(
                                    ordinary::Beginning::Began(id.clone()),
                                )),
                                after: Deferred::BeginHearing(id),
                            },
                        );
                    }
                },
                Event::Measured(level) => self.journal.level_measured(level),
                Event::CaptureEnded(id, end) => {
                    if let Some(capture) = self.recordings.remove(&id) {
                        capture.whole.send_replace(true);
                        match capture.purpose {
                            Purpose::Transcribe => {
                                let _ = self.commit(memory::Input::Interrupt(id.clone()));
                                let unprepared = capture.hearing_unprepared
                                    || (capture.hearing.is_none()
                                        && self
                                            .hear(
                                                id.clone(),
                                                capture.live.clone(),
                                                AudioEnd(capture.whole.subscribe()),
                                            )
                                            .is_err());
                                if unprepared {
                                    if let Some(live) = &capture.live {
                                        self.erase_live(live);
                                    }
                                    self.exhaust_unprepared(id.clone());
                                }
                                self.interrupted(id, end);
                            }
                            Purpose::Cancelled => {
                                if let Some(live) = capture.live {
                                    self.erase_live(&live);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

trait Dispatching {
    fn after(&self, action: Deferred);
    fn next(&self, output: Result<memory::Output, listener_memory::Error>);
    fn audio(&self, id: &JobId) -> Option<AudioLocation>;
    fn hear(&self, id: JobId, live: Option<LiveLocation>, end: AudioEnd)
    -> Result<AbortHandle, ()>;
    fn exhaust_unprepared(&self, id: JobId);
    fn erase_live(&self, live: &LiveLocation);
    fn reply(&self, answer: oneshot::Sender<Reply>, reply: Reply);
    fn deliver(&self, next: memory::Next);
    fn hand_work(&self, ready: Ready) -> HandingWork;
    fn interrupted(&self, id: JobId, end: End);
}

impl Dispatching for Owner {
    fn after(&self, action: Deferred) {
        match action {
            Deferred::Nothing => {}
            Deferred::Advance => self.next(self.commit(memory::Input::Advance)),
            Deferred::BeginHearing(job_id) => {
                let _ = self.events.send(Event::BeginHearing(job_id));
            }
            Deferred::Prune => {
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
        }
    }
    fn next(&self, output: Result<memory::Output, listener_memory::Error>) {
        if let Ok(memory::Output::Next(next)) = output {
            self.deliver(next);
        }
    }
    fn audio(&self, id: &JobId) -> Option<AudioLocation> {
        let record = self.memory.inspect().ok()?;
        record
            .job_vector
            .into_iter()
            .find_map(|job| match job.audio {
                Audio::Kept(directory) if &job.job_id == id => Some(AudioLocation {
                    directory,
                    job_id: id.clone(),
                }),
                _ => None,
            })
    }
    fn reply(&self, answer: oneshot::Sender<Reply>, reply: Reply) {
        if let Err(unsent) = answer.send(reply) {
            self.after(unsent.after);
        }
    }
    fn erase_live(&self, live: &LiveLocation) {
        if live.erase().is_ok() {
            let _ = self.commit(memory::Input::ForgetLive(live.job_id.clone()));
        }
    }
    fn hear(
        &self,
        id: JobId,
        live: Option<LiveLocation>,
        end: AudioEnd,
    ) -> Result<AbortHandle, ()> {
        let Ok(memory::Output::Trial(mut trial)) = self.commit(memory::Input::Tries(id.clone()))
        else {
            return Err(());
        };
        // Only a fresh recording has a live writer. Even stale artifacts from
        // an interrupted cleanup never become the input of Retranscribe.
        trial.live_location_option = live;
        let record = self.memory.inspect().map_err(|_| ())?;
        let job = record
            .job_vector
            .iter()
            .find(|job| job.job_id == id)
            .ok_or(())?;
        let location = match &job.audio {
            Audio::Kept(directory) => AudioLocation {
                directory: directory.clone(),
                job_id: id.clone(),
            },
            Audio::Erased => return Err(()),
        };
        let format = LiveFormat {
            sample_rate: job.recording_settings.sample_rate,
            channels: job.recording_settings.channels.clone(),
        };
        let setting = record.configuration;
        let work = HearingWork {
            program: setting.secret_program.0,
            desktop_deadline: setting.desktop_deadline,
            location,
            trial,
            end,
            format,
        };
        let effects = self.effects.clone();
        let events = self.events.clone();
        Ok(tokio::spawn(async move {
            let hearing = effects.hear(work).await;
            let _ = events.send(Event::Heard(id, hearing));
        })
        .abort_handle())
    }
    fn exhaust_unprepared(&self, id: JobId) {
        if let Ok(memory::Output::Next(next)) =
            self.commit(memory::Input::Record(memory::Record_Data {
                job_id: id.clone(),
                hearing: Hearing::Exhausted(Vec::new()),
            }))
        {
            self.deliver(next);
            let effects = self.effects.clone();
            let deadline = self.journal.settings().desktop_deadline;
            tokio::spawn(async move {
                effects.notify(Notice::Exhausted(id), deadline).await;
            });
        }
    }
    fn deliver(&self, next: memory::Next) {
        if let memory::Next::Deliverable(ready) = next {
            let id = ready.job_id.clone();
            let text = ready.text.clone();
            let work = self.hand_work(ready);
            let effects = self.effects.clone();
            let events = self.events.clone();
            tokio::spawn(async move {
                let result = effects.hand(work).await;
                let _ = events.send(Event::Handed(id, text, result));
            });
        }
    }
    fn hand_work(&self, ready: Ready) -> HandingWork {
        let setting = self.journal.settings();
        HandingWork {
            ready,
            deadline: setting.desktop_deadline,
            paste_program: setting.paste_program.0,
            copy_program: setting.copy_program.0,
        }
    }

    fn interrupted(&self, id: JobId, end: End) {
        let interruption_cause = match end {
            End::Stopped => return,
            End::MicrophoneLost => InterruptionCause::MicrophoneLost,
            End::Unwritable => InterruptionCause::Unwritable,
            End::Gap => InterruptionCause::Gap,
        };
        let effects = self.effects.clone();
        let deadline = self.journal.settings().desktop_deadline;
        tokio::spawn(async move {
            effects
                .notify(
                    Notice::RecordingInterrupted(RecordingInterrupted_Data {
                        job_id: id,
                        interruption_cause,
                    }),
                    deadline,
                )
                .await;
        });
    }
}

trait Answering {
    fn ordinary(&mut self, input: ordinary::Input) -> Reply;
    fn meta(&self, input: meta::Input) -> MetaReply;
    fn recall(&self, input: ordinary::Input, answer: oneshot::Sender<Reply>);
    fn retranscribe(&mut self, id: JobId, answer: oneshot::Sender<Reply>);
    fn retranscribed(&mut self, id: &JobId, retranscription: ordinary::Retranscription);
    fn begin(&mut self, options: Options, reply: BeginReply);
}
impl Answering for Owner {
    fn ordinary(&mut self, input: ordinary::Input) -> Reply {
        use ordinary::{Input, Output, Refused_Data as Refusal};
        match input {
            Input::Begin | Input::BeginCustom(_) => unreachable!(),
            Input::End => match self.commit(memory::Input::Seal) {
                Ok(memory::Output::Sealing(memory::Sealing::Running(id))) => {
                    if let Some(task) = self.recordings.get_mut(&id) {
                        task.stop();
                    }
                    Output::Ended(ordinary::Ending::Ended(id)).into()
                }
                Ok(memory::Output::Sealing(memory::Sealing::Idle)) => {
                    Output::Ended(ordinary::Ending::Unchanged).into()
                }
                _ => Output::Refused(Refusal::Unwritable).into(),
            },
            Input::Cancel => {
                match self.commit(memory::Input::Drop) {
                    Ok(memory::Output::Dropping(memory::Dropping::Dropped(id))) => {
                        if let Some(capture) = self.recordings.get_mut(&id) {
                            capture.purpose = Purpose::Cancelled;
                            if let Some(task) = capture.hearing.take() {
                                task.abort();
                            }
                            capture.stop();
                            // The writer can still be closing. CaptureEnded completes cleanup.
                            if let Some(live) = &capture.live {
                                let _ = live.erase();
                            }
                        }
                        Reply {
                            answer: ordinary::Answer::Once(Output::Cancelled(id)),
                            after: Deferred::Advance,
                        }
                    }
                    Ok(memory::Output::Dropping(memory::Dropping::NothingRecording)) => {
                        Output::Refused(Refusal::NothingRecording).into()
                    }
                    _ => Output::Refused(Refusal::Unwritable).into(),
                }
            }
            Input::Jobs => Output::JobsListed(self.journal.jobs()).into(),
            Input::History => match self.commit(memory::Input::Recollect) {
                Ok(memory::Output::Recollected(history)) => Output::HistoryListed(history).into(),
                _ => Output::Refused(Refusal::Unwritable).into(),
            },
            Input::Subscribe => Reply {
                answer: ordinary::Answer::Subscribed(self.journal.job_subscription()),
                after: Deferred::Nothing,
            },
            Input::Levels => Reply {
                answer: ordinary::Answer::Level(self.journal.level_subscription()),
                after: Deferred::Nothing,
            },
            Input::Recall | Input::RecallJob(_) | Input::Retranscribe(_) => unreachable!(),
        }
    }
    fn meta(&self, input: meta::Input) -> MetaReply {
        use meta::{Input, Output, Refused_Data as Refusal};
        match input {
            Input::Configure(set) => match self.commit(memory::Input::Apply(set)) {
                Ok(memory::Output::Applying(memory::Applying::Applied(set))) => {
                    let after = if matches!(set, meta::Set::Sequence(_)) {
                        Deferred::Advance
                    } else {
                        Deferred::Nothing
                    };
                    MetaReply {
                        answer: meta::Answer::Once(Output::Configured(set)),
                        after,
                    }
                }
                Ok(memory::Output::Applying(memory::Applying::UnknownBackend(name))) => {
                    Output::Refused(Refusal::UnknownBackend(name)).into()
                }
                _ => Output::Refused(Refusal::InvalidValue).into(),
            },
            Input::Configuration => Output::Configuration(self.journal.settings()).into(),
            Input::Remember(remember) => {
                match self.commit(memory::Input::Import(memory::Import_Data {
                    moment: remember.moment,
                    text: remember.text,
                })) {
                    Ok(memory::Output::Imported(id)) => Output::Remembered(id).into(),
                    _ => Output::Refused(Refusal::InvalidValue).into(),
                }
            }
            Input::Subscribe => MetaReply {
                answer: meta::Answer::Subscribed(self.journal.settings_subscription()),
                after: Deferred::Nothing,
            },
        }
    }
    fn recall(&self, input: ordinary::Input, answer: oneshot::Sender<Reply>) {
        use ordinary::{Input, Output, Refused_Data as Refusal};
        let (request, output): (_, fn(_) -> _) = match input {
            Input::Recall => (memory::Input::Last, Output::Recalled),
            Input::RecallJob(id) => (memory::Input::Find(id), Output::JobRecalled),
            _ => unreachable!(),
        };
        let ready = match self.commit(request) {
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
                let text = ready.text.clone();
                let work = self.hand_work(ready);
                let effects = self.effects.clone();
                tokio::spawn(async move {
                    effects.hand(work).await;
                    let _ = answer.send(output(text).into());
                });
            }
            Err(refusal) => {
                let _ = answer.send(Output::Refused(refusal).into());
            }
        }
    }
    /// A requeued job is heard again from its kept audio. Its caller is
    /// answered when the job settles: Exhausted, or handed by the job's
    /// delivery, which Requeue took from the retranscription delivery.
    fn retranscribe(&mut self, id: JobId, answer: oneshot::Sender<Reply>) {
        use ordinary::{Output, Refused_Data as Refusal};
        let refusal = match self.commit(memory::Input::Requeue(id)) {
            Ok(memory::Output::Requeueing(memory::Requeueing::Requeued(id))) => {
                self.retranscriptions.insert(id.clone(), answer);
                let whole = watch::channel(true).1;
                if self.hear(id.clone(), None, AudioEnd(whole)).is_err() {
                    self.exhaust_unprepared(id.clone());
                    self.retranscribed(&id, ordinary::Retranscription::Untranscribed(Vec::new()));
                }
                return;
            }
            Ok(memory::Output::Requeueing(memory::Requeueing::NoSuchJob(id))) => {
                Refusal::NoSuchJob(id)
            }
            Ok(memory::Output::Requeueing(memory::Requeueing::NoAudio(id))) => Refusal::NoAudio(id),
            Ok(memory::Output::Requeueing(memory::Requeueing::InProgress(job))) => {
                Refusal::InProgress(job)
            }
            _ => Refusal::Unwritable,
        };
        self.reply(answer, Output::Refused(refusal).into());
    }
    fn retranscribed(&mut self, id: &JobId, retranscription: ordinary::Retranscription) {
        if let Some(answer) = self.retranscriptions.remove(id) {
            self.reply(
                answer,
                ordinary::Output::Retranscribed(retranscription).into(),
            );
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
                        hearing_unprepared: false,
                        purpose: Purpose::Transcribe,
                        live: fresh.live_location_option.clone(),
                    },
                );
                let request = Capture {
                    audio_location: fresh.audio_location,
                    live_location_option: fresh.live_location_option,
                    kilobits: fresh.kilobits,
                    source: fresh.source,
                    recording_settings: fresh.recording_settings,
                };
                let deadline = duration(self.journal.settings().start_deadline.0);
                let events = self.events.clone();
                tokio::spawn(async move {
                    match timeout(deadline, request.begin())
                        .await
                        .unwrap_or(Err(Refusal::NoMicrophone))
                    {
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
                (reply.output)(Beginning::Unchanged).into()
            }
            Ok(memory::Output::Admitting(memory::Admitting::NoBackend)) => {
                Output::Refused(Refused_Data::NoBackend).into()
            }
            Ok(memory::Output::Admitting(memory::Admitting::UnknownBackend(name))) => {
                Output::Refused(Refused_Data::UnknownBackend(name)).into()
            }
            _ => Output::Refused(Refused_Data::Unwritable).into(),
        };
        self.reply(reply.answer, response);
    }
}
