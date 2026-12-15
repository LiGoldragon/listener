//! Listener's process adapters: the shared translator's Listener, and the
//! launch the Nexus is started from.
#![forbid(unsafe_code)]

use listener_library::Detail;
use listener_place::StartFailure;
use listener_wire::ListenerNexus;
use translator_serving::{Translating, Translator};

/// The shared translator serves Listener's two calls and its native
/// emissions; this names them.
pub struct ListenerTranslator;

impl Translator for ListenerTranslator {
    type Component = ListenerNexus;
}

impl Translating for ListenerTranslator {
    type PublicCall = listener_wire::public_call::Input;
    type MetaCall = listener_wire::meta_call::Input;
    type Emission = listener_emission::Emission;
}

/// The launch read from the one datom argument; a launch that cannot be
/// read is a typed start failure, printed as its datom.
pub trait ReadingLaunch: Sized {
    fn read_launch() -> Result<Self, StartFailure>;
}
impl<T: datom_codec::Composing> ReadingLaunch for T {
    fn read_launch() -> Result<T, StartFailure> {
        use datom_codec::{Actualizing, Budget, Potential};
        let mut arguments = std::env::args_os().skip(1);
        let (Some(argument), None) = (arguments.next(), arguments.next()) else {
            return Err(StartFailure::StartupUnreadable);
        };
        let source = argument.into_string().map_err(|argument| {
            StartFailure::StartupInvalid(Detail(argument.to_string_lossy().into_owned()))
        })?;
        let steps = source.len().saturating_add(1);
        let mut budget = Budget {
            remaining: i64::try_from(steps)
                .map_err(|error| StartFailure::StartupInvalid(Detail(error.to_string())))?,
            reader: protos::ReaderBudget::try_from(steps)
                .map_err(|error| StartFailure::StartupInvalid(Detail(format!("{error:?}"))))?,
            depth: 0,
            maximum_depth: signal::MAXIMUM_SIGNAL_DEPTH as i64,
        };
        Potential::<T>::from(source)
            .actualize(&mut budget)
            .map_err(|error| StartFailure::StartupInvalid(Detail(format!("{error:?}"))))
    }
}
