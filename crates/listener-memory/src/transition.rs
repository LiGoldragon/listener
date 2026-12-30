use crate::{
    ApplyingConfiguration, Error, Transitioning, ValidatingConfiguration, ViewingJob,
    operations::*, state::*,
};
use listener_library::*;
use meta_signal_listener::Set;

impl ViewingJob for Job {
    fn text(&self) -> Option<&Text> {
        self.imported_text.0.as_ref().or_else(|| {
            self.transcript_vector
                .last()
                .map(|transcript| &transcript.text)
        })
    }
    fn ready(&self) -> Option<Ready> {
        self.text().map(|text| Ready {
            job_id: self.job_id.clone(),
            text: text.clone(),
            delivery: self.delivery.clone(),
        })
    }
    fn terminal(&self) -> bool {
        matches!(
            self.state,
            State::Delivered | State::Failed | State::Cancelled
        )
    }
    fn status(&self) -> JobState {
        JobState {
            job_id: self.job_id.clone(),
            state: self.state.clone(),
        }
    }
}
impl ValidatingConfiguration for Configuration {
    fn validate(&self) -> Result<(), Error> {
        let settings = &self.recording_settings;
        let channels = match settings.channels {
            Channels::Mono => 1,
            Channels::Stereo => 2,
        };
        let bad = self.start_deadline.0.0 <= 0
            || self.desktop_deadline.0.0 <= 0
            || self.stall.0.0 <= 0
            || self.kilobits.0 <= 0
            || self.history_length.0 < 0
            || self.backend_vector.iter().any(|backend| {
                backend.timeout.0.0 <= 0
                    || backend
                        .protocol
                        .streaming()
                        .is_some_and(|stream| stream.sample_rate.0 <= 0 || stream.chunk.0.0 <= 0)
            })
            || self
                .backend_vector
                .iter()
                .enumerate()
                .any(|(index, backend)| {
                    self.backend_vector[..index]
                        .iter()
                        .any(|prior| prior.backend_name == backend.backend_name)
                })
            || matches!(&self.audio_kept.0, Retention::Days(days) if days.0 < 0)
            || matches!(&self.text_kept.0, Retention::Days(days) if days.0 < 0)
            || !matches!(settings.sample_rate.0, 8000 | 12000 | 16000 | 24000 | 48000)
            || settings.capture_fragment_bytes.0 <= 0
            || settings.capture_fragment_bytes.0 % (channels * 4) != 0
            || settings.capture_buffer_bytes.0 < settings.capture_fragment_bytes.0
            || settings.capture_buffer_bytes.0 % (channels * 4) != 0
            || settings.pending_pcm_frames.0 <= 0
            || settings.page_packets.0 <= 0
            || settings.level_interval.0.0 <= 0
            || !(0..=10).contains(&settings.encoding_complexity.0)
            || !(0..=100).contains(&settings.expected_packet_loss.0);
        if bad {
            return Err(Error::InvalidConfiguration);
        }
        Ok(())
    }
}
impl ApplyingConfiguration for Configuration {
    fn apply(&mut self, set: &Set) -> Result<(), Error> {
        match set {
            Set::Backend(backend) => {
                if let Some(prior) = self
                    .backend_vector
                    .iter_mut()
                    .find(|prior| prior.backend_name == backend.backend_name)
                {
                    *prior = backend.clone();
                } else {
                    self.backend_vector.push(backend.clone());
                }
            }
            Set::RemoveBackend(name) => {
                let index = (self.backend_vector.iter())
                    .position(|backend| &backend.backend_name == name)
                    .ok_or_else(|| Error::UnknownBackend(name.clone()))?;
                self.backend_vector.remove(index);
            }
            Set::Order(order) => self.order = Order(order.clone()),
            Set::Delivery(delivery) => self.delivery = delivery.clone(),
            Set::RetranscriptionDelivery(delivery) => {
                self.retranscription_delivery = delivery.clone()
            }
            Set::Sequence(sequence) => self.sequence = sequence.clone(),
            Set::AudioKept(retention) => self.audio_kept = retention.clone(),
            Set::TextKept(retention) => self.text_kept = retention.clone(),
            Set::Term(term) => {
                if !self.term_vector.contains(term) {
                    self.term_vector.push(term.clone());
                }
            }
            Set::RemoveTerm(term) => self.term_vector.retain(|kept| kept != term),
            Set::Kilobits(kilobits) => self.kilobits = *kilobits,
            Set::Source(source) => self.source = source.clone(),
            Set::HistoryLength(length) => self.history_length = *length,
            Set::AudioDirectory(directory) => self.audio_directory = directory.clone(),
            Set::Stall(value) => self.stall = *value,
            Set::StartDeadline(value) => self.start_deadline = *value,
            Set::DesktopDeadline(value) => self.desktop_deadline = *value,
            Set::RecordingSettings(settings) => self.recording_settings = settings.clone(),
        }
        self.validate()
    }
}

