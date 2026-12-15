//! The translator's readiness. The pair launcher starts the Nexus and the
//! translator together and tells neither when the other has bound. The Nexus
//! therefore begins nothing, neither its recovery nor its serving, until the
//! translator it is paired with listens on its public socket: it watches its
//! runtime directory, and at its start and after each entry made there it
//! reads the kernel's table of Unix sockets for a socket listening at that
//! path which the paired translator's process holds.
use listener_library::Detail;
use listener_place::StartFailure;
use rustix::fs::inotify;
use shared_translator::ProcessId;
use std::{
    io,
    mem::MaybeUninit,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::{Path, PathBuf},
};

/// The kernel's table of the Unix sockets of this network namespace.
const UNIX_SOCKET_TABLE: &str = "/proc/net/unix";
/// The kernel's directory of processes, each holding its open files in `fd`.
const PROCESSES: &str = "/proc";
const OPEN_FILES: &str = "fd";
/// How the kernel names an open socket: `socket:[<inode>]`.
const SOCKET_LINK_OPENING: &[u8] = b"socket:[";
const SOCKET_LINK_CLOSING: &[u8] = b"]";
/// `__SO_ACCEPTCON`, the flag the table shows for a socket that listens.
const LISTENING: u32 = 1 << 16;
/// Room for at least one event with the longest file name (a 16-byte header
/// and 256 bytes of name), after the reader aligns the buffer.
const EVENT_BUFFER_BYTES: usize = 4096;

/// The runtime directory, watched for the paired translator's public socket.
pub struct TranslatorWatch {
    directory_events: OwnedFd,
    socket: PathBuf,
    translator: ProcessId,
}

/// How a wait for the translator ends when it does not see it listen.
enum Unobserved {
    /// A read of the kernel's tables or of the watch failed.
    Unread(io::Error),
    /// The watch on the runtime directory ended: the directory was removed,
    /// moved or unmounted, and no entry made in it can be seen any more.
    Unwatched,
}
impl From<io::Error> for Unobserved {
    fn from(error: io::Error) -> Self {
        Self::Unread(error)
    }
}
impl From<rustix::io::Errno> for Unobserved {
    fn from(error: rustix::io::Errno) -> Self {
        Self::Unread(error.into())
    }
}
impl From<Unobserved> for StartFailure {
    fn from(unobserved: Unobserved) -> Self {
        match unobserved {
            Unobserved::Unread(error) => {
                StartFailure::TranslatorUnobservable(Detail(error.to_string()))
            }
            Unobserved::Unwatched => StartFailure::RuntimeUnwatched,
        }
    }
}

impl TranslatorWatch {
    /// Watches the directory of `socket` for entries made in it, and for its
    /// own end. A socket bound before the watch is seen by the first reading.
    pub fn arm(socket: &Path, translator: ProcessId) -> Result<Self, StartFailure> {
        let directory = socket
            .parent()
            .ok_or_else(|| Unobserved::from(io::Error::from(io::ErrorKind::InvalidInput)))?;
        let directory_events =
            inotify::init(inotify::CreateFlags::CLOEXEC).map_err(Unobserved::from)?;
        inotify::add_watch(
            &directory_events,
            directory,
            inotify::WatchFlags::CREATE
                | inotify::WatchFlags::MOVED_TO
                | inotify::WatchFlags::DELETE_SELF
                | inotify::WatchFlags::MOVE_SELF
                | inotify::WatchFlags::ONLYDIR,
        )
        .map_err(Unobserved::from)?;
        Ok(Self {
            directory_events,
            socket: socket.to_path_buf(),
            translator,
        })
    }

    /// Ends when the paired translator was seen listening, and only then.
    pub async fn listening(self) -> Result<(), StartFailure> {
        match tokio::task::spawn_blocking(move || self.wait()).await {
            Ok(waited) => waited.map_err(StartFailure::from),
            Err(joining) => Err(Unobserved::from(io::Error::other(joining)).into()),
        }
    }

