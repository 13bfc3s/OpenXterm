//! Quitting cleanly when the system asks: SIGTERM (`kill`, shutdown),
//! SIGHUP (logout, a closed controlling terminal) and SIGINT (Ctrl+C in the
//! terminal OpenXterm was started from).
//!
//! These used to end the process on the spot, so nothing of its exit ran:
//! shared SSH connections, which detach to outlive their parent, stayed
//! signed in and were reused by the next OpenXterm. Now they ask the window
//! to quit, the same way the Quit command does but without the question,
//! since nobody is there to answer it.
//!
//! A handler, not a blocked signal and a waiting thread: a blocked mask is
//! inherited by every shell and `ssh` the app starts and survives `exec`, so
//! Ctrl+C would stop reaching programs in a local terminal. A handler is
//! reset to the default in each child at `exec`. All it does is set a flag
//! and write one byte to a pipe; a thread waiting on the pipe wakes the UI.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::OnceLock;

static REQUESTED: AtomicBool = AtomicBool::new(false);
static WAKE_FD: AtomicI32 = AtomicI32::new(-1);
static CONTEXT: OnceLock<eframe::egui::Context> = OnceLock::new();

extern "C" fn on_signal(_signal: libc::c_int) {
    REQUESTED.store(true, Ordering::SeqCst);
    let fd = WAKE_FD.load(Ordering::SeqCst);
    if fd >= 0 {
        // SAFETY: write(2) is async-signal-safe; the buffer is a static byte.
        unsafe {
            libc::write(fd, b"q".as_ptr().cast(), 1);
        }
    }
}

/// Install the handlers. Call once, before the window opens.
pub fn install() {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: pipe(2) fills two descriptors on success; on failure nothing
    // is installed and the signals keep their default action.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return;
    }
    // Close-on-exec, so no child inherits either end.
    for fd in fds {
        // SAFETY: fcntl on descriptors this function just created.
        unsafe {
            libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        }
    }
    WAKE_FD.store(fds[1], Ordering::SeqCst);
    let read_fd = fds[0];
    std::thread::spawn(move || {
        let mut byte = 0u8;
        loop {
            // SAFETY: reads one byte into a local from a descriptor this
            // thread owns.
            let read = unsafe { libc::read(read_fd, (&mut byte as *mut u8).cast(), 1) };
            if read <= 0 {
                return;
            }
            if let Some(context) = CONTEXT.get() {
                context.request_repaint();
            }
        }
    });
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: a zeroed sigaction with a valid handler and an empty mask
        // is a well-formed argument; the handler only touches atomics and
        // calls write(2).
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_signal as *const () as usize;
            libc::sigemptyset(&mut action.sa_mask);
            action.sa_flags = libc::SA_RESTART;
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

/// Give the waker the window's context, once it exists.
pub fn attach(context: &eframe::egui::Context) {
    let _ = CONTEXT.set(context.clone());
}

/// Whether a quit signal has arrived. Checked each frame.
pub fn requested() -> bool {
    REQUESTED.load(Ordering::SeqCst)
}
