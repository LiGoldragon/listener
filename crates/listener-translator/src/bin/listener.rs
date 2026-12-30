//! `listener <socket> <datom>`: writes one datom to a socket of the place, and
//! prints each answer as it comes. It is the `say` of the translator's
//! repository, whose own the build of this one does not make.
use std::{env, io};
use translator_contract::{CLASSIC_STOCK_LIMITS, Connection, FirstAnswer};

fn main() -> io::Result<()> {
    let [_, socket, datom] = env::args()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| io::Error::other("listener <socket> <datom>"))?;
    let stream = Connection::connect(socket, FirstAnswer::Configured, CLASSIC_STOCK_LIMITS)?;
    stream.submit_text(&datom)?;
    stream.copy_text_answers(io::stdout())?;
    println!();
    Ok(())
}
