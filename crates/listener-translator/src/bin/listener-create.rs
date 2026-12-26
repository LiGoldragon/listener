//! Before the first start: the store, from the datom of its configuration.
use listener_library::Configuration;
use listener_memory::{CreatingMemory, MemoryDefinition, STORE};
use std::{error::Error, fs, io};
use translator::Worded;

fn main() -> Result<(), Box<dyn Error>> {
    let configuration = Configuration::read(&fs::read_to_string("configuration.datom")?)
        .map_err(|error| io::Error::other(error.word()))?;
    MemoryDefinition { path: STORE.into() }.create(configuration)?;
    Ok(())
}
