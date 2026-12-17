use crate::{
    ApplyingConfiguration, Error, Transitioning, ValidatingConfiguration, ViewingJob,
    operations::*, state::*,
};
use listener_emission::CheckingWording;
use listener_library::*;
use meta_signal_listener::Set;
use std::path::Path;

trait ConfigurationText {
    fn is_configuration_name(&self) -> bool;
    fn is_configuration_path(&self) -> bool;
}

impl ConfigurationText for str {
    fn is_configuration_name(&self) -> bool {
        !self.is_empty() && !self.contains('\0')
    }

    fn is_configuration_path(&self) -> bool {
        self.is_configuration_name() && Path::new(self).is_absolute()
    }
}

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
        for name in &self.order.0 {
            if !self
                .backend_vector
                .iter()
                .any(|backend| &backend.backend_name == name)
            {
                return Err(Error::UnknownBackend(name.clone()));
            }
        }
        let settings = &self.recording_settings;
        let channels = match settings.channels {
            Channels::Mono => 1,
            Channels::Stereo => 2,
        };
        let bad = !self.audio_directory.0.0.is_configuration_path()
            || !self.live_directory.0.0.is_configuration_path()
            || self.segmenting.quiet.0.0 >= 0
            || self.segmenting.pause.0.0 <= 0
            || self.segmenting.pause.0.0 >= self.segmenting.longest.0.0.saturating_mul(1000)
            || self.reopenings.0 < 0
            || self.start_deadline.0.0 <= 0
            || self.desktop_deadline.0.0 <= 0
            || self.stall.0.0 <= 0
            || !self.paste_program.0.0.is_configuration_path()
            || !self.copy_program.0.0.is_configuration_path()
            || !self.secret_program.0.0.is_configuration_path()
            || !settings.pulse_application_name.0.is_configuration_name()
            || matches!(&settings.pulse_server, PulseServer::Named(address) if !address.0.is_configuration_name())
            || self.budget.0.node_limit.0 <= 0
            || self.budget.0.depth_limit.0 <= 0
            || self.kilobits.0 <= 0
            || self.history_length.0 < 0
            || self.backend_vector.iter().any(|backend| {
                backend.timeout.0.0 <= 0
                    || backend.protocol.streaming().is_some_and(|stream| {
                        stream.sample_rate.0 <= 0
                            || stream.chunk.0.0 <= 0
                            || stream.shortest.0.0 < 0
                    })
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
            || !(0..=100).contains(&settings.expected_packet_loss.0)
            // Every phrase holds only the slots its context can fill.
            || !self.wording.fillable();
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
                self.backend_vector
                    .retain(|backend| &backend.backend_name != name);
                self.order.0.retain(|kept| kept != name);
            }
            Set::Order(order) => self.order = Order(order.clone()),
            Set::Delivery(delivery) => self.delivery = delivery.clone(),
            Set::RetranscriptionDelivery(delivery) => {
                self.retranscription_delivery = RetranscriptionDelivery(delivery.clone())
            }
            Set::Sequence(sequence) => self.sequence = sequence.clone(),
            Set::AudioKept(retention) => self.audio_kept = AudioKept(retention.clone()),
            Set::TextKept(retention) => self.text_kept = TextKept(retention.clone()),
            Set::AddTerm(term) => {
                if !self.term_vector.contains(term) {
                    self.term_vector.push(term.clone());
                }
            }
            Set::RemoveTerm(term) => self.term_vector.retain(|kept| kept != term),
            Set::Kilobits(kilobits) => self.kilobits = *kilobits,
            Set::Source(source) => self.source = source.clone(),
            Set::HistoryLength(length) => self.history_length = *length,
            Set::PasteProgram(program) => self.paste_program = PasteProgram(program.clone()),
            Set::CopyProgram(program) => self.copy_program = CopyProgram(program.clone()),
            Set::SecretProgram(program) => self.secret_program = SecretProgram(program.clone()),
            Set::AudioDirectory(directory) => {
                self.audio_directory = AudioDirectory(directory.clone())
            }
            Set::LiveDirectory(value) => self.live_directory = LiveDirectory(value.clone()),
            Set::Segmenting(value) => self.segmenting = value.clone(),
            Set::Stall(value) => self.stall = *value,
            Set::Reopenings(value) => self.reopenings = *value,
            Set::StartDeadline(value) => self.start_deadline = *value,
            Set::DesktopDeadline(value) => self.desktop_deadline = *value,
            Set::Budget(budget) => self.budget = Budget(budget.clone()),
            Set::RecordingSettings(settings) => self.recording_settings = settings.clone(),
            Set::Wording(wording) => self.wording = wording.clone(),
        }
        self.validate()
    }
}

impl From<&Configuration> for DesktopSettings {
    fn from(configuration: &Configuration) -> Self {
        Self {
            paste_program: configuration.paste_program.clone(),
            copy_program: configuration.copy_program.clone(),
            desktop_deadline: configuration.desktop_deadline,
            wording: configuration.wording.clone(),
        }
    }
}

