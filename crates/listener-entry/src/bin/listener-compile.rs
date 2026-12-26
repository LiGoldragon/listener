//! Before the first start: the programs, from their datom.
use calling::Compiling;
use calls::PROGRAMS;
use listener_emission::Programs;

fn main() -> std::io::Result<()> {
    PROGRAMS.compile::<Programs>("programs.datom")
}
