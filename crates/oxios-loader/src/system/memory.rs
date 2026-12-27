//! Memory by the page, as iOS gives it to an app: pages of 16 KB, never such that are executed.
//!
//! The only instructions of an app are those of its own file, which is signed and mapped by its loader
//! ([`image`](crate::image)). iOS gives no app memory that it makes executable itself, unless a debugger is there or
//! it is a browser's; so a program that asks for it stops here.

use std::collections::BTreeMap;
use std::ffi::{c_int, c_void};
use std::ptr;
use std::sync::Mutex;

use super::objects::locked;
use super::{Entry, answers, errors};
use crate::linux::{self, PROT_EXEC, PROT_READ, PROT_WRITE};
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_mmap" => mmap,
    "_mprotect" => mprotect,
    "_munmap" => munmap,
};

const PAGE: usize = oxios_macho::PAGE as usize;

/// The most addresses that are given at once. Ours: Apple says that an app has fewer than it could use, and an
/// entitlement for more, and gives no number for either.
const MOST: usize = 1 << 30;

/// What was given and not taken back: where, and how much.
static GIVEN: Mutex<BTreeMap<usize, usize>> = Mutex::new(BTreeMap::new());

/// New memory, or a file from its beginning to be read, wherever there is room.
unsafe extern "C" fn mmap(
    at: *mut c_void,
    size: usize,
    may: c_int,
    how: c_int,
    file: c_int,
    from: i64,
) -> *mut c_void {
    const CALL: &str = "_mmap";
    // MAP_PRIVATE and MAP_ANON; and MAP_SHARED, by which what others write to the file is seen.
    const NEW: c_int = 0x1002;
    const SHARED: c_int = 1;
    // MAP_JIT, by which a program says that it is to be executed.
    const MAP_JIT: c_int = 0x800;
    allowed(may, CALL);
    if how & MAP_JIT != 0 {
        stop!(
            "{CALL} is asked for memory for code made while the program runs: iOS gives an app none"
        );
    }
    let new = (how, file) == (NEW, -1);
    let read = (how, may) == (SHARED, PROT_READ) && file >= 0;
    if !(new || read) || from != 0 || !at.is_null() || size == 0 {
        stop!("{CALL} has no answer yet for {at:?}, {size}, {may:#x}, {how:#x}, {file}, {from}");
    }
    if size > MOST {
        stop!(
            "{CALL} is asked for {size} addresses at once: that an iPhone has them for an app is not known"
        );
    }
    let (bytes, size) = (size, size.next_multiple_of(PAGE));
    // Linux's pages are smaller: from more than is asked for, the part that lies on Apple's.
    let anew = linux::MAP_PRIVATE | linux::MAP_ANONYMOUS;
    // SAFETY: new memory.
    let room = unsafe { linux::mmap(ptr::null_mut(), size + PAGE, may, anew, -1, 0) };
    if room.addr() == usize::MAX {
        errors::from(-1);
        return room;
    }
    let before = room.addr().next_multiple_of(PAGE) - room.addr();
    // SAFETY: what is before and after, inside of what was just given.
    let start = unsafe {
        let start = room.byte_add(before);
        if before > 0 {
            linux::munmap(room, before);
        }
        if before < PAGE {
            linux::munmap(start.byte_add(size), PAGE - before);
        }
        start
    };
    if read {
        // SAFETY: over what was just given, whose last page is empty where the file has ended.
        let mapped = unsafe { linux::mmap(start, bytes, may, how | linux::MAP_FIXED, file, from) };
        if mapped != start {
            errors::from(-1);
            // SAFETY: what was just given, and nobody has.
            unsafe { linux::munmap(start, size) };
            return ptr::without_provenance_mut(usize::MAX);
        }
    }
    locked(&GIVEN).insert(start.expose_provenance(), size);
    start
}

unsafe extern "C" fn mprotect(at: *mut c_void, size: usize, may: c_int) -> c_int {
    const CALL: &str = "_mprotect";
    allowed(may, CALL);
    let (start, size) = (at.addr(), size.next_multiple_of(PAGE));
    let inside = locked(&GIVEN)
        .range(..=start)
        .next_back()
        .is_some_and(|(from, all)| start + size <= from + all);
    if !inside || !start.is_multiple_of(PAGE) {
        stop!("{CALL} is given {size} bytes at {at:?}, which _mmap did not give");
    }
    // SAFETY: the program's own memory, which it has from here.
    errors::from(unsafe { linux::mprotect(at, size, may) }.into()) as c_int
}

/// All of what was given in one piece.
unsafe extern "C" fn munmap(at: *mut c_void, size: usize) -> c_int {
    let size = size.next_multiple_of(PAGE);
    let all = locked(&GIVEN).remove(&at.addr());
    if all != Some(size) {
        stop!("_munmap has no answer yet for {size} bytes at {at:?}, of which {all:?} were given");
    }
    // SAFETY: the program's own memory, which it does not need any more.
    errors::from(unsafe { linux::munmap(at, size) }.into()) as c_int
}

/// The numbers are the same on both systems.
fn allowed(may: c_int, call: &str) {
    if may & PROT_EXEC != 0 {
        let also = if may & PROT_WRITE != 0 {
            "written to and executed"
        } else {
            "executed"
        };
        stop!("{call} is asked for memory that may be {also}: iOS gives an app none");
    }
    if may & !(PROT_READ | PROT_WRITE) != 0 {
        stop!("{call} has no answer yet for {may:#x}");
    }
}
