//! How each emission is made, and its outcome.
use crate::{Emission, Hearing_Data, Outcome};
use listener_library::{Detail, Failure, Seconds};
use nexus::Unobserved;
use std::{future::Future, time::Duration};
use translator_contract::ProcessCallable;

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
                    .map_or_else(Hearing_Data::Failure, Hearing_Data::HeardText),
            ),
            Self::Paste(paste) => Outcome::Pasting(paste.run()),
            Self::Copy(copy) => Outcome::Copying(copy.run()),
            Self::Notify(notify) => {
                if let Err(error) = notify.run() {
                    eprintln!("a notice was not shown: {error}");
                }
                Outcome::Notified
            }
            Self::NotifyTruncatedStore(store) => match crate::desktop::truncated_store(store) {
                Ok(()) => Outcome::StartupNotice(crate::StartupNotice_Data::Shown),
                Err(error) => {
                    eprintln!("the startup notice was not shown: {error}");
                    Outcome::StartupNotice(crate::StartupNotice_Data::Unshown)
                }
            },
        })
    }
}
