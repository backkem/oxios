//! The phone stops an app that is away: none of its threads runs, and none knows of it afterwards but by the clock.
//!
//! wasmshim stops no process. So each thread but the one that has the script is sent a signal, and waits in its handler. Who waited for
//! something when it came is told that it was interrupted, as every caller of Linux's may be; on a phone nobody is.

use std::ffi::{c_int, c_long, c_void};
use std::io::Error;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::linux;
use crate::stop::stop;

/// One that nobody else has: the last of Linux's.
const SIGNAL: c_int = 64;
const SA_RESTART: c_int = 0x1000_0000;
const FUTEX: c_long = 98;
const GETTID: c_long = 178;
const TGKILL: c_long = 131;
const WAIT: c_int = 128;
const WAKE: c_int = 129;

/// Whether the app is stopped, and how many threads wait for that to end.
static HALTED: AtomicU32 = AtomicU32::new(0);
static WAITING: AtomicU32 = AtomicU32::new(0);

/// Has only this thread run for so many milliseconds.
pub fn halt(milliseconds: u64) {
    let action = linux::Action {
        handler: (wait as *const ()).expose_provenance(),
        mask: [0; 16],
        flags: SA_RESTART | linux::SA_ONSTACK,
        restorer: 0,
    };
    // SAFETY: a handler that touches nothing but the two numbers above.
    if unsafe { linux::sigaction(SIGNAL, &raw const action, ptr::null_mut()) } != 0 {
        stop!("the app cannot be stopped: {}", Error::last_os_error());
    }
    HALTED.store(1, Ordering::SeqCst);
    let process = std::process::id() as c_int;
    // SAFETY: it takes nothing.
    let this = unsafe { linux::syscall(GETTID) } as c_int;
    let mut stopped = 0;
    for thread in others(this) {
        // SAFETY: a thread of this process, or one that has ended meanwhile, which is said.
        if unsafe { linux::syscall(TGKILL, process, thread, SIGNAL) } == 0 {
            stopped += 1;
        }
    }
    while WAITING.load(Ordering::SeqCst) < stopped {
        std::thread::sleep(Duration::from_micros(100));
    }
    std::thread::sleep(Duration::from_millis(milliseconds));
    HALTED.store(0, Ordering::SeqCst);
    // SAFETY: wakes who waits on the number.
    unsafe { linux::syscall(FUTEX, HALTED.as_ptr(), WAKE, c_int::MAX) };
    while WAITING.load(Ordering::SeqCst) > 0 {
        std::thread::sleep(Duration::from_micros(100));
    }
}

/// The threads of this process without `this` one.
fn others(this: c_int) -> Vec<c_int> {
    let all = match std::fs::read_dir("/proc/self/task") {
        Ok(all) => all,
        Err(why) => stop!("the app's threads cannot be told: {why}"),
    };
    let names = all
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok());
    let threads = names.filter_map(|name| name.parse().ok());
    threads.filter(|thread| *thread != this).collect()
}

extern "C" fn wait(_signal: c_int) {
    // SAFETY: the thread's own number of its last error, which is to be what it was.
    let error = unsafe { linux::__errno_location() };
    // SAFETY: as above.
    let before = unsafe { *error };
    WAITING.fetch_add(1, Ordering::SeqCst);
    while HALTED.load(Ordering::SeqCst) == 1 {
        let forever = ptr::null::<c_void>();
        // SAFETY: waits on the number for as long as it is 1.
        unsafe { linux::syscall(FUTEX, HALTED.as_ptr(), WAIT, 1, forever) };
    }
    WAITING.fetch_sub(1, Ordering::SeqCst);
    // SAFETY: as above.
    unsafe { *error = before };
}
