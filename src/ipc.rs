//! The daemon's trigger socket: `summon trigger` asks the running daemon to listen.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

const MESSAGE: &str = "trigger\n";
const READ_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    #[error("the summon daemon is already running")]
    AlreadyRunning,
    #[error(
        "the summon daemon is not running or still starting (try `systemctl --user start summon`)"
    )]
    NotRunning,
    #[error("socket {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

/// `$XDG_RUNTIME_DIR/summon.sock`; `None` if the variable is unset or relative.
pub fn socket_path() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    dir.is_absolute().then(|| dir.join("summon.sock"))
}

/// Listens on `path`, replacing a socket left behind by a daemon that was killed.
pub fn bind(path: &Path) -> Result<UnixListener, IpcError> {
    let error = |source| IpcError::Io {
        path: path.to_owned(),
        source,
    };
    // The probe sends nothing, so the running daemon ignores it.
    match UnixStream::connect(path) {
        Ok(_) => return Err(IpcError::AlreadyRunning),
        Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
            fs::remove_file(path).map_err(error)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(error(e)),
    }
    UnixListener::bind(path).map_err(error)
}

/// Asks the daemon on `path` to listen for one command. There is no reply.
pub fn send_trigger(path: &Path) -> Result<(), IpcError> {
    let error = |source: io::Error| match source.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => IpcError::NotRunning,
        _ => IpcError::Io {
            path: path.to_owned(),
            source,
        },
    };
    let mut stream = UnixStream::connect(path).map_err(error)?;
    stream.write_all(MESSAGE.as_bytes()).map_err(error)
}

/// Blocks until a client sends a trigger. Other clients are ignored.
pub fn wait_for_trigger(listener: &UnixListener) -> io::Result<()> {
    loop {
        let (stream, _) = listener.accept()?;
        if is_trigger(stream) {
            return Ok(());
        }
    }
}

fn is_trigger(stream: UnixStream) -> bool {
    if stream.set_read_timeout(Some(READ_TIMEOUT)).is_err() {
        return false;
    }
    let mut line = String::new();
    let limit = MESSAGE.len() as u64;
    BufReader::new(stream.take(limit))
        .read_line(&mut line)
        .is_ok()
        && line == MESSAGE
}

/// Accepts every queued connection without blocking; true if any of them is a trigger.
pub fn poll_trigger(listener: &UnixListener) -> io::Result<bool> {
    listener.set_nonblocking(true)?;
    let mut found = false;
    let polled = loop {
        match listener.accept() {
            Ok((stream, _)) => found |= is_trigger(stream),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break Ok(found),
            Err(e) => break Err(e),
        }
    };
    listener.set_nonblocking(false)?;
    polled
}

/// Drops every connection already queued, so stale triggers are not replayed.
pub fn discard_pending(listener: &UnixListener) -> io::Result<()> {
    listener.set_nonblocking(true)?;
    let drained = loop {
        match listener.accept() {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break Ok(()),
            Err(e) => break Err(e),
        }
    };
    listener.set_nonblocking(false)?;
    drained
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_socket(name: &str) -> (TempDir, PathBuf) {
        let dir = std::env::temp_dir().join(format!("summon-ipc-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("summon.sock");
        (TempDir(dir), path)
    }

    /// Whether a connection is queued, without blocking.
    fn has_pending(listener: &UnixListener) -> bool {
        listener.set_nonblocking(true).unwrap();
        let pending = listener.accept().is_ok();
        listener.set_nonblocking(false).unwrap();
        pending
    }

    #[test]
    fn a_trigger_reaches_the_daemon() {
        let (_dir, path) = temp_socket("trip");
        let listener = bind(&path).unwrap();
        send_trigger(&path).unwrap();
        wait_for_trigger(&listener).unwrap();
        assert!(!has_pending(&listener));
    }

    #[test]
    fn a_queued_trigger_is_polled() {
        let (_dir, path) = temp_socket("poll");
        let listener = bind(&path).unwrap();
        send_trigger(&path).unwrap();
        assert!(poll_trigger(&listener).unwrap());
        assert!(!has_pending(&listener));
        send_trigger(&path).unwrap();
        wait_for_trigger(&listener).unwrap();
    }

    #[test]
    fn polling_with_nothing_queued_is_false() {
        let (_dir, path) = temp_socket("poll-empty");
        let listener = bind(&path).unwrap();
        assert!(!poll_trigger(&listener).unwrap());
        send_trigger(&path).unwrap();
        wait_for_trigger(&listener).unwrap();
    }

    #[test]
    fn junk_clients_do_not_stop() {
        let (_dir, path) = temp_socket("poll-junk");
        let listener = bind(&path).unwrap();
        let mut junk = UnixStream::connect(&path).unwrap();
        junk.write_all(b"hello\n").unwrap();
        assert!(!poll_trigger(&listener).unwrap());
        send_trigger(&path).unwrap();
        wait_for_trigger(&listener).unwrap();
    }

    #[test]
    fn a_stale_socket_is_replaced() {
        let (_dir, path) = temp_socket("stale");
        drop(bind(&path).unwrap());
        assert!(path.exists());
        let listener = bind(&path).unwrap();
        send_trigger(&path).unwrap();
        wait_for_trigger(&listener).unwrap();
    }

    #[test]
    fn a_second_bind_fails_without_triggering() {
        let (_dir, path) = temp_socket("second");
        let listener = bind(&path).unwrap();
        assert!(matches!(bind(&path), Err(IpcError::AlreadyRunning)));
        let (probe, _) = listener.accept().unwrap();
        assert!(!is_trigger(probe));
    }

    #[test]
    fn junk_and_silent_clients_are_ignored() {
        let (_dir, path) = temp_socket("junk");
        let listener = bind(&path).unwrap();
        let mut junk = UnixStream::connect(&path).unwrap();
        junk.write_all(b"open firefox\n").unwrap();
        let _silent = UnixStream::connect(&path).unwrap();
        send_trigger(&path).unwrap();
        wait_for_trigger(&listener).unwrap();
        assert!(!has_pending(&listener));
    }

    #[test]
    fn pending_triggers_are_discarded() {
        let (_dir, path) = temp_socket("discard");
        let listener = bind(&path).unwrap();
        send_trigger(&path).unwrap();
        send_trigger(&path).unwrap();
        discard_pending(&listener).unwrap();
        assert!(!has_pending(&listener));
    }

    #[test]
    fn sending_without_a_daemon_fails() {
        let (_dir, path) = temp_socket("none");
        assert!(matches!(send_trigger(&path), Err(IpcError::NotRunning)));
        drop(bind(&path).unwrap());
        assert!(matches!(send_trigger(&path), Err(IpcError::NotRunning)));
    }
}
