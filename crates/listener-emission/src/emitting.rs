//! How each emission is made, and its outcome.
use crate::{
    Copying_Data, Emission, Hearing_Data, Notifying_Data, Outcome, Pasting_Data, desktop::Giving,
};
use listener_library::{Detail, Failure, Seconds};
use nexus::Unobserved;
use std::{future::Future, time::Duration};

/// The time some seconds are; the settings are checked before the Nexus keeps
/// them.
pub trait Bounding {
    fn bound(self) -> Duration;
}
impl Bounding for Seconds {
    fn bound(self) -> Duration {
        Duration::from_secs(u64::try_from(self.0).unwrap_or_default())
    }
}

/// A body is driven to its end on a runtime built for the one emission.
pub trait Driving<Success>: Future<Output = Result<Success, Failure>> + Sized {
    fn driven(self) -> Result<Success, Failure>;
}
impl<Success, Body: Future<Output = Result<Success, Failure>>> Driving<Success> for Body {
    fn driven(self) -> Result<Success, Failure> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| Failure::RuntimeUnbuilt(Detail(error.to_string())))?;
        runtime.block_on(self)
    }
}

impl translator_contract::Emittable for Emission {
    type Outcome = Outcome;

    fn emit(&self) -> Result<Outcome, Unobserved> {
        Ok(match self {
            Self::Hear(hear) => Outcome::Hearing(
                hear.hear()
                    .map_or_else(Hearing_Data::Failure, Hearing_Data::Text),
            ),
            Self::Paste(paste) => Outcome::Pasting(
                paste
                    .program
                    .give(&paste.text, paste.desktop_deadline)?
                    .map_or(Pasting_Data::Pasted, Pasting_Data::Failure),
            ),
            Self::Copy(copy) => Outcome::Copying(
                copy.program
                    .give(&copy.text, copy.desktop_deadline)?
                    .map_or(Copying_Data::Copied, Copying_Data::Failure),
            ),
            Self::Notify(notify) => Outcome::Notifying(
                notify
                    .show()
                    .driven()
                    .map_or_else(Notifying_Data::Failure, |()| Notifying_Data::Notified),
            ),
        })
    }
}
