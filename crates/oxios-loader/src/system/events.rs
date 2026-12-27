//! Apple's queue of events, `kqueue`, by Linux's `epoll`: as much of it as an event loop takes, which waits for files that
//! can be read or written, and wakes itself.
//!
//! A queue's descriptor is that of an `epoll`. What the program has asked of it, and the values that it wants back, are
//! kept here. It hears of a file at each change (`EV_CLEAR`), as an `epoll` tells it with `EPOLLET`; that may be once too
//! often, for `epoll` says of a file all that is so, and not only what is new.

use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::errors::{self, from};
use super::{Entry, answers};
use crate::linux::{self, Time};
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_kqueue" => kqueue,
    "_kevent" => kevent,
};

/// `struct kevent`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Event {
    /// The file, or the number that the program gave its own event.
    of: usize,
    filter: i16,
    flags: u16,
    more: u32,
    data: isize,
    /// The program's own value.
    value: usize,
}

const EVFILT_READ: i16 = -1;
const EVFILT_WRITE: i16 = -2;
const EVFILT_USER: i16 = -10;

const EV_ADD: u16 = 0x1;
const EV_DELETE: u16 = 0x2;
const EV_ONESHOT: u16 = 0x10;
const EV_CLEAR: u16 = 0x20;
const EV_RECEIPT: u16 = 0x40;
const EV_ERROR: u16 = 0x4000;
const EV_EOF: u16 = 0x8000;
const NOTE_TRIGGER: u32 = 0x0100_0000;

const ENOENT: isize = 2;

const EPOLLIN: u32 = 0x1;
const EPOLLOUT: u32 = 0x4;
const EPOLLERR: u32 = 0x8;
const EPOLLHUP: u32 = 0x10;
const EPOLLRDHUP: u32 = 0x2000;
const EPOLLET: u32 = 1 << 31;

struct Queue {
    /// Written to where the program triggers an event of its own.
    bell: c_int,
    asked: Mutex<Asked>,
}

#[derive(Default)]
struct Asked {
    /// By the file: the values to say with it when it can be read, and when it can be written.
    files: BTreeMap<c_int, [Option<usize>; 2]>,
    /// Events of the program's own that nobody has heard yet.
    own: Vec<Event>,
}

/// Every queue, by each descriptor that it has.
static QUEUES: Mutex<BTreeMap<c_int, Arc<Queue>>> = Mutex::new(BTreeMap::new());

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `other` is a second descriptor of what `file` is one of.
pub fn copied(file: c_int, other: c_int) {
    let mut all = lock(&QUEUES);
    if let Some(queue) = all.get(&file).cloned() {
        all.insert(other, queue);
    }
}

/// `file` is about to be closed: no queue hears of it any more. If it is a queue, that may be its end.
pub fn closed(file: c_int) {
    let mut all = lock(&QUEUES);
    for queue in all.values() {
        lock(&queue.asked).files.remove(&file);
    }
    if let Some(queue) = all.remove(&file)
        && !all.values().any(|other| Arc::ptr_eq(other, &queue))
    {
        // SAFETY: made here, and nobody has it any more.
        unsafe { linux::close(queue.bell) };
    }
}

/// Has every queue that hears of `file` hear of it once more, as if it had just been asked for.
pub fn anew(file: c_int) {
    for (epoll, queue) in lock(&QUEUES).iter() {
        if let Some(has) = lock(&queue.asked).files.get(&file) {
            linux::epoll_set(*epoll, linux::EPOLL_CTL_MOD, file, events_of(*has));
        }
    }
}

/// What an `epoll` is asked for who wants to hear when a file can be read, and when it can be written.
fn events_of(has: [Option<usize>; 2]) -> u32 {
    let [read, write] = has.map(|asked| asked.is_some());
    let read = if read { EPOLLIN | EPOLLRDHUP } else { 0 };
    EPOLLET | read | if write { EPOLLOUT } else { 0 }
}

extern "C" fn kqueue() -> c_int {
    // SAFETY: they take these numbers.
    let (epoll, bell) = unsafe { (linux::epoll_create1(0), linux::eventfd(0, O_NONBLOCK)) };
    if epoll == -1 || bell == -1 {
        stop!("_kqueue: {}", std::io::Error::last_os_error());
    }
    if linux::epoll_set(epoll, linux::EPOLL_CTL_ADD, bell, EPOLLIN) == -1 {
        stop!("_kqueue: {}", std::io::Error::last_os_error());
    }
    let queue = Queue {
        bell,
        asked: Mutex::default(),
    };
    lock(&QUEUES).insert(epoll, Arc::new(queue));
    epoll
}

const O_NONBLOCK: c_int = 0x800;

/// `int kevent(int, const struct kevent *, int, struct kevent *, int, const struct timespec *)`: takes the changes, and then
/// waits for events, if there is still room to say any.
unsafe extern "C" fn kevent(
    file: c_int,
    changes: *const Event,
    change_count: c_int,
    events: *mut Event,
    room: c_int,
    time: *const Time,
) -> c_int {
    let Some(queue) = lock(&QUEUES).get(&file).cloned() else {
        stop!("_kevent: {file} is no queue");
    };
    let room = usize::try_from(room).unwrap_or(0);
    let mut said = Vec::new();
    for at in 0..usize::try_from(change_count).unwrap_or(0) {
        // SAFETY: the caller's list, of so many; it may be the very place for what is said, so each is read before.
        let change = unsafe { changes.add(at).read() };
        let error = queue.change(file, &change);
        if error != 0 || change.flags & EV_RECEIPT != 0 {
            if said.len() == room {
                stop!("_kevent: an error, and no room to say it");
            }
            said.push(Event {
                flags: EV_ERROR,
                data: error,
                ..change
            });
            // SAFETY: there is room for it.
            unsafe { events.add(said.len() - 1).write(said[said.len() - 1]) };
        }
    }
    if !said.is_empty() || room == 0 {
        return said.len() as c_int;
    }
    // SAFETY: the caller's time, or none.
    let time = unsafe { time.as_ref() };
    let heard = match queue.wait(file, room, time) {
        Ok(heard) => heard,
        Err(error) => return error,
    };
    for (at, event) in heard.iter().enumerate() {
        // SAFETY: not more than there is room for.
        unsafe { events.add(at).write(*event) };
    }
    heard.len() as c_int
}

