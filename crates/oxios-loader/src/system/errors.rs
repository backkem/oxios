//! The number of the last error: each thread's own, and Apple's numbers from 35 on are not Linux's.

use std::cell::Cell;
use std::ffi::{c_char, c_int};

use super::{Entry, answers};
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "___error" => error,
    "_strerror_r" => words,
};

thread_local! {
    static LAST: Cell<c_int> = const { Cell::new(0) };
}

extern "C" fn error() -> *mut c_int {
    LAST.with(Cell::as_ptr)
}

/// Hands on what a function of Linux returned; if that is -1, its error is the thread's last one, in Apple's number.
pub fn from(returned: i64) -> i64 {
    if returned == -1 {
        let error = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        LAST.set(number(error));
    }
    returned
}

/// Makes an error of Linux's the thread's last one.
pub fn set(linux: c_int) {
    LAST.set(number(linux));
}

/// Apple's number for an error of Linux's.
pub fn number(linux: c_int) -> c_int {
    match linux {
        // EAGAIN
        11 => 35,
        // Those that were there before either system: EPERM to ERANGE.
        0..=34 => linux,
        // EDEADLK
        35 => 11,
        // ENAMETOOLONG
        36 => 63,
        // ENOSYS
        38 => 78,
        // ENOTEMPTY
        39 => 66,
        // ELOOP
        40 => 62,
        // Of sockets: ENOTSOCK to EPROTONOSUPPORT, EAFNOSUPPORT to ESHUTDOWN
        88..=93 => linux - 50,
        97..=108 => linux - 50,
        // ECONNREFUSED, EHOSTDOWN, EHOSTUNREACH, EALREADY, EINPROGRESS
        111 => 61,
        112 => 64,
        113 => 65,
        114 => 37,
        115 => 36,
        // EOVERFLOW
        75 => 84,
        // ENOTSUP
        95 => 45,
        // ETIMEDOUT
        110 => 60,
        // EDQUOT
        122 => 69,
        _ => stop!("error {linux} of Linux has no number of Apple's here yet"),
    }
}

const EINVAL: c_int = 22;
const ERANGE: c_int = 34;

/// `int strerror_r(int, char *, size_t)`: the words for a number of Apple's, cut to fit and always ended.
unsafe extern "C" fn words(number: c_int, to: *mut c_char, room: usize) -> c_int {
    let (words, known) = match number {
        1 => ("Operation not permitted", 0),
        2 => ("No such file or directory", 0),
        5 => ("Input/output error", 0),
        9 => ("Bad file descriptor", 0),
        12 => ("Cannot allocate memory", 0),
        13 => ("Permission denied", 0),
        17 => ("File exists", 0),
        20 => ("Not a directory", 0),
        21 => ("Is a directory", 0),
        22 => ("Invalid argument", 0),
        24 => ("Too many open files", 0),
        30 => ("Read-only file system", 0),
        32 => ("Broken pipe", 0),
        35 => ("Resource temporarily unavailable", 0),
        36 => ("Operation now in progress", 0),
        48 => ("Address already in use", 0),
        49 => ("Can't assign requested address", 0),
        50 => ("Network is down", 0),
        51 => ("Network is unreachable", 0),
        53 => ("Software caused connection abort", 0),
        54 => ("Connection reset by peer", 0),
        57 => ("Socket is not connected", 0),
        60 => ("Operation timed out", 0),
        61 => ("Connection refused", 0),
        65 => ("No route to host", 0),
        62 => ("Too many levels of symbolic links", 0),
        63 => ("File name too long", 0),
        66 => ("Directory not empty", 0),
        78 => ("Function not implemented", 0),
        // The highest number the manual has.
        0..=102 => stop!("_strerror_r has no words yet for error {number}"),
        _ => ("Unknown error: ", EINVAL),
    };
    let mut all = words.to_owned();
    if known == EINVAL {
        all += &number.to_string();
    }
    let Some(most) = room.checked_sub(1) else {
        return ERANGE;
    };
    let size = all.len().min(most);
    // SAFETY: the caller's place for `room` bytes, of which so many and one are written.
    unsafe {
        std::ptr::copy_nonoverlapping(all.as_ptr().cast(), to, size);
        to.add(size).write(0);
    }
    if size < all.len() { ERANGE } else { known }
}