trait KeepingJobs {
    fn job(&mut self, id: &JobId) -> Result<&mut Job, Error>;
    /// The one job that is recording.
    fn recording(&mut self) -> Option<&mut Job>;
    fn finish_claim(&mut self, id: &JobId) -> Result<(), Error>;
    /// Drops the jobs of which nothing is kept.
    fn drop_empty(&mut self);
}
impl KeepingJobs for Record {
    fn job(&mut self, id: &JobId) -> Result<&mut Job, Error> {
        (self.job_vector.iter_mut())
            .find(|job| &job.job_id == id)
            .ok_or_else(|| Error::NoSuchJob(id.clone()))
    }
    fn recording(&mut self) -> Option<&mut Job> {
        (self.job_vector.iter_mut()).find(|job| job.state == State::Recording)
    }
    fn finish_claim(&mut self, id: &JobId) -> Result<(), Error> {
        let claimed = self.delivery_claim.0.as_ref() == Some(id);
        let job = self.job(id)?;
        if !claimed || job.state != State::Waiting {
            return Err(Error::WrongState(id.clone()));
        }
        job.state = if job.quality_warning_vector.is_empty() {
            State::Delivered
        } else {
            State::Failed
        };
        self.delivery_claim.0 = None;
        Ok(())
    }
    fn drop_empty(&mut self) {
        self.job_vector.retain(|job| {
            !job.terminal()
                || job.text().is_some()
                || matches!(job.audio, Audio::Directory(_))
                || !job.failed_try_vector.is_empty()
                || !job.legacy_try_vector.is_empty()
        });
    }
}
impl Transitioning for Record {
    fn next(&mut self) -> Next {
        if self.delivery_claim.0.is_some() {
            return Next::Nothing;
        }
        let mut earlier_unsettled = false;
        for job in self.job_vector.iter().filter(|job| !job.terminal()) {
            if job.state == State::Waiting
                && (job.sequence == Sequence::AsReady || !earlier_unsettled)
                && let Some(ready) = job.ready()
            {
                self.delivery_claim.0 = Some(job.job_id.clone());
                return Next::Ready(Ready_Data {
                    ready,
                    quality_warning_vector: job.quality_warning_vector.clone(),
                });
            }
            // A job handed as soon as it is ready is not waited for either.
            earlier_unsettled |= job.sequence == Sequence::AsRecorded;
        }
        Next::Nothing
    }
    fn transition(&mut self, execution: &Execution) -> Result<Output, Error> {
        match &execution.input {
            Input::Seal => Ok(Output::Sealing(match self.recording() {
                Some(job) => {
                    job.state = State::Transcribing;
                    Sealing::JobId(job.job_id.clone())
                }
                None => Sealing::Idle,
            })),
            Input::Admit => {
                if self.recording().is_some() {
                    return Ok(Output::Admitting(Admitting::Running));
                }
                let backends = self.configuration.order.0.clone();
                if backends.is_empty() {
                    return Ok(Output::Admitting(Admitting::NoBackend));
                }
                for name in &backends {
                    if !self
                        .configuration
                        .backend_vector
                        .iter()
                        .any(|backend| &backend.backend_name == name)
                    {
                        return Ok(Output::Admitting(Admitting::UnknownBackend(
                            UnknownBackend(name.clone()),
                        )));
                    }
                }
                let id = execution
                    .job_id_option
                    .clone()
                    .ok_or(Error::MissingIdentity)?;
                if self.job_vector.iter().any(|job| job.job_id == id) {
                    return Err(Error::DuplicateJob(id));
                }
                let location = AudioLocation {
                    directory: self.configuration.audio_directory.0.clone(),
                    job_id: id.clone(),
                };
                self.job_vector.push(Job {
                    job_id: id,
                    moment: execution.moment,
                    state: State::Recording,
                    delivery: self.configuration.delivery.clone(),
                    sequence: self.configuration.sequence.clone(),
                    backend_name_vector: backends,
                    transcript_vector: Vec::new(),
                    audio: Audio::Directory(location.directory.clone()),
                    imported_text: ImportedText(None),
                    milliseconds_option: None,
                    failed_try_vector: Vec::new(),
                    legacy_try_vector: Vec::new(),
                    quality_warning_vector: Vec::new(),
                });
                Ok(Output::Admitting(Admitting::Fresh(Fresh_Data {
                    kilobits: self.configuration.kilobits,
                    source: self.configuration.source.clone(),
                    audio_location: location,
                    recording_settings: self.configuration.recording_settings.clone(),
                    start_deadline: self.configuration.start_deadline,
                    waiting_sound: self.waiting_sound.clone(),
                })))
            }
            Input::Drop => Ok(Output::Dropping(match self.recording() {
                Some(job) => {
                    job.state = State::Cancelled;
                    Dropping::JobId(job.job_id.clone())
                }
                None => Dropping::NothingRecording,
            })),
            Input::Interrupt(id) => Ok(Output::Interrupting(match self.recording() {
                Some(job) if &job.job_id == id => {
                    job.state = State::Transcribing;
                    Interrupting::JobId(id.clone())
                }
                _ => Interrupting::NothingRecording,
            })),
            Input::Requeue(id) => {
                let order = self.configuration.order.0.clone();
                let delivery = self.configuration.retranscription_delivery.0.clone();
                let Ok(job) = self.job(id) else {
                    return Ok(Output::Requeueing(Requeueing::NoSuchJob(
                        signal_listener::NoSuchJob(id.clone()),
                    )));
                };
                if !job.terminal() {
                    return Ok(Output::Requeueing(Requeueing::JobState(job.status())));
                }
                if matches!(job.audio, Audio::Erased) {
                    return Ok(Output::Requeueing(Requeueing::NoAudio(
                        signal_listener::NoAudio(id.clone()),
                    )));
                }
                if order.is_empty() {
                    return Ok(Output::Requeueing(Requeueing::NoBackend));
                }
                job.state = State::Transcribing;
                job.delivery = delivery;
                job.backend_name_vector = order;
                // An old recording asked for again has no place among the new.
                job.sequence = Sequence::AsReady;
                Ok(Output::Requeueing(Requeueing::JobId(id.clone())))
            }
            Input::Record(result) => {
                let job = self.job(&result.job_id)?;
                if job.state != State::Transcribing {
                    return Err(Error::WrongState(result.job_id.clone()));
                }
                job.state = match &result.hearing {
                    Hearing::Transcript(transcript) => {
                        job.transcript_vector.push(transcript.clone());
                        job.quality_warning_vector = result.quality_warning_vector.clone();
                        State::Waiting
                    }
                    // A job that has a text keeps it, whatever came of asking again.
                    Hearing::Exhausted(_) if !result.quality_warning_vector.is_empty() => {
                        job.quality_warning_vector = result.quality_warning_vector.clone();
                        State::Failed
                    }
                    Hearing::Exhausted(_)
                        if job.text().is_some() && job.quality_warning_vector.is_empty() =>
                    {
                        State::Delivered
                    }
                    Hearing::Exhausted(_) => State::Failed,
                };
                Ok(Output::Next(self.next()))
            }
            Input::Finish(id) => {
                self.finish_claim(id)?;
                Ok(Output::Next(self.next()))
            }
            Input::Prune => {
                let mut locations = Vec::new();
                for job in &mut self.job_vector {
                    if !job.terminal() {
                        continue;
                    }
                    if self
                        .configuration
                        .text_kept
                        .0
                        .expired(job.moment, execution.moment)
                    {
                        job.transcript_vector.clear();
                        job.imported_text.0 = None;
                    }
                    if self
                        .configuration
                        .audio_kept
                        .0
                        .expired(job.moment, execution.moment)
                        && let Audio::Directory(directory) = &job.audio
                    {
                        locations.push(AudioLocation {
                            directory: directory.clone(),
                            job_id: job.job_id.clone(),
                        });
                    }
                }
                self.drop_empty();
                Ok(Output::Pruned(locations))
            }
            Input::Forget(locations) => {
                for job in &mut self.job_vector {
                    if !job.terminal() {
                        continue;
                    }
                    if let Audio::Directory(directory) = &job.audio
                        && locations.iter().any(|location| {
                            location.job_id == job.job_id && &location.directory == directory
                        })
                    {
                        job.audio = Audio::Erased;
                    }
                }
                self.drop_empty();
                Ok(Output::Forgotten)
            }
            Input::Last => Ok(Output::Lasting(
                self.job_vector
                    .iter()
                    .filter(|job| job.text().is_some())
                    .max_by_key(|job| job.moment)
                    .and_then(ViewingJob::ready)
                    .map_or(Lasting::NothingKept, Lasting::Ready),
            )),
            Input::Find(id) => Ok(Output::Finding(
                match self.job_vector.iter().find(|job| &job.job_id == id) {
                    None => Finding::NoSuchJob(signal_listener::NoSuchJob(id.clone())),
                    Some(job) => job.ready().map_or(Finding::NothingKept, Finding::Ready),
                },
            )),
            Input::Pending => Ok(Output::Standing(
                self.job_vector
                    .iter()
                    .filter(|job| job.state != State::Delivered)
                    .map(ViewingJob::status)
                    .collect(),
            )),
            Input::Recollect => {
                let mut history: Vec<_> = self
                    .job_vector
                    .iter()
                    .filter_map(|job| {
                        job.text().map(|text| Past {
                            job_id: job.job_id.clone(),
                            moment: job.moment,
                            text: text.clone(),
                        })
                    })
                    .collect();
                history.sort_by_key(|past| std::cmp::Reverse(past.moment));
                history.truncate(
                    usize::try_from(self.configuration.history_length.0)
                        .map_err(|_| Error::InvalidConfiguration)?,
                );
                Ok(Output::Recollected(history))
            }
            Input::Apply(set) => {
                let mut configuration = self.configuration.clone();
                match configuration.apply(set) {
                    Ok(()) => {
                        self.configuration = configuration;
                        Ok(Output::Applying(Applying::Set(set.clone())))
                    }
                    Err(Error::UnknownBackend(name)) => Ok(Output::Applying(
                        Applying::UnknownBackend(UnknownBackend(name)),
                    )),
                    Err(Error::InvalidConfiguration) => {
                        Ok(Output::Applying(Applying::InvalidValue))
                    }
                    Err(error) => Err(error),
                }
            }
            Input::Import(import) => {
                let id = execution
                    .job_id_option
                    .clone()
                    .ok_or(Error::MissingIdentity)?;
                if self.job_vector.iter().any(|job| job.job_id == id) {
                    return Err(Error::DuplicateJob(id));
                }
                self.job_vector.push(Job {
                    job_id: id.clone(),
                    moment: import.moment,
                    state: State::Delivered,
                    delivery: Delivery::Kept,
                    sequence: Sequence::AsReady,
                    backend_name_vector: Vec::new(),
                    transcript_vector: Vec::new(),
                    audio: Audio::Erased,
                    imported_text: ImportedText(Some(import.text.clone())),
                    milliseconds_option: None,
                    failed_try_vector: Vec::new(),
                    legacy_try_vector: Vec::new(),
                    quality_warning_vector: Vec::new(),
                });
                Ok(Output::Imported(id))
            }
            Input::Recover => {
                let mut hearing = Vec::new();
                let mut interrupted = None;
                // The saved claim may already have reached the desktop.
                if let Some(claim) = self.delivery_claim.0.clone() {
                    self.finish_claim(&claim)?;
                }
                for job in self.job_vector.iter_mut().filter(|job| !job.terminal()) {
                    // The window he spoke for is gone by now.
                    job.delivery = self.configuration.retranscription_delivery.0.clone();
                    if job.state == State::Recording {
                        interrupted = Some(job.job_id.clone());
                    }
                    if job.state != State::Waiting {
                        job.state = State::Transcribing;
                        hearing.push(job.job_id.clone());
                    }
                }
                Ok(Output::Recovered(Recovery {
                    hear: Hear(hearing),
                    interrupted: Interrupted(interrupted),
                    next: self.next(),
                }))
            }
            Input::AbortStart(id) => {
                let index = self
                    .job_vector
                    .iter()
                    .position(|job| {
                        &job.job_id == id
                            && matches!(
                                job.state,
                                State::Recording | State::Transcribing | State::Cancelled
                            )
                    })
                    .ok_or_else(|| Error::WrongState(id.clone()))?;
                self.job_vector.remove(index);
                Ok(Output::StartAborted(id.clone()))
            }
            Input::RememberFailure(attempt) => {
                let job = self.job(&attempt.job_id)?;
                if !matches!(job.state, State::Recording | State::Transcribing) {
                    return Err(Error::WrongState(attempt.job_id.clone()));
                }
                job.failed_try_vector.push(signal_listener::FailedTry {
                    moment: execution.moment,
                    r#try: attempt.r#try.clone(),
                });
                Ok(Output::FailureRemembered)
            }
            Input::Length(length) => {
                self.job(&length.job_id)?.milliseconds_option = Some(length.milliseconds);
                Ok(Output::LengthKept)
            }
            Input::SetContinuity(settings) => {
                let valid = [
                    settings.piece_limit.0,
                    settings.long_notice.0,
                    settings.session_length.0,
                ]
                .into_iter()
                .flatten()
                .all(|seconds| seconds.0 > 0);
                if !valid {
                    return Ok(Output::ContinuitySetting(ContinuitySetting::InvalidValue));
                }
                self.continuity = settings.clone();
                Ok(Output::ContinuitySetting(ContinuitySetting::Continuity(
                    settings.clone(),
                )))
            }
            Input::SetRepeatLimit(limit) => {
                if limit
                    .as_ref()
                    .is_some_and(|limit| limit.repeat_count.0 < 2 || limit.max_phrase_words.0 <= 0)
                {
                    return Ok(Output::RepeatLimitSetting(RepeatLimitSetting::InvalidValue));
                }
                self.repeat_limit_option = limit.clone();
                Ok(Output::RepeatLimitSetting(RepeatLimitSetting::Accepted(
                    limit.clone(),
                )))
            }
            Input::SetHearingRules(rules) => {
                let valid = rules.pause_search.0.0 >= 0
                    && rules.pause_length.0.0 > 0
                    && rules.loudness.0 <= 0
                    && rules.audible_time.0.0 >= 0;
                if !valid {
                    return Ok(Output::HearingRulesSetting(
                        HearingRulesSetting::InvalidValue,
                    ));
                }
                self.hearing_rules = rules.clone();
                Ok(Output::HearingRulesSetting(
                    HearingRulesSetting::HearingRules(rules.clone()),
                ))
            }
            Input::SetWaitingSound(waiting) => {
                if waiting.notice_bytes.0 <= 0 || waiting.held_bytes.0 < waiting.notice_bytes.0 {
                    return Ok(Output::WaitingSoundSetting(
                        WaitingSoundSetting::InvalidValue,
                    ));
                }
                self.waiting_sound = waiting.clone();
                Ok(Output::WaitingSoundSetting(
                    WaitingSoundSetting::WaitingSound(waiting.clone()),
                ))
            }
            Input::Advance => Ok(Output::Next(self.next())),
        }
    }
}
trait Expiring {
    fn expired(&self, started: Moment, now: Moment) -> bool;
}
impl Expiring for Retention {
    fn expired(&self, started: Moment, now: Moment) -> bool {
        match self {
            Retention::Forever => false,
            // Moment is Unix seconds; a day is the duration unit's invariant.
            Retention::Days(days) => {
                now.0.saturating_sub(started.0) >= days.0.saturating_mul(86_400)
            }
        }
    }
}
