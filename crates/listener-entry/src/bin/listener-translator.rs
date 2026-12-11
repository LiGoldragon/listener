use listener_entry::ListenerTranslator;
use translator_serving::{TranslatorError, TranslatorRunning};

fn main() -> Result<(), TranslatorError> {
    match TranslatorRunning::run(ListenerTranslator)? {}
}