impl Queue {
    /// Takes a change, or says the error that it is.
    fn change(&self, epoll: c_int, change: &Event) -> isize {
        let mut asked = lock(&self.asked);
        let known = EV_ADD | EV_DELETE | EV_ONESHOT | EV_CLEAR | EV_RECEIPT;
        if change.flags & !known != 0 {
            stop!(
                "_kevent has no answer yet for the flags {:#x}",
                change.flags
            );
        }
        let which = match change.filter {
            EVFILT_READ => 0,
            EVFILT_WRITE => 1,
            EVFILT_USER => {
                if change.flags & (EV_ADD | EV_ONESHOT) != EV_ADD | EV_ONESHOT
                    || change.more != NOTE_TRIGGER
                {
                    stop!("_kevent has no answer yet for an event of the program's own that waits");
                }
                // Triggered again before it was heard, it is one.
                asked.own.retain(|event| event.of != change.of);
                asked.own.push(Event {
                    flags: EV_ONESHOT,
                    ..*change
                });
                self.ring();
                return 0;
            }
            filter => stop!("_kevent has no answer yet for the filter {filter}"),
        };
        let file = change.of as c_int;
        let had = asked.files.get(&file).copied().unwrap_or_default();
        let mut has = had;
        if change.flags & EV_DELETE != 0 {
            if had[which].is_none() {
                return ENOENT;
            }
            has[which] = None;
        } else {
            if change.flags & (EV_ADD | EV_CLEAR | EV_ONESHOT) != EV_ADD | EV_CLEAR {
                stop!("_kevent hears of files at each change alone, yet");
            }
            has[which] = Some(change.value);
        }
        let how = match (had != [None; 2], has != [None; 2]) {
            (_, false) => linux::EPOLL_CTL_DEL,
            (true, true) => linux::EPOLL_CTL_MOD,
            (false, true) => linux::EPOLL_CTL_ADD,
        };
        if linux::epoll_set(epoll, how, file, events_of(has)) == -1 {
            let error = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            return errors::number(error) as isize;
        }
        match has {
            [None, None] => asked.files.remove(&file),
            has => asked.files.insert(file, has),
        };
        0
    }

    fn ring(&self) {
        // SAFETY: a number of eight bytes, as it wants it.
        unsafe { linux::write(self.bell, (&raw const ONE).cast::<c_void>(), 8) };
    }

    /// Waits until there is something to say, at most `room` of it, or the time is over.
    fn wait(&self, epoll: c_int, room: usize, time: Option<&Time>) -> Result<Vec<Event>, c_int> {
        // A part of a millisecond is waited for as a whole one: `epoll` knows none smaller, and before its time nobody is
        // to be woken.
        let time = time.map_or(-1, |time| {
            let all = time
                .seconds
                .saturating_mul(1000)
                .saturating_add((time.nanoseconds + 999_999) / 1_000_000);
            c_int::try_from(all).unwrap_or(c_int::MAX)
        });
        // One file may be two events.
        let mut ready = vec![linux::Ready::default(); (room / 2).clamp(1, 64)];
        // SAFETY: a place for so many.
        let count =
            unsafe { linux::epoll_wait(epoll, ready.as_mut_ptr(), ready.len() as c_int, time) };
        let count = usize::try_from(from(count.into())).map_err(|_| -1)?;
        let mut asked = lock(&self.asked);
        let mut heard = Vec::new();
        for ready in &ready[..count] {
            let (file, events) = (ready.file(), ready.events());
            if file == self.bell {
                let mut number = 0u64;
                // SAFETY: a place for its eight bytes.
                unsafe { linux::read(self.bell, (&raw mut number).cast::<c_void>(), 8) };
                heard.append(&mut asked.own);
                continue;
            }
            let Some([read, write]) = asked.files.get(&file).copied() else {
                continue;
            };
            let gone = events & (EPOLLHUP | EPOLLERR) != 0;
            let mut say = |filter, value, over: bool| {
                heard.push(Event {
                    of: file as usize,
                    filter,
                    flags: EV_CLEAR | if over { EV_EOF } else { 0 },
                    // With the end, the socket's error: that is its reader's to ask for (`SO_ERROR`), and stays so.
                    more: 0,
                    data: 1,
                    value,
                });
            };
            if let Some(value) = read
                && (gone || events & (EPOLLIN | EPOLLRDHUP) != 0)
            {
                say(EVFILT_READ, value, gone || events & EPOLLRDHUP != 0);
            }
            if let Some(value) = write
                && (gone || events & EPOLLOUT != 0)
            {
                say(EVFILT_WRITE, value, gone);
            }
        }
        if heard.len() > room {
            stop!("_kevent: {} events, and room for {room}", heard.len());
        }
        Ok(heard)
    }
}

static ONE: u64 = 1;
