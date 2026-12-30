//! One owner serializes the durable transitions and their live publication.
//! Hearing and desktop effects return to it as events; they hold no store lock.
use crate::{
    effects::{AudioEnd, Effects, HearingWork},
    journal::{ConfigurationChange, Journal, PublishingListener},
};
use listener_emission::{InterruptionCause, NotBegun, Notice, ProgressPath};
use listener_library::{
    AudioLocation, Hearing, JobId, Level, Milliseconds, Moment, Ready, Seconds, State, Try,
};
use listener_memory::{
    ExecutingMemory, InspectingMemory, Memory, ViewingJob, operations as memory,
    state::{Audio, Job},
};
use listener_recording::{
    AudioLocating, Capture, ControllingRecording, End, Refusal, Sign, StartingRecording,
    random_bytes,
};
use meta_signal_listener as meta;
use signal_listener as ordinary;
use std::{
    collections::HashMap,
    error::Error,
    fs,
    future::pending,
    io,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::AbortHandle,
    time::{sleep, timeout},
};

// A meta input can carry a whole Configuration; each event is moved once,
// through the owner's channel.
#[allow(clippy::large_enum_variant)]
pub enum Event {
    Ordinary(ordinary::Input, oneshot::Sender<ordinary::Answer>),
    Meta(meta::Input, oneshot::Sender<meta::Answer>),
    Heard(JobId, Hearing, Vec<ordinary::QualityWarning>),
    BackendFailed(JobId, Try),
    RecordingLong(JobId, Seconds),
    Handed(JobId, ordinary::Handed, Vec<ordinary::QualityWarning>),
    Started(
        JobId,
        oneshot::Sender<ordinary::Answer>,
        Result<(), NotBegun>,
    ),
    CaptureEnded(JobId, End),
    Measured(Level),
    /// The disk is behind, and nothing of the recording is lost.
    SoundWaiting,
    /// The disk was behind for too long: the recorder has stopped listening.
    DiskSlow(JobId),
    /// The store refused a write; it takes no other until it is opened again.
    Unstored(listener_memory::Error),
}

/// A recording that runs; dropping it stops the recorder.
struct CaptureTask {
    stop: Option<oneshot::Sender<()>>,
    whole: watch::Sender<bool>,
    hearing: Option<AbortHandle>,
    started: Option<Instant>,
}

struct Retry {
    answer: oneshot::Sender<ordinary::Answer>,
    progress: ProgressPath,
}

impl Retry {
    fn snapshot(&self) -> ordinary::RetryProgress {
        self.progress.read().unwrap_or(ordinary::RetryProgress {
            backend_name_option: None,
            retry_phase: ordinary::RetryPhase::Preparing,
            transferred: ordinary::Transferred(Milliseconds(0)),
            completed_pieces: ordinary::CompletedPieces(0),
        })
    }
}

pub struct Owner {
    memory: Memory,
    journal: Journal,
    events: mpsc::UnboundedSender<Event>,
    effects: Arc<Effects>,
    recordings: HashMap<JobId, CaptureTask>,
    /// Each Retranscribe waits here, by its job, until the job settles.
    retranscriptions: HashMap<JobId, Retry>,
}

