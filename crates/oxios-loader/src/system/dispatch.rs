//! The semaphores of Apple's Dispatch, by which Rust's `std` puts a thread to sleep and wakes it.

use std::ffi::c_void;
use std::ptr;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use super::{Entry, answers};
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_dispatch_semaphore_create" => create,
    "_dispatch_semaphore_signal" => signal,
    "_dispatch_semaphore_wait" => wait,
    "_dispatch_time" => time,
    "_dispatch_release" => release,
};

/// `DISPATCH_TIME_NOW` and `DISPATCH_TIME_FOREVER`. Any other time is a number only Dispatch understands: here the
/// nanoseconds of [`up`].
const NOW: u64 = 0;
const FOREVER: u64 = u64::MAX;
const MARK: u64 = u64::from_le_bytes(*b"ox-sema\0");

struct Semaphore {
    mark: u64,
    counts: Mutex<Counts>,
    more: Condvar,
}

struct Counts {
    /// How many may still go on without waiting.
    free: isize,
    waiting: usize,
}

/// The semaphore at `this`, which must be one that is not released.
unsafe fn semaphore<'a>(this: *mut c_void, call: &str) -> &'a Semaphore {
    let this = this.cast::<Semaphore>();
    // SAFETY: the caller's object: null, or one of `create`'s.
    if this.is_null() || unsafe { (&raw const (*this).mark).read() } != MARK {
        stop!("{call} is given what is no semaphore, or was released");
    }
    // SAFETY: it has the mark, which `release` takes off.
    unsafe { &*this }
}

extern "C" fn create(free: isize) -> *mut c_void {
    if free < 0 {
        return ptr::null_mut();
    }
    let semaphore = Semaphore {
        mark: MARK,
        counts: Mutex::new(Counts { free, waiting: 0 }),
        more: Condvar::new(),
    };
    Box::into_raw(Box::new(semaphore)).cast()
}

/// Says whether a thread was woken.
unsafe extern "C" fn signal(this: *mut c_void) -> isize {
    // SAFETY: the caller's object.
    let semaphore = unsafe { semaphore(this, "_dispatch_semaphore_signal") };
    let mut counts = semaphore
        .counts
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    counts.free += 1;
    semaphore.more.notify_one();
    isize::from(counts.waiting > 0)
}

/// The clock of Dispatch's times, that of the time a phone was awake.
fn up() -> u64 {
    let time = crate::linux::monotonic();
    time.seconds as u64 * 1_000_000_000 + time.nanoseconds as u64
}

/// The time so many nanoseconds after another. One too far away to be said is never.
extern "C" fn time(from: u64, further: i64) -> u64 {
    match from {
        FOREVER => FOREVER,
        NOW => up().saturating_add_signed(further),
        time => time.saturating_add_signed(further),
    }
}

/// Is back with 0 when it was signalled, and with another number when the time was over first.
unsafe extern "C" fn wait(this: *mut c_void, until: u64) -> isize {
    // SAFETY: the caller's object.
    let semaphore = unsafe { semaphore(this, "_dispatch_semaphore_wait") };
    let mut counts = semaphore
        .counts
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    counts.waiting += 1;
    while counts.free == 0 {
        if until == FOREVER {
            let more = semaphore.more.wait(counts);
            counts = more.unwrap_or_else(PoisonError::into_inner);
            continue;
        }
        let left = Duration::from_nanos(until.saturating_sub(up()));
        if left.is_zero() {
            counts.waiting -= 1;
            return 1;
        }
        let more = semaphore.more.wait_timeout(counts, left);
        (counts, _) = more.unwrap_or_else(PoisonError::into_inner);
    }
    counts.waiting -= 1;
    counts.free -= 1;
    0
}

/// Of Dispatch's objects only semaphores are made here, and nothing keeps one a second time.
unsafe extern "C" fn release(this: *mut c_void) {
    // SAFETY: the caller's object.
    unsafe { semaphore(this, "_dispatch_release") };
    let this = this.cast::<Semaphore>();
    // SAFETY: made by `create`, and by the program's word nobody uses it any more.
    unsafe {
        (&raw mut (*this).mark).write(0);
        drop(Box::from_raw(this));
    }
}
