//! The translator's readiness. The pair launcher starts the Nexus and the
//! translator together and tells neither when the other has bound, so the
//! Nexus watches its runtime directory and holds every emission, recovery's
//! among them, until the translator's public socket listens.
use listener_library::Detail;
use listener_place::StartFailure;
use rustix::fs::inotify;
use std::{
    io,
    mem::MaybeUninit,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::{Path, PathBuf},
};
use tokio::sync::{mpsc, watch};

/// The kernel's table of the Unix sockets of this network namespace.
const UNIX_SOCKET_TABLE: &str = "/proc/net/unix";
/// `__SO_ACCEPTCON`, the flag the table shows for a socket that listens.
const LISTENING: u32 = 1 << 16;
/// Room for at least one event with the longest file name (a 16-byte header
/// and 256 bytes of name), after the reader aligns the buffer.
const EVENT_BUFFER_BYTES: usize = 4096;

/// Whether the translator's public socket listens. Every emission awaits it
/// before its timer starts.
#[derive(Clone)]
pub struct TranslatorReadiness(watch::Receiver<bool>);
impl TranslatorReadiness {
    pub async fn listening(&self) {
        let mut readiness = self.0.clone();
        // A watcher that ends without seeing the translator has failed the
        // start, and the Nexus ends with it.
        let _ = readiness.wait_for(|listening| *listening).await;
    }
}

/// The runtime directory, watched for the translator's public socket.
pub struct TranslatorWatch {
    directory_events: OwnedFd,
    socket: PathBuf,
}
impl TranslatorWatch {
    /// Watches the directory of `socket` for entries made in it. A socket
    /// bound before the watch is seen by the first reading of the table.
    pub fn arm(socket: &Path) -> io::Result<Self> {
        let directory = socket
            .parent()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        let directory_events = inotify::init(inotify::CreateFlags::CLOEXEC)?;
        inotify::add_watch(
            &directory_events,
            directory,
            inotify::WatchFlags::CREATE
                | inotify::WatchFlags::MOVED_TO
                | inotify::WatchFlags::ONLYDIR,
        )?;
        Ok(Self {
            directory_events,
            socket: socket.to_path_buf(),
        })
    }

    /// Watches on a thread of its own. A watch that fails is sent to
    /// `failed`, which ends the start.
    pub fn spawn(self, failed: mpsc::UnboundedSender<StartFailure>) -> TranslatorReadiness {
        let (ready, readiness) = watch::channel(false);
        std::thread::spawn(move || match self.wait() {
            Ok(()) => {
                let _ = ready.send(true);
            }
            Err(error) => {
                let _ = failed.send(StartFailure::TranslatorUnobservable(Detail(
                    error.to_string(),
                )));
            }
        });
        TranslatorReadiness(readiness)
    }

    /// Reads the table at the start and again after each batch of entries
    /// made in the directory, until the socket listens. The translator binds
    /// its public socket, which listens at once, before its meta socket, so a
    /// reading that falls between the public socket's bind and its listen is
    /// followed by the meta socket's entry and a reading after it.
    fn wait(self) -> io::Result<()> {
        let mut buffer = [MaybeUninit::uninit(); EVENT_BUFFER_BYTES];
        let mut events = inotify::Reader::new(&self.directory_events, &mut buffer);
        while !UnixSocketTable::read()?.listens(&self.socket) {
            events.next()?;
            while !events.is_buffer_empty() {
                events.next()?;
            }
        }
        Ok(())
    }
}

/// The kernel's table of Unix sockets, as read at one moment.
struct UnixSocketTable(Vec<u8>);
impl UnixSocketTable {
    fn read() -> io::Result<Self> {
        std::fs::read(UNIX_SOCKET_TABLE).map(Self)
    }

    /// Whether a socket bound at `path` listens. The heading row parses as no
    /// row, since its flags are not a number.
    fn listens(&self, path: &Path) -> bool {
        let path = path.as_os_str().as_bytes();
        self.0
            .split(|byte| *byte == b'\n')
            .filter_map(UnixSocketRow::parse)
            .any(|row| row.path == path && row.flags & LISTENING != 0)
    }
}

/// One row of the table: `Num RefCount Protocol Flags Type St Inode`, each
/// field after one or more spaces, then, for a bound socket, one space and
/// its path to the end of the row.
struct UnixSocketRow<'table> {
    flags: u32,
    path: &'table [u8],
}
impl<'table> UnixSocketRow<'table> {
    fn parse(row: &'table [u8]) -> Option<Self> {
        let mut rest = row;
        let mut fields: [&[u8]; 7] = [&[]; 7];
        for field in &mut fields {
            let start = rest.trim_ascii_start();
            let end = start
                .iter()
                .position(|byte| *byte == b' ')
                .unwrap_or(start.len());
            let (value, after) = start.split_at(end);
            *field = value;
            rest = after;
        }
        let [_, _, _, flags, _, _, _] = fields;
        let flags = u32::from_str_radix(std::str::from_utf8(flags).ok()?, 16).ok()?;
        Some(Self {
            flags,
            path: rest.strip_prefix(b" ").unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &[u8] = b"Num       RefCount Protocol Flags    Type St Inode Path\n\
0000000000000000: 00000002 00000000 00010000 0001 01 4242 /run/user/1001/listener/listener-translator.sock\n\
0000000000000000: 00000002 00000000 00000000 0001 01 4243 /run/user/1001/listener/listener-meta-translator.sock\n\
0000000000000000: 00000003 00000000 00000000 0001 03 44105\n\
0000000000000000: 00000002 00000000 00010000 0001 01 4244 /run/user/1001/a b/listener-translator.sock\n";

    fn table() -> UnixSocketTable {
        UnixSocketTable(TABLE.to_vec())
    }

    #[test]
    fn a_listening_socket_is_found_at_its_path() {
        assert!(table().listens(Path::new(
            "/run/user/1001/listener/listener-translator.sock"
        )));
    }

    #[test]
    fn a_bound_socket_that_does_not_listen_is_not_ready() {
        assert!(!table().listens(Path::new(
            "/run/user/1001/listener/listener-meta-translator.sock"
        )));
    }

    #[test]
    fn a_path_is_matched_whole() {
        assert!(!table().listens(Path::new("/listener-translator.sock")));
        assert!(table().listens(Path::new("/run/user/1001/a b/listener-translator.sock")));
    }

    #[test]
    fn an_absent_socket_is_not_ready() {
        assert!(!table().listens(Path::new("/run/user/1001/other/listener-translator.sock")));
    }
}