impl JobSettings {
    /// Capture the values used after admission for one hearing and delivery.
    pub(crate) fn snapshot(configuration: &Configuration, names: &[BackendName]) -> Self {
        let resolve = |names: &[BackendName]| {
            names
                .iter()
                .filter_map(|name| {
                    configuration
                        .backend_vector
                        .iter()
                        .find(|backend| &backend.backend_name == name)
                        .cloned()
                })
                .collect::<Vec<_>>()
        };
        let mut backend_vector = resolve(names);
        // A new Admit validates every name. For requeues and upgrades only,
        // the original choices may be gone; use the current Order in that case.
        if backend_vector.is_empty() {
            backend_vector = resolve(&configuration.order.0);
        }
        Self {
            backend_vector,
            term_vector: configuration.term_vector.clone(),
            segmenting: configuration.segmenting.clone(),
            stall: configuration.stall,
            reopenings: configuration.reopenings,
            secret_program: configuration.secret_program.clone(),
            sequence: configuration.sequence.clone(),
            desktop_settings: DesktopSettings::from(configuration),
        }
    }
}

trait FinishingClaim {
    fn finish_claim(&mut self, id: &JobId, handing: Handing) -> Result<(), Error>;
}
impl FinishingClaim for Record {
    fn finish_claim(&mut self, id: &JobId, handing: Handing) -> Result<(), Error> {
        if self.delivery_claim.0.as_ref() != Some(id) {
            return Err(Error::WrongState(id.clone()));
        }
        let job = self
            .job_vector
            .iter_mut()
            .find(|job| &job.job_id == id)
            .ok_or_else(|| Error::NoSuchJob(id.clone()))?;
        if job.state != State::Waiting {
            return Err(Error::WrongState(id.clone()));
        }
        job.handing_option = Some(handing);
        job.state = State::Delivered;
        job.job_settings_option = None;
        self.delivery_claim.0 = None;
        Ok(())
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
                && let Some(settings) = &job.job_settings_option
                && (settings.sequence == Sequence::AsReady || !earlier_unsettled)
                && let Some(ready) = job.ready()
            {
                self.delivery_claim.0 = Some(job.job_id.clone());
                let DesktopSettings {
                    paste_program,
                    copy_program,
                    desktop_deadline,
                    wording,
                } = settings.desktop_settings.clone();
                return Next::Deliverable(Deliverable_Data {
                    ready,
                    paste_program,
                    copy_program,
                    desktop_deadline,
                    wording,
                });
            }
            earlier_unsettled = true;
        }
        Next::Nothing
    }
    fn transition(&mut self, execution: &Execution) -> Result<Output, Error> {
        match &execution.input {
            Input::Seal => {
                let Some(job) = self
                    .job_vector
                    .iter_mut()
                    .find(|job| job.state == State::Recording)
                else {
                    return Ok(Output::Sealing(Sealing::Idle));
                };
                job.state = State::Transcribing;
                Ok(Output::Sealing(Sealing::Running(job.job_id.clone())))
            }
            Input::Admit(options) => {
                if self
                    .job_vector
                    .iter()
                    .any(|job| job.state == State::Recording)
                {
                    return Ok(Output::Admitting(Admitting::Running));
                }
                let backends = options
                    .backend_name_vector_option
                    .as_ref()
                    .unwrap_or(&self.configuration.order.0)
                    .clone();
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
                let settings = JobSettings::snapshot(&self.configuration, &backends);
                let live = settings
                    .backend_vector
                    .iter()
                    .any(|backend| backend.protocol.streaming().is_some())
                    .then(|| LiveLocation {
                        directory: self.configuration.live_directory.0.clone(),
                        job_id: id.clone(),
                    });
                self.job_vector.push(Job {
                    job_id: id,
                    moment: execution.moment,
                    state: State::Recording,
                    delivery: options
                        .delivery_option
                        .clone()
                        .unwrap_or(self.configuration.delivery.clone()),
                    backend_name_vector: backends,
                    transcript_vector: Vec::new(),
                    try_vector: Vec::new(),
                    handing_option: None,
                    audio: Audio::Kept(location.directory.clone()),
                    live_location_option: live.clone(),
                    recording_settings: self.configuration.recording_settings.clone(),
                    imported_text: ImportedText(None),
                    job_settings_option: Some(settings),
                });
                Ok(Output::Admitting(Admitting::Fresh(Fresh_Data {
                    kilobits: self.configuration.kilobits,
                    source: self.configuration.source.clone(),
                    audio_location: location,
                    live_location_option: live,
                    recording_settings: self.configuration.recording_settings.clone(),
                    start_deadline: self.configuration.start_deadline,
                })))
            }
            Input::Drop => {
                let Some(job) = self
                    .job_vector
                    .iter_mut()
                    .find(|job| job.state == State::Recording)
                else {
                    return Ok(Output::Dropping(Dropping::NothingRecording));
                };
                job.state = State::Cancelled;
                job.job_settings_option = None;
                Ok(Output::Dropping(Dropping::Dropped(job.job_id.clone())))
            }
            Input::Interrupt(id) => {
                let Some(job) = self
                    .job_vector
                    .iter_mut()
                    .find(|job| &job.job_id == id && job.state == State::Recording)
                else {
                    return Ok(Output::Interrupting(Interrupting::NothingRecording));
                };
                job.state = State::Transcribing;
                Ok(Output::Interrupting(Interrupting::Interrupted(id.clone())))
            }
            Input::Requeue(id) => {
                let Some(job) = self.job_vector.iter_mut().find(|job| &job.job_id == id) else {
                    return Ok(Output::Requeueing(Requeueing::NoSuchJob(
                        signal_listener::NoSuchJob(id.clone()),
                    )));
                };
                if !job.terminal() {
                    return Ok(Output::Requeueing(Requeueing::InProgress(job.status())));
                }
                if matches!(job.audio, Audio::Erased) {
                    return Ok(Output::Requeueing(Requeueing::NoAudio(
                        signal_listener::NoAudio(id.clone()),
                    )));
                }
                job.state = State::Transcribing;
                job.delivery = self.configuration.retranscription_delivery.0.clone();
                job.handing_option = None;
                job.try_vector.clear();
                job.job_settings_option = Some(JobSettings::snapshot(
                    &self.configuration,
                    &job.backend_name_vector,
                ));
                Ok(Output::Requeueing(Requeueing::Requeued(id.clone())))
            }
            Input::Tries(id) => {
                let job = self
                    .job_vector
                    .iter()
                    .find(|job| &job.job_id == id)
                    .ok_or_else(|| Error::NoSuchJob(id.clone()))?;
                let settings = job
                    .job_settings_option
                    .as_ref()
                    .ok_or_else(|| Error::WrongState(id.clone()))?;
                Ok(Output::Trial(Trial_Data {
                    backend_vector: settings.backend_vector.clone(),
                    segmenting: settings.segmenting.clone(),
                    live_location_option: job.live_location_option.clone(),
                    stall: settings.stall,
                    reopenings: settings.reopenings,
                    term_vector: settings.term_vector.clone(),
                }))
            }
            Input::Record(result) => {
                let job = self
                    .job_vector
                    .iter_mut()
                    .find(|job| job.job_id == result.job_id)
                    .ok_or_else(|| Error::NoSuchJob(result.job_id.clone()))?;
                if job.state != State::Transcribing {
                    return Err(Error::WrongState(result.job_id.clone()));
                }
                match &result.hearing {
                    Hearing::Heard(heard) => {
                        job.transcript_vector.push(heard.transcript.clone());
                        job.try_vector = heard.try_vector.clone();
                        job.state = State::Waiting;
                    }
                    Hearing::Exhausted(tries) => {
                        job.try_vector = tries.clone();
                        job.state = State::Failed;
                        job.job_settings_option = None;
                    }
                }
                Ok(Output::Next(self.next()))
            }
            Input::Finish(finish) => {
                self.finish_claim(&finish.job_id, finish.handing.clone())?;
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
                        && let Audio::Kept(directory) = &job.audio
                    {
                        locations.push(AudioLocation {
                            directory: directory.clone(),
                            job_id: job.job_id.clone(),
                        });
                    }
                }
                self.job_vector.retain(|job| {
                    !job.terminal() || job.text().is_some() || matches!(job.audio, Audio::Kept(_))
                });
                Ok(Output::Pruned(locations))
            }
            Input::ForgetLive(id) => {
                if let Some(job) = self.job_vector.iter_mut().find(|job| &job.job_id == id) {
                    job.live_location_option = None;
                }
                Ok(Output::LiveForgotten)
            }
            Input::Forget(locations) => {
                for job in &mut self.job_vector {
                    if !job.terminal() {
                        continue;
                    }
                    if let Audio::Kept(directory) = &job.audio
                        && locations.iter().any(|location| {
                            location.job_id == job.job_id && &location.directory == directory
                        })
                    {
                        job.audio = Audio::Erased;
                    }
                }
                self.job_vector.retain(|job| {
                    !job.terminal() || job.text().is_some() || matches!(job.audio, Audio::Kept(_))
                });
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
                        Ok(Output::Applying(Applying::Applied(set.clone())))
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
            Input::Settings => Ok(Output::Configuration(self.configuration.clone())),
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
                    backend_name_vector: Vec::new(),
                    transcript_vector: Vec::new(),
                    try_vector: Vec::new(),
                    handing_option: Some(Handing::Kept),
                    audio: Audio::Erased,
                    live_location_option: None,
                    recording_settings: self.configuration.recording_settings.clone(),
                    imported_text: ImportedText(Some(import.text.clone())),
                    job_settings_option: None,
                });
                Ok(Output::Imported(id))
            }
            Input::Recover => {
                let mut hearing = Vec::new();
                // The saved claim may already have reached the desktop.
                if let Some(claim) = self.delivery_claim.0.clone() {
                    self.finish_claim(&claim, Handing::Kept)?;
                }
                for job in &mut self.job_vector {
                    if matches!(job.state, State::Recording | State::Transcribing) {
                        job.state = State::Transcribing;
                        hearing.push(job.job_id.clone());
                    }
                }
                Ok(Output::Recovered(Recovery {
                    hear: Hear(hearing),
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
