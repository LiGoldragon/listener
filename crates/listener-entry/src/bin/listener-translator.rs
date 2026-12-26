use calling::Translating;
use calls::{PROGRAMS, Resting, Serving, TUNING};
use listener_emission::{Programs, Words};
use listener_entry::ListenerTranslator;
use std::error::Error;
use translator_serving::TranslatorRunning;

/// Serves with the words its one argument names, and not without them, nor
/// without its programs.
fn main() -> Result<(), Box<dyn Error>> {
    Words::of_process()?;
    PROGRAMS.read::<Programs>()?;
    TUNING.serve(|stream| stream.tune::<Programs>())?;
    match TranslatorRunning::run(ListenerTranslator)? {}
}
