use listener_wire::ListenerNexus;
use translator_client::{TextCommand, TextInvocation, TextLane};

fn main() -> std::process::ExitCode {
    TextInvocation::run::<ListenerNexus>(TextLane::PublicText, std::env::args().skip(1))
}
