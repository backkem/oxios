//! Apple's queue of events, as an event loop of Rust's takes it. Declared by hand, with the numbers of the crate `libc`.

use std::ffi::c_int;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::ptr;
use std::time::Duration;

/// `struct kevent`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Event {
    of: usize,
    filter: i16,
    flags: u16,
    more: u32,
    data: isize,
    value: usize,
}

/// `struct timespec`.
#[repr(C)]
struct Time {
    seconds: i64,
    nanoseconds: i64,
}

unsafe extern "C" {
    fn kqueue() -> c_int;
    fn kevent(
        queue: c_int,
        changes: *const Event,
        change_count: c_int,
        events: *mut Event,
        room: c_int,
        time: *const Time,
    ) -> c_int;
}

const EV_ADD: u16 = 0x1;
const EV_DELETE: u16 = 0x2;
const EV_ONESHOT: u16 = 0x10;
const EV_CLEAR: u16 = 0x20;
const EV_RECEIPT: u16 = 0x40;
const EV_EOF: u16 = 0x8000;
const EVFILT_USER: i16 = -10;
const NOTE_TRIGGER: u32 = 0x0100_0000;

/// What is waited for with a file.
#[derive(Clone, Copy)]
pub enum Which {
    /// That it can be read.
    Read,
    /// That it can be written.
    Write,
}

/// Something that happened: the value that was given with the question for it, whether it was read, write or a call of the
/// program's own, and whether it was the end.
pub type Heard = (usize, &'static str, bool);

pub struct Queue(OwnedFd);

impl Queue {
    pub fn new() -> io::Result<Queue> {
        // SAFETY: it takes nothing, and what it gives is nobody else's.
        match unsafe { kqueue() } {
            -1 => Err(io::Error::last_os_error()),
            queue => Ok(Queue(unsafe { OwnedFd::from_raw_fd(queue) })),
        }
    }

    /// Another descriptor of the same queue.
    pub fn copy(&self) -> io::Result<Queue> {
        self.0.try_clone().map(Queue)
    }

    pub fn add(&self, file: c_int, which: Which, value: usize) -> io::Result<()> {
        self.change(file, which, EV_ADD | EV_CLEAR, value)
    }

    pub fn remove(&self, file: c_int, which: Which) -> io::Result<()> {
        self.change(file, which, EV_DELETE, 0)
    }

    fn change(&self, file: c_int, which: Which, flags: u16, value: usize) -> io::Result<()> {
        let mut event = Event {
            of: file as usize,
            filter: match which {
                Which::Read => -1,
                Which::Write => -2,
            },
            flags: flags | EV_RECEIPT,
            value,
            ..Event::default()
        };
        let at = &raw mut event;
        // SAFETY: one change, and in its place room for what is said of it.
        let said = unsafe { kevent(self.0.as_raw_fd(), at, 1, at, 1, ptr::null()) };
        match (said, event.data) {
            (1, 0) => Ok(()),
            (1, error) => Err(io::Error::from_raw_os_error(error as i32)),
            _ => Err(io::Error::last_os_error()),
        }
    }

    /// Has whoever waits hear `value`.
    pub fn ring(&self, value: usize) -> io::Result<()> {
        let event = Event {
            filter: EVFILT_USER,
            flags: EV_ADD | EV_ONESHOT,
            more: NOTE_TRIGGER,
            value,
            ..Event::default()
        };
        // SAFETY: one change, and nothing is to be said.
        let done = unsafe {
            kevent(
                self.0.as_raw_fd(),
                &raw const event,
                1,
                ptr::null_mut(),
                0,
                ptr::null(),
            )
        };
        match done {
            -1 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }

    /// Waits until something happens, or the time is over.
    pub fn wait(&self, time: Option<Duration>) -> io::Result<Vec<Heard>> {
        let mut events = [Event::default(); 8];
        let time = time.map(|time| Time {
            seconds: time.as_secs() as i64,
            nanoseconds: time.subsec_nanos().into(),
        });
        let time = time.as_ref().map_or(ptr::null(), ptr::from_ref);
        // SAFETY: room for eight, and a time or none.
        let count = unsafe {
            kevent(
                self.0.as_raw_fd(),
                ptr::null(),
                0,
                events.as_mut_ptr(),
                8,
                time,
            )
        };
        let count = usize::try_from(count).map_err(|_| io::Error::last_os_error())?;
        let said = |event: &Event| {
            let what = match event.filter {
                -1 => "read",
                -2 => "write",
                EVFILT_USER => "own",
                _ => "?",
            };
            (event.value, what, event.flags & EV_EOF != 0)
        };
        Ok(events[..count].iter().map(said).collect())
    }
}
