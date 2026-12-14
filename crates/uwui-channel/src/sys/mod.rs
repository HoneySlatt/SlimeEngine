//! The system's side of the channel: a program's socket or pipe, a connection's stream, and the
//! peer that the system names (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
//!
//! Each platform gives the same items:
//!
//! - `Stream`, a connection, which reads and writes, and whose clone reads while another writes:
//!   `connect`, `try_clone`, `shutdown`, which ends the reads and writes of every clone at once,
//!   `set_read_timeout` and `peer`.
//! - `Socket`, where a program listens: `bind` makes it and the `Place` that keeps its name while
//!   the program listens, `accept` gives the next connection.
//! - `user`, the program's own user, and `find`, the programs of the user's that listen.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::{Place, Socket, Stream, User, find, user};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::{Place, Socket, Stream, User, find, user};

#[cfg(not(any(target_os = "linux", windows)))]
mod unsupported;
#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) use unsupported::{Place, Socket, Stream, User, find, user};

/// The other end of a connection, as the system names it: its user, and its process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Peer {
    pub(crate) user: User,
    pub(crate) process: u32,
}

/// A program that listens, as `find` reads it from its socket's or its pipe's name.
pub(crate) struct Listening {
    pub(crate) address: String,
    pub(crate) program: String,
    pub(crate) process: u32,
}

/// The most bytes of a program's name in its socket's or its pipe's name: a Unix socket's path
/// holds at most 107 bytes on Linux, of which the user's runtime folder takes 20 or so.
const MOST_NAME: usize = 40;

/// How many listeners a process may open at once, each at a name of its own.
pub(crate) const MOST_LISTENERS: u32 = 64;

/// The name of the socket or the pipe of `program`, of the process `process`: the program's name,
/// each character but an ASCII letter, a digit, `.` or `_` written `-`, cut to 40 bytes, then
/// `-` and the process's number: `my-game-4242`; then, for the process's listener after its
/// first, numbered `instance` from 1, `.` and that number: `my-game-4242.1`.
pub(crate) fn stem(program: &str, process: u32, instance: u32) -> String {
    let mut name: String = program
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .take(MOST_NAME)
        .collect();
    if name.is_empty() {
        name.push_str("program");
    }
    if instance == 0 {
        format!("{name}-{process}")
    } else {
        format!("{name}-{process}.{instance}")
    }
}

/// The program's name and its process's number that `stem` wrote, if it reads so.
pub(crate) fn read_stem(stem: &str) -> Option<(String, u32)> {
    let (name, process) = stem.rsplit_once('-')?;
    let process = process
        .split_once('.')
        .map_or(process, |(process, _)| process);
    Some((name.to_owned(), process.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_program_s_written_plainly_then_its_process() {
        assert_eq!(stem("my game", 4242, 0), "my-game-4242");
        assert_eq!(stem("my game", 4242, 3), "my-game-4242.3");
        assert_eq!(stem("the tests' game/2", 7, 0), "the-tests--game-2-7");
        assert_eq!(stem("", 1, 0), "program-1");
        assert_eq!(stem(&"é".repeat(60), 1, 0).len(), MOST_NAME + 2);
        assert_eq!(
            read_stem("my-game-4242"),
            Some(("my-game".to_owned(), 4242))
        );
        assert_eq!(read_stem("v1.2-4242.3"), Some(("v1.2".to_owned(), 4242)));
        assert_eq!(read_stem("game"), None);
        assert_eq!(read_stem("game-x"), None);
    }
}
