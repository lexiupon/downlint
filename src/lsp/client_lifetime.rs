//! An LSP client can disappear before `initialize` returns. The request loop
//! cannot observe stdin EOF while indexing (or while joining a reindexer).
//! Monitor the client's advertised `processId` independently of that loop.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// Dropping the sender stops the monitor on normal shutdown or reinitialization.
/// Missing/null/invalid PIDs leave the usual stdio lifecycle unchanged.
pub(super) fn watch(pid: Option<i64>) -> Option<mpsc::Sender<()>> {
    let pid = i32::try_from(pid?).ok().filter(|pid| *pid > 0)?;
    let (stop, rx) = mpsc::channel();
    let mut gone = client_gone(pid)?;
    std::thread::spawn(move || {
        loop {
            if gone() {
                // This stdio server is a dedicated process. No client remains
                // to consume a response; do not wait for outstanding indexing.
                std::process::exit(1);
            }
            if rx.recv_timeout(Duration::from_millis(250)) != Err(RecvTimeoutError::Timeout) {
                return;
            }
        }
    });
    Some(stop)
}

#[cfg(unix)]
fn client_gone(pid: i32) -> Option<impl FnMut() -> bool> {
    use rustix::process::{Pid, test_kill_process};
    let pid = Pid::from_raw(pid)?;
    // Signal 0 only probes existence. EPERM is not evidence of death.
    Some(move || test_kill_process(pid) == Err(rustix::io::Errno::SRCH))
}

#[cfg(windows)]
fn client_gone(pid: i32) -> Option<impl FnMut() -> bool> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    // SAFETY: request only wait access to this PID; take ownership once.
    let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid as u32) };
    let handle = if raw.is_null() {
        if std::io::Error::last_os_error().raw_os_error() != Some(ERROR_INVALID_PARAMETER as i32) {
            return None;
        }
        None // No such PID, even before we obtained a handle.
    } else {
        Some(unsafe { OwnedHandle::from_raw_handle(raw) })
    };
    Some(move || {
        handle.as_ref().is_none_or(|h| {
            // SAFETY: h owns the process handle for the duration of this probe.
            unsafe { WaitForSingleObject(h.as_raw_handle(), 0) == WAIT_OBJECT_0 }
        })
    })
}

#[cfg(not(any(unix, windows)))]
fn client_gone(_: i32) -> Option<fn() -> bool> {
    None
}
