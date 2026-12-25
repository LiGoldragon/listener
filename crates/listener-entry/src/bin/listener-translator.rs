use listener_emission::Words;
use listener_entry::ListenerTranslator;
use std::error::Error;
use translator_serving::TranslatorRunning;

/// Serves with the words its one argument names, and not without them.
fn main() -> Result<(), Box<dyn Error>> {
    Words::of_process()?;
    match TranslatorRunning::run(ListenerTranslator)? {}
}