    /// Reads at the start and again after each batch of events, until the
    /// socket listens. The translator binds its public socket, which listens
    /// at once, before its meta socket, so a reading that falls between the
    /// public socket's bind and its listen is followed by the meta socket's
    /// entry and a reading after it.
    fn wait(self) -> Result<(), Unobserved> {
        let mut buffer = [MaybeUninit::uninit(); EVENT_BUFFER_BYTES];
        let mut events = inotify::Reader::new(&self.directory_events, &mut buffer);
        let ending = inotify::ReadFlags::IGNORED
            | inotify::ReadFlags::DELETE_SELF
            | inotify::ReadFlags::MOVE_SELF
            | inotify::ReadFlags::UNMOUNT;
        while !self.translator_listens()? {
            loop {
                if events.next()?.events().intersects(ending) {
                    return Err(Unobserved::Unwatched);
                }
                if events.is_buffer_empty() {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Whether a socket listening at the path is held by the paired
    /// translator. A listener another process holds at the same path, such
    /// as a translator of an earlier pair, does not count.
    fn translator_listens(&self) -> io::Result<bool> {
        let table = UnixSocketTable::read()?;
        let mut listening = table.listening_at(&self.socket).peekable();
        if listening.peek().is_none() {
            return Ok(false);
        }
        let held = HeldSockets::read(&self.translator)?;
        Ok(listening.any(|inode| held.holds(inode)))
    }
}

/// The inodes of the sockets one process holds open.
struct HeldSockets(Vec<u64>);
impl HeldSockets {
    fn read(process: &ProcessId) -> io::Result<Self> {
        let directory = Path::new(PROCESSES)
            .join(process.0.to_string())
            .join(OPEN_FILES);
        let mut inodes = Vec::new();
        for entry in std::fs::read_dir(directory)? {
            // A descriptor closed between the listing and the reading is
            // not a socket the process holds.
            let Ok(target) = std::fs::read_link(entry?.path()) else {
                continue;
            };
            inodes.extend(SocketLink(target.as_os_str().as_bytes()).inode());
        }
        Ok(Self(inodes))
    }

    fn holds(&self, inode: u64) -> bool {
        self.0.contains(&inode)
    }
}

/// The target of an open file's link, which names a socket by its inode.
struct SocketLink<'link>(&'link [u8]);
impl SocketLink<'_> {
    fn inode(&self) -> Option<u64> {
        let inode = self
            .0
            .strip_prefix(SOCKET_LINK_OPENING)?
            .strip_suffix(SOCKET_LINK_CLOSING)?;
        std::str::from_utf8(inode).ok()?.parse().ok()
    }
}

/// The kernel's table of Unix sockets, as read at one moment. A row is one
/// line, so a socket whose path holds a newline is not found in it.
struct UnixSocketTable(Vec<u8>);
impl UnixSocketTable {
    fn read() -> io::Result<Self> {
        std::fs::read(UNIX_SOCKET_TABLE).map(Self)
    }

    /// The inodes of the sockets listening at `path`. The heading row parses
    /// as no row, since its flags are not a number.
    fn listening_at<'table>(
        &'table self,
        path: &'table Path,
    ) -> impl Iterator<Item = u64> + 'table {
        let path = path.as_os_str().as_bytes();
        self.0
            .split(|byte| *byte == b'\n')
            .filter_map(UnixSocketRow::parse)
            .filter(move |row| row.path == path && row.flags & LISTENING != 0)
            .map(|row| row.inode)
    }
}

