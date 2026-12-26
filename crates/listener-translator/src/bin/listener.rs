//! `listener <socket> <datom>`: writes one datom to a socket of the place, and
//! prints each answer as it comes. It is the `say` of the translator's
//! repository, whose own the build of this one does not make.
use std::{
    env,
    io::{self, Write, copy, stdout},
    net::Shutdown,
    os::unix::net::UnixStream,
};

fn main() -> io::Result<()> {
    let [_, socket, datom] = env::args()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| io::Error::other("listener <socket> <datom>"))?;
    let mut stream = UnixStream::connect(socket)?;
    stream.write_all(datom.as_bytes())?;
    stream.shutdown(Shutdown::Write)?;
    if copy(&mut stream, &mut stdout())? == 0 {
        return Err(io::Error::other("no answer came"));
    }
    println!();
    Ok(())
}
