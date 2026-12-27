//! The phone's network, which can be gone.
//!
//! Away from it, what a program sends to nobody in particular (UDP) or a connection it would make fails with
//! `ENETUNREACH`, and nothing reaches it. A connection that it had made neither says nor hears anything, and stays: both
//! ends find out by themselves, by their own clocks, as when a phone is carried out of its Wi-Fi's reach. What others have
//! connected to in the program is taken for this phone's own, a browser on it, and goes on.
//!
//! That is what a program must bear; no documentation of Apple's promises that it is so on every phone each time.

use std::collections::BTreeSet;
use std::ffi::c_int;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::objects::locked;
use super::{errors, events};
use crate::linux;

static GONE: AtomicBool = AtomicBool::new(false);
/// The connections that the program has made.
static MADE: Mutex<BTreeSet<c_int>> = Mutex::new(BTreeSet::new());

const EAGAIN: c_int = 11;
const ENETUNREACH: c_int = 101;

/// The phone has a network, or none.
pub fn there(there: bool) {
    if GONE.swap(!there, Ordering::Relaxed) && there {
        // What came to a connection meanwhile, nobody was told of.
        locked(&MADE)
            .iter()
            .for_each(|&socket| events::anew(socket));
    }
}

/// The program connects `socket`, which is one for UDP if it is not for TCP: whether it can.
pub fn connects(socket: c_int) -> bool {
    if is_stream(socket) {
        locked(&MADE).insert(socket);
    }
    if GONE.load(Ordering::Relaxed) {
        errors::set(ENETUNREACH);
        return false;
    }
    true
}

/// The program sends by `file`, whatever that is: whether it goes anywhere.
pub fn sends(file: c_int) -> bool {
    if !GONE.load(Ordering::Relaxed) {
        return true;
    }
    if locked(&MADE).contains(&file) {
        return waits(file);
    }
    if is(file, SO_TYPE) == Some(DATAGRAMS) {
        errors::set(ENETUNREACH);
        return false;
    }
    true
}

/// The program looks for what came to `file`, whatever that is: whether anything can have come.
pub fn hears(file: c_int) -> bool {
    if !GONE.load(Ordering::Relaxed) {
        return true;
    }
    if locked(&MADE).contains(&file) {
        return waits(file);
    }
    if is(file, SO_TYPE) == Some(DATAGRAMS) {
        // What was sent to a phone without a network never reaches it, later neither.
        let mut byte = 0u8;
        // SAFETY: a place for one byte; the rest of each is dropped.
        while unsafe {
            linux::recvfrom(
                file,
                (&raw mut byte).cast(),
                1,
                MSG_DONTWAIT,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } >= 0
        {}
        return waits(file);
    }
    true
}

/// `file` is about to be closed.
pub fn closed(file: c_int) {
    locked(&MADE).remove(&file);
}

/// `other` is a second descriptor of what `file` is one of.
pub fn copied(file: c_int, other: c_int) {
    let mut made = locked(&MADE);
    if made.contains(&file) {
        made.insert(other);
    }
}

/// Nothing now. A call that waits does so until there is a network again, however short a time it was to wait: then it can
/// go on, which is what this says.
fn waits(file: c_int) -> bool {
    // SAFETY: the descriptor is asked for its flags alone.
    if unsafe { linux::fcntl(file, F_GETFL) } & O_NONBLOCK != 0 {
        errors::set(EAGAIN);
        return false;
    }
    while GONE.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

const F_GETFL: c_int = 3;
const O_NONBLOCK: c_int = 0x800;
const MSG_DONTWAIT: c_int = 0x40;
const SOL_SOCKET: c_int = 1;
const SO_TYPE: c_int = 3;
const STREAM: c_int = 1;
const DATAGRAMS: c_int = 2;

fn is_stream(socket: c_int) -> bool {
    is(socket, SO_TYPE) == Some(STREAM)
}

/// What Linux says of `socket`, or that it is none.
fn is(socket: c_int, option: c_int) -> Option<c_int> {
    let (mut value, mut size) = (0, 4);
    // SAFETY: a place for a number, and one for its size.
    let done = unsafe {
        linux::getsockopt(
            socket,
            SOL_SOCKET,
            option,
            (&raw mut value).cast(),
            &raw mut size,
        )
    };
    (done == 0).then_some(value)
}