trait Committing {
    fn commit(&mut self, input: memory::Input) -> Result<memory::Output, listener_memory::Error>;
}
impl Committing for Owner {
    fn commit(&mut self, input: memory::Input) -> Result<memory::Output, listener_memory::Error> {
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
        let job_id_option = if matches!(self, Self::Admit | Self::Import(_)) {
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
    /// Runs until the store cannot be written; that error ends the Nexus, once
    /// the notices on their way are shown.
    async fn run(
        self,
        recovery: memory::Recovery,
        inbox: mpsc::UnboundedReceiver<Event>,
    ) -> Result<(), listener_memory::Error>;
}
impl Running for Owner {
    fn recover(
        mut memory: Memory,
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
        if let Some(JobId(job)) = recovery.interrupted.0 {
            eprintln!("listener stopped while it was recording: job={job}");
            self.effects.notify(
                Notice::InterruptionCause(InterruptionCause::ListenerStopped),
                self.journal.settings().desktop_deadline,
            );
        }
        for job_id in recovery.hear.0 {
            self.heard(job_id);
        }
        self.deliver(recovery.next);

        while let Some(event) = inbox.recv().await {
            match event {
                Event::Ordinary(input, answer) => self.ordinary(input, answer),
                Event::Meta(input, answer) => {
                    let _ = answer.send(self.meta(input));
                }
                Event::BackendFailed(job_id, attempt) => {
                    if self
                        .commit(memory::Input::RememberFailure(
                            memory::RememberFailure_Data {
                                job_id: job_id.clone(),
                                r#try: attempt.clone(),
                            },
                        ))
                        .is_ok()
                    {
                        eprintln!(
                            "listener backend failed: job={} attempt={attempt:?}",
                            job_id.0
                        );
                    }
                }
                Event::RecordingLong(id, after) => {
                    if self
                        .recordings
                        .get(&id)
                        .is_some_and(|capture| capture.stop.is_some())
                    {
                        self.effects.notify(
                            Notice::RecordingLong(after),
                            self.journal.settings().desktop_deadline,
                        );
                    }
                }
                Event::Heard(job_id, hearing, warnings) => {
                    let exhausted = match &hearing {
                        Hearing::Exhausted(tries) => Some(tries.clone()),
                        Hearing::Transcript(_) => {
                            if let Some(retry) = self.retranscriptions.get(&job_id) {
                                let mut progress = retry.snapshot();
                                progress.retry_phase = ordinary::RetryPhase::HandingText;
                                let _ = retry.progress.publish(&progress);
                            }
                            None
                        }
                    };
                    self.next(memory::Input::Record(memory::Record_Data {
                        job_id: job_id.clone(),
                        hearing,
                        quality_warning_vector: warnings.clone(),
                    }));
                    if let Some(tries) = exhausted {
                        let reply = if warnings.is_empty() {
                            ordinary::Retranscription::Untranscribed(tries)
                        } else {
                            for warning in &warnings {
                                self.effects.notify(
                                    Notice::QualityWarning(warning.clone()),
                                    self.journal.settings().desktop_deadline,
                                );
                            }
                            ordinary::Retranscription::Suspect(ordinary::Suspect_Data {
                                handed_option: None,
                                quality_warning_vector: warnings,
                            })
                        };
                        self.retranscribed(&job_id, reply);
                    }
                }
                Event::Handed(job_id, handed, warnings) => {
                    self.next(memory::Input::Finish(job_id.clone()));
                    let reply = if warnings.is_empty() {
                        ordinary::Retranscription::Handed(handed)
                    } else {
                        ordinary::Retranscription::Suspect(ordinary::Suspect_Data {
                            handed_option: Some(handed),
                            quality_warning_vector: warnings,
                        })
                    };
                    self.retranscribed(&job_id, reply);
                }
                Event::Started(id, answer, started) => match started {
                    Err(cause) => {
                        self.recordings.remove(&id);
                        let _ = self.commit(memory::Input::AbortStart(id));
                        let refused = self.not_begun(cause);
                        let _ = answer.send(ordinary::Answer::Once(refused));
                        self.next(memory::Input::Advance);
                    }
                    // The press is answered as soon as capture is known to
                    // have begun: what follows adds nothing to its latency.
                    Ok(()) => {
                        if let Some(capture) = self.recordings.get_mut(&id) {
                            capture.started = Some(Instant::now());
                        }
                        let begun = ordinary::Beginning::JobId(id.clone());
                        let begun = ordinary::Output::Begun(begun);
                        let _ = answer.send(ordinary::Answer::Once(begun));
                        self.heard(id);
                    }
                },
                Event::Measured(level) => self.journal.level_measured(level),
                Event::SoundWaiting => {
                    eprintln!("listener disk is slow: the recording waits for it");
                    self.effects.notify(
                        Notice::SoundWaiting,
                        self.journal.settings().desktop_deadline,
                    );
                }
                // He is told at once, and can record again: the end of this one
                // comes when the disk has it all.
                Event::DiskSlow(id) => {
                    eprintln!("listener disk is too slow: the recording was ended");
                    self.effects.notify(
                        Notice::InterruptionCause(InterruptionCause::DiskSlow),
                        self.journal.settings().desktop_deadline,
                    );
                    if let Some(capture) = self.recordings.get_mut(&id) {
                        capture.stop.take();
                    }
                    let _ = self.commit(memory::Input::Interrupt(id));
                }
                // What starts the two may end the Translator with the Nexus.
                Event::Unstored(error) => {
                    self.effects
                        .notified(self.journal.settings().desktop_deadline)
                        .await;
                    return Err(error);
                }
                Event::CaptureEnded(id, end) => {
                    self.journal.level_measured(Level(0));
                    if let Some(capture) = self.recordings.remove(&id) {
                        let length = self
                            .memory
                            .inspect()
                            .ok()
                            .and_then(|record| {
                                record.job_vector.into_iter().find(|job| job.job_id == id)
                            })
                            .and_then(|job| audio_of(&job))
                            .and_then(|audio| audio.audio_length());
                        if let Some(milliseconds) = length {
                            let _ = self.commit(memory::Input::Length(memory::Length_Data {
                                job_id: id.clone(),
                                milliseconds,
                            }));
                        }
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
    fn prune(&mut self);
    /// Commits, and hands the text that is next.
    fn next(&mut self, input: memory::Input);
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
    fn prune(&mut self) {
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
    fn next(&mut self, input: memory::Input) {
        if let Ok(memory::Output::Next(next)) = self.commit(input) {
            self.deliver(next);
        }
    }
    fn hear(&self, id: JobId, end: AudioEnd) -> Option<AbortHandle> {
        let record = self.memory.inspect().ok()?;
        let job = record.job_vector.into_iter().find(|job| job.job_id == id)?;
        let Audio::Directory(directory) = job.audio else {
            return None;
        };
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
            location: AudioLocation {
                directory,
                job_id: id.clone(),
            },
            backends,
            configuration,
            end,
            continuity: record.continuity,
            hearing_rules: record.hearing_rules,
            repeat_limit: record.repeat_limit_option,
            progress_path: self
                .retranscriptions
                .get(&id)
                .map(|retry| retry.progress.clone()),
        };
        let effects = self.effects.clone();
        let events = self.events.clone();
        Some(
            tokio::spawn(async move {
                let (hearing, warnings) = effects
                    .hear(work, |attempt| {
                        let _ = events.send(Event::BackendFailed(id.clone(), attempt));
                    })
                    .await;
                let _ = events.send(Event::Heard(id, hearing, warnings));
            })
            .abort_handle(),
        )
    }
    fn deliver(&self, next: memory::Next) {
        if let memory::Next::Ready(ready) = next {
            let warnings = ready.quality_warning_vector;
            let ready = ready.ready;
            let effects = self.effects.clone();
            let events = self.events.clone();
            let configuration = self.journal.settings();
            tokio::spawn(async move {
                let id = ready.job_id.clone();
                effects
                    .warn(&warnings, configuration.desktop_deadline)
                    .await;
                let handed = effects.hand(ready, configuration).await;
                let _ = events.send(Event::Handed(id, handed, warnings));
            });
        }
    }
    fn interrupted(&self, end: End) {
        let cause = match end {
            // It was told when the recorder stopped listening.
            End::Stopped | End::DiskSlow => return,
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
    fn meta(&mut self, input: meta::Input) -> meta::Answer;
    fn job_views(&self) -> Result<Vec<ordinary::JobView>, listener_memory::Error>;
    fn begin(&mut self, answer: oneshot::Sender<ordinary::Answer>);
    /// The refusal of a `Begin`. A key shows no answer, so he is told of it.
    fn not_begun(&self, cause: NotBegun) -> ordinary::Output;
    fn end(&mut self) -> ordinary::Output;
    fn cancel(&mut self, answer: oneshot::Sender<ordinary::Answer>);
    fn recall(
        &mut self,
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
            Input::Begin => return self.begin(answer),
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
            Input::JobViews => Answer::Once(match self.job_views() {
                Ok(views) => Output::JobsViewed(views),
                Err(_) => Output::Refused(Refusal::Unwritable),
            }),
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
        // The microphone first: the store can be slow.
        for capture in self.recordings.values_mut() {
            capture.stop.take();
        }
        match self.commit(memory::Input::Seal) {
            Ok(memory::Output::Sealing(memory::Sealing::JobId(id))) => {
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
                if let Some(capture) = self.recordings.get_mut(&id) {
                    capture.stop.take();
                    if let Some(hearing) = capture.hearing.take() {
                        hearing.abort();
                    }
                }
                let _ = answer.send(Answer::Once(Output::Cancelled(id)));
                return self.next(memory::Input::Advance);
            }
            Ok(memory::Output::Dropping(memory::Dropping::NothingRecording)) => {
                Refusal::NothingRecording
            }
            _ => Refusal::Unwritable,
        };
        let _ = answer.send(Answer::Once(Output::Refused(refusal)));
    }
    fn meta(&mut self, input: meta::Input) -> meta::Answer {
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
            Input::ReadContinuity => match self.memory.inspect() {
                Ok(record) => Output::ContinuityRead(record.continuity),
                Err(_) => Output::Refused(Refusal::Unwritable),
            },
            Input::SetContinuity(settings) => {
                match self.commit(memory::Input::SetContinuity(settings)) {
                    Ok(memory::Output::ContinuitySetting(
                        memory::ContinuitySetting::Continuity(settings),
                    )) => Output::ContinuitySet(settings),
                    Ok(memory::Output::ContinuitySetting(
                        memory::ContinuitySetting::InvalidValue,
                    )) => Output::Refused(Refusal::InvalidValue),
                    _ => Output::Refused(Refusal::Unwritable),
                }
            }
            Input::ReadRepeatLimit => match self.memory.inspect() {
                Ok(record) => Output::RepeatLimitRead(record.repeat_limit_option),
                Err(_) => Output::Refused(Refusal::Unwritable),
            },
            Input::SetRepeatLimit(limit) => match self.commit(memory::Input::SetRepeatLimit(limit))
            {
                Ok(memory::Output::RepeatLimitSetting(memory::RepeatLimitSetting::Accepted(
                    limit,
                ))) => Output::RepeatLimitSet(limit),
                Ok(memory::Output::RepeatLimitSetting(
                    memory::RepeatLimitSetting::InvalidValue,
                )) => Output::Refused(Refusal::InvalidValue),
                _ => Output::Refused(Refusal::Unwritable),
            },
            Input::ReadHearingRules => match self.memory.inspect() {
                Ok(record) => Output::HearingRulesRead(record.hearing_rules),
                Err(_) => Output::Refused(Refusal::Unwritable),
            },
            Input::SetHearingRules(rules) => {
                match self.commit(memory::Input::SetHearingRules(rules)) {
                    Ok(memory::Output::HearingRulesSetting(
                        memory::HearingRulesSetting::HearingRules(rules),
                    )) => Output::HearingRulesSet(rules),
                    Ok(memory::Output::HearingRulesSetting(
                        memory::HearingRulesSetting::InvalidValue,
                    )) => Output::Refused(Refusal::InvalidValue),
                    _ => Output::Refused(Refusal::Unwritable),
                }
            }
            Input::ReadWaitingSound => match self.memory.inspect() {
                Ok(record) => Output::WaitingSoundRead(record.waiting_sound),
                Err(_) => Output::Refused(Refusal::Unwritable),
            },
            Input::SetWaitingSound(waiting) => {
                match self.commit(memory::Input::SetWaitingSound(waiting)) {
                    Ok(memory::Output::WaitingSoundSetting(
                        memory::WaitingSoundSetting::WaitingSound(waiting),
                    )) => Output::WaitingSoundSet(waiting),
                    Ok(memory::Output::WaitingSoundSetting(
                        memory::WaitingSoundSetting::InvalidValue,
                    )) => Output::Refused(Refusal::InvalidValue),
                    _ => Output::Refused(Refusal::Unwritable),
                }
            }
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
    fn job_views(&self) -> Result<Vec<ordinary::JobView>, listener_memory::Error> {
        let snapshot = self.memory.inspect()?;
        let backend_available = !snapshot.configuration.order.0.is_empty();
        Ok(snapshot
            .job_vector
            .into_iter()
            .rev()
            .map(|job| {
                let audio = audio_of(&job).filter(audio_available);
                let milliseconds_option = job.milliseconds_option.or_else(|| {
                    if job.state == State::Recording {
                        let elapsed = self.recordings.get(&job.job_id)?.started?.elapsed();
                        Some(Milliseconds(
                            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX),
                        ))
                    } else {
                        audio.as_ref()?.audio_length()
                    }
                });
                let retryability = if job.terminal() && audio.is_some() && backend_available {
                    ordinary::Retryability::Retryable
                } else {
                    ordinary::Retryability::Unavailable
                };
                let retry_progress_option =
                    self.retranscriptions.get(&job.job_id).map(Retry::snapshot);
                ordinary::JobView {
                    job_state: job.status(),
                    moment: job.moment,
                    milliseconds_option,
                    text_option: job.text().cloned(),
                    retryability,
                    retry_progress_option,
                    failed_try_vector: job.failed_try_vector,
                    legacy_try_vector: job.legacy_try_vector,
                    quality_warning_vector: job.quality_warning_vector,
                }
            })
            .collect())
    }
    fn recall(
        &mut self,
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
                let warnings = self
                    .memory
                    .inspect()
                    .ok()
                    .and_then(|record| {
                        record
                            .job_vector
                            .into_iter()
                            .find(|job| job.job_id == ready.job_id)
                    })
                    .map_or_else(Vec::new, |job| job.quality_warning_vector);
                let effects = self.effects.clone();
                let configuration = self.journal.settings();
                tokio::spawn(async move {
                    effects
                        .warn(&warnings, configuration.desktop_deadline)
                        .await;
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
        if let Ok(snapshot) = self.memory.inspect()
            && let Some(job) = snapshot.job_vector.iter().find(|job| job.job_id == id)
            && job.terminal()
            && !audio_of(job).is_some_and(|audio| audio_available(&audio))
        {
            let _ = answer.send(Answer::Once(Output::Refused(Refusal::NoAudio(
                ordinary::NoAudio(id),
            ))));
            return;
        }
        let progress = match random_bytes() {
            Ok(bytes) => ProgressPath(format!(
                "listener-retry-{:032x}.signal",
                u128::from_ne_bytes(bytes)
            )),
            Err(_) => {
                let _ = answer.send(Answer::Once(Output::Refused(Refusal::Unwritable)));
                return;
            }
        };
        let refusal = match self.commit(memory::Input::Requeue(id)) {
            Ok(memory::Output::Requeueing(memory::Requeueing::JobId(id))) => {
                self.retranscriptions
                    .insert(id.clone(), Retry { answer, progress });
                return self.heard(id);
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
        if let Some(retry) = self.retranscriptions.remove(id) {
            retry.progress.clear();
            let settled = ordinary::Output::Retranscribed(retranscription);
            let _ = retry.answer.send(ordinary::Answer::Once(settled));
        }
    }
    fn begin(&mut self, answer: oneshot::Sender<ordinary::Answer>) {
        use ordinary::{Beginning, Output};
        let response = match self.commit(memory::Input::Admit) {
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
                        started: None,
                    },
                );
                let request = Capture {
                    audio_location: fresh.audio_location,
                    kilobits: fresh.kilobits,
                    source: fresh.source,
                    recording_settings: fresh.recording_settings,
                    waiting_sound: fresh.waiting_sound,
                };
                // The configuration is validated before it enters the Matrix.
                let deadline = Duration::from_secs(fresh.start_deadline.0.0 as u64);
                let long_notice = self
                    .memory
                    .inspect()
                    .ok()
                    .and_then(|record| record.continuity.long_notice.0);
                let events = self.events.clone();
                tokio::spawn(async move {
                    let begun = match timeout(deadline, request.begin()).await {
                        Ok(Ok(recording)) => Ok(recording),
                        Ok(Err(Refusal::NoMicrophone)) => Err(NotBegun::NoMicrophone),
                        Ok(Err(Refusal::Unwritable)) => Err(NotBegun::Unwritable),
                        Err(_) => Err(NotBegun::StartDeadline(fresh.start_deadline)),
                    };
                    match begun {
                        Ok(mut recording) => {
                            if events
                                .send(Event::Started(id.clone(), answer, Ok(())))
                                .is_err()
                            {
                                return;
                            }
                            let mut stopping = stopping;
                            let warning = async {
                                match long_notice {
                                    Some(after) => {
                                        sleep(Duration::from_secs(after.0 as u64)).await;
                                        after
                                    }
                                    None => pending().await,
                                }
                            };
                            tokio::pin!(warning);
                            let mut warned = false;
                            let mut ending = recording.ending();
                            // Each level the recorder measures is published
                            // while the capture runs.
                            let ended = loop {
                                tokio::select! {
                                    _ = &mut stopping => break None,
                                    after = &mut warning, if !warned => {
                                        warned = true;
                                        let _ = events.send(Event::RecordingLong(id.clone(), after));
                                    }
                                    end = ending.wait_for(Option::is_some) => {
                                        break Some(end.ok().and_then(|end| *end)
                                            .unwrap_or(End::Unwritable));
                                    }
                                    sign = recording.sign() => {
                                        let _ = events.send(match sign {
                                            Sign::Level(level) => Event::Measured(level),
                                            Sign::Waiting => Event::SoundWaiting,
                                            Sign::DiskSlow => Event::DiskSlow(id.clone()),
                                        });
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
                            let _ = events.send(Event::Started(id, answer, Err(reason)));
                        }
                    }
                });
                return;
            }
            Ok(memory::Output::Admitting(memory::Admitting::Running)) => {
                self.effects.notify(
                    Notice::AlreadyRecording,
                    self.journal.settings().desktop_deadline,
                );
                Output::Begun(Beginning::Unchanged)
            }
            Ok(memory::Output::Admitting(memory::Admitting::NoBackend)) => {
                self.not_begun(NotBegun::NoBackend)
            }
            Ok(memory::Output::Admitting(memory::Admitting::UnknownBackend(name))) => {
                self.not_begun(NotBegun::UnknownBackend(name))
            }
            _ => self.not_begun(NotBegun::Unwritable),
        };
        let _ = answer.send(ordinary::Answer::Once(response));
    }
    fn not_begun(&self, cause: NotBegun) -> ordinary::Output {
        use ordinary::Refused_Data as Refusal;
        self.effects.notify(
            Notice::NotBegun(cause.clone()),
            self.journal.settings().desktop_deadline,
        );
        ordinary::Output::Refused(match cause {
            NotBegun::NoBackend => Refusal::NoBackend,
            NotBegun::UnknownBackend(name) => Refusal::UnknownBackend(name),
            NotBegun::NoMicrophone => Refusal::NoMicrophone,
            NotBegun::StartDeadline(deadline) => Refusal::StartDeadline(deadline),
            NotBegun::Unwritable => Refusal::Unwritable,
        })
    }
}

fn audio_of(job: &Job) -> Option<AudioLocation> {
    match &job.audio {
        Audio::Directory(directory) => Some(AudioLocation {
            directory: directory.clone(),
            job_id: job.job_id.clone(),
        }),
        Audio::Erased => None,
    }
}

fn audio_available(audio: &AudioLocation) -> bool {
    fs::File::open(audio.audio_path())
        .and_then(|file| file.metadata())
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
}