/// One row of the table: `Num RefCount Protocol Flags Type St Inode`, each
/// field after one or more spaces, then, for a bound socket, one space and
/// its path to the end of the row.
struct UnixSocketRow<'table> {
    flags: u32,
    inode: u64,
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
        let [_, _, _, flags, _, _, inode] = fields;
        let flags = u32::from_str_radix(std::str::from_utf8(flags).ok()?, 16).ok()?;
        let inode = std::str::from_utf8(inode).ok()?.parse().ok()?;
        Some(Self {
            flags,
            inode,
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
0000000000000000: 00000002 00000000 00010000 0001 01 4244 /run/user/1001/a b/listener-translator.sock\n\
0000000000000000: 00000002 00000000 00010000 0001 01  4245 /run/user/1001/listener/listener-translator.sock\n";

    fn table() -> UnixSocketTable {
        UnixSocketTable(TABLE.to_vec())
    }

    fn listening(path: &str) -> Vec<u64> {
        table().listening_at(Path::new(path)).collect()
    }

    #[test]
    fn every_listening_socket_at_the_path_is_found_by_its_inode() {
        assert_eq!(
            listening("/run/user/1001/listener/listener-translator.sock"),
            [4242, 4245]
        );
    }

    #[test]
    fn a_bound_socket_that_does_not_listen_is_not_found() {
        assert!(listening("/run/user/1001/listener/listener-meta-translator.sock").is_empty());
    }

    #[test]
    fn a_path_is_matched_whole() {
        assert!(listening("/listener-translator.sock").is_empty());
        assert_eq!(
            listening("/run/user/1001/a b/listener-translator.sock"),
            [4244]
        );
    }

    #[test]
    fn an_absent_socket_is_not_found() {
        assert!(listening("/run/user/1001/other/listener-translator.sock").is_empty());
    }

    #[test]
    fn a_socket_link_names_its_inode_and_no_other_link_does() {
        assert_eq!(SocketLink(b"socket:[4242]").inode(), Some(4242));
        assert_eq!(SocketLink(b"pipe:[4242]").inode(), None);
        assert_eq!(SocketLink(b"/dev/null").inode(), None);
    }

    #[test]
    fn this_process_holds_a_socket_it_listens_on() {
        let directory = std::env::temp_dir().join(format!("readiness-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("listener-translator.sock");
        let _ = std::fs::remove_file(&path);
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let inode = UnixSocketTable::read()
            .unwrap()
            .listening_at(&path)
            .next()
            .unwrap();
        let held = HeldSockets::read(&ProcessId(i64::from(std::process::id()))).unwrap();
        assert!(held.holds(inode));
        drop(listener);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// A runtime directory of its own, and the translator socket's path in it.
    fn runtime(name: &str) -> (PathBuf, PathBuf) {
        let directory =
            std::env::temp_dir().join(format!("readiness-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let socket = directory.join("listener-translator.sock");
        (directory, socket)
    }

    fn this_process() -> ProcessId {
        ProcessId(i64::from(std::process::id()))
    }

    #[test]
    fn the_paired_translator_listening_ends_the_wait() {
        let (directory, socket) = runtime("paired");
        let watch = TranslatorWatch::arm(&socket, this_process()).ok().unwrap();
        let binding = socket.clone();
        let binder = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let listener = std::os::unix::net::UnixListener::bind(&binding).unwrap();
            // The translator binds its meta socket after its public one, so a
            // reading between the public socket's bind and its listen is
            // followed by one more entry and one more reading.
            std::os::unix::net::UnixListener::bind(binding.with_file_name("meta.sock")).unwrap();
            listener
        });
        assert!(watch.wait().is_ok());
        drop(binder.join().unwrap());
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn a_listener_another_process_holds_at_the_path_does_not_end_the_wait() {
        let (directory, socket) = runtime("foreign");
        let mut other = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let watch = TranslatorWatch::arm(&socket, ProcessId(i64::from(other.id())))
            .ok()
            .unwrap();
        let (from, to) = (directory.clone(), directory.with_extension("moved"));
        let mover = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            // An entry made in the directory is read again, and still shows
            // no listener of the paired process.
            std::fs::File::create(from.join("other-entry")).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
            std::fs::rename(&from, &to).unwrap();
            to
        });
        // This process listens at the path, the paired one does not: only the
        // loss of the directory ends the wait.
        assert!(matches!(watch.wait(), Err(Unobserved::Unwatched)));
        let moved = mover.join().unwrap();
        drop(listener);
        other.kill().unwrap();
        other.wait().unwrap();
        std::fs::remove_dir_all(&moved).unwrap();
    }

    #[test]
    fn the_loss_of_the_watched_directory_fails_the_wait() {
        let (directory, socket) = runtime("lost");
        let watch = TranslatorWatch::arm(&socket, this_process()).ok().unwrap();
        let remover = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::remove_dir(&directory).unwrap();
        });
        assert!(matches!(watch.wait(), Err(Unobserved::Unwatched)));
        remover.join().unwrap();
    }

    #[test]
    fn a_directory_that_is_moved_fails_the_wait() {
        let (directory, socket) = runtime("moved");
        let moved = directory.with_extension("moved");
        let watch = TranslatorWatch::arm(&socket, this_process()).ok().unwrap();
        let (from, to) = (directory.clone(), moved.clone());
        let mover = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::rename(from, to).unwrap();
        });
        assert!(matches!(watch.wait(), Err(Unobserved::Unwatched)));
        mover.join().unwrap();
        std::fs::remove_dir_all(&moved).unwrap();
    }

    #[test]
    fn a_directory_that_is_not_there_is_not_watched() {
        let (directory, socket) = runtime("absent");
        std::fs::remove_dir(&directory).unwrap();
        assert!(TranslatorWatch::arm(&socket, this_process()).is_err());
    }

    #[test]
    fn a_translator_whose_files_cannot_be_read_fails_the_wait() {
        let (directory, socket) = runtime("unread");
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        // No process has this number, so its open files are unreadable.
        let watch = TranslatorWatch::arm(&socket, ProcessId(i64::from(i32::MAX)))
            .ok()
            .unwrap();
        assert!(matches!(watch.wait(), Err(Unobserved::Unread(_))));
        drop(listener);
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
