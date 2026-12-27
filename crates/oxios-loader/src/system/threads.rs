//! Threads and their locks. Apple's structures are at least as large as Linux's, so what is kept of them lies in the
//! program's own memory, after a mark by which one that was never made, or is gone, is known.

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_int, c_long, c_void};
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};

use super::errors::number;
use super::{Entry, answers, thread_locals};
use crate::linux::{self, Begin, Time};
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_pthread_create" => create,
    "_pthread_detach" => detach,
    "_pthread_join" => join,
    "_pthread_setname_np" => set_name,
    "_pthread_threadid_np" => thread_id,
    "_sched_yield" => linux::sched_yield,
    "_pthread_attr_init" => attr_init,
    "_pthread_attr_setstacksize" => attr_set_stack,
    "_pthread_attr_destroy" => attr_destroy,
    "_pthread_mutexattr_init" => kind_init,
    "_pthread_mutexattr_settype" => kind_set,
    "_pthread_mutexattr_destroy" => kind_destroy,
    "_pthread_mutex_init" => mutex_init,
    "_pthread_mutex_lock" => mutex_lock,
    "_pthread_mutex_trylock" => mutex_try_lock,
    "_pthread_mutex_unlock" => mutex_unlock,
    "_pthread_mutex_destroy" => mutex_destroy,
    "_pthread_cond_wait" => cond_wait,
    "_pthread_cond_timedwait" => cond_wait_until,
    "_pthread_cond_timedwait_relative_np" => cond_wait_for,
    "_pthread_cond_signal" => cond_signal,
    "_pthread_cond_broadcast" => cond_broadcast,
    "_pthread_cond_destroy" => cond_destroy,
};

const EINVAL: c_int = 22;

/// Something of ours in a structure of the program's.
#[repr(C)]
struct Marked<T> {
    mark: u64,
    is: T,
}

/// The size of a secondary thread's stack if none is asked for (Apple's Threading Programming Guide).
const STACK: usize = 512 * 1024;
/// The size of the first thread's, on which `main` and all of UIKit run (the same guide).
const FIRST_STACK: usize = 1024 * 1024;
const ATTR: u64 = u64::from_le_bytes(*b"ox-attr\0");
const KIND: u64 = u64::from_le_bytes(*b"ox-kind\0");
const MUTEX: u64 = u64::from_le_bytes(*b"ox-mutex");

/// What Apple calls `pthread_attr_t`, 64 bytes: here the size of the stack.
type Attr = Marked<usize>;
/// `pthread_mutexattr_t`, 16 bytes: here the kind, in Apple's number.
type Kind = Marked<c_int>;
/// `pthread_mutex_t`, 64 bytes.
type Mutex = Marked<linux::Mutex>;

const _: () =
    assert!(size_of::<Attr>() <= 64 && size_of::<Kind>() <= 16 && size_of::<Mutex>() <= 64);

impl<T> Marked<T> {
    /// What is at `this`, which must have been made by the function that puts `mark` there.
    unsafe fn of(this: *mut Self, mark: u64, call: &str) -> *mut T {
        // SAFETY: the caller's structure, of which its first word is read.
        let found = unsafe { (&raw const (*this).mark).read() };
        if found != mark {
            stop!(
                "{call} is given something that was not made, or is gone: it begins with {found:#x}"
            );
        }
        // SAFETY: as before.
        unsafe { &raw mut (*this).is }
    }

    /// Takes the mark off.
    unsafe fn end(this: *mut Self, mark: u64, call: &str) -> *mut T {
        // SAFETY: the caller's structure.
        unsafe {
            let is = Self::of(this, mark, call);
            (&raw mut (*this).mark).write(0);
            is
        }
    }
}

unsafe extern "C" fn attr_init(attr: *mut Attr) -> c_int {
    // SAFETY: the caller's place for one.
    unsafe {
        attr.write(Attr {
            mark: ATTR,
            is: STACK,
        })
    };
    0
}

/// At least 16 KB, and whole pages.
unsafe extern "C" fn attr_set_stack(attr: *mut Attr, size: usize) -> c_int {
    // SAFETY: the caller's.
    let stack = unsafe { Attr::of(attr, ATTR, "_pthread_attr_setstacksize") };
    if size == 0 || !size.is_multiple_of(oxios_macho::PAGE as usize) {
        return EINVAL;
    }
    // SAFETY: `of` has seen that it is one.
    unsafe { stack.write(size) };
    0
}

unsafe extern "C" fn attr_destroy(attr: *mut Attr) -> c_int {
    // SAFETY: the caller's.
    unsafe { Attr::end(attr, ATTR, "_pthread_attr_destroy") };
    0
}

thread_local! {
    static FIRST: Cell<bool> = const { Cell::new(false) };
}

/// Whether this is the program's first thread, the only one UIKit is for.
pub fn is_first() -> bool {
    FIRST.get()
}

/// Runs `first` on a stack as large as that of an iPhone's first thread, and gives what it returns.
pub fn first(first: impl FnOnce() -> c_int + Send) -> c_int {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(FIRST_STACK);
        let ended = match thread.spawn_scoped(scope, || {
            FIRST.set(true);
            first()
        }) {
            Ok(thread) => thread.join(),
            Err(why) => stop!("no first thread for the program: {why}"),
        };
        ended.unwrap_or_else(|_| stop!("the program's first thread panicked in the loader"))
    })
}

/// How the program wants a thread to begin.
struct Start {
    begin: Begin,
    with: *mut c_void,
}

/// The beginning of each of the program's threads.
unsafe extern "C" fn begin(start: *mut c_void) -> *mut c_void {
    // SAFETY: made by `create` for this one call.
    let start = unsafe { Box::from_raw(start.cast::<Start>()) };
    // SAFETY: as the program asked.
    let result = unsafe { (start.begin)(start.with) };
    thread_locals::end();
    result
}

unsafe extern "C" fn create(
    thread: *mut usize,
    attr: *mut Attr,
    first: Begin,
    with: *mut c_void,
) -> c_int {
    let mut stack = STACK;
    if !attr.is_null() {
        // SAFETY: the caller's.
        stack = unsafe { Attr::of(attr, ATTR, "_pthread_create").read() };
    }
    let start = Box::into_raw(Box::new(Start { begin: first, with }));
    let mut ours = linux::Attr::EMPTY;
    // SAFETY: an attribute of Linux's own, the caller's place for the thread, and a start that the thread takes.
    unsafe {
        linux::pthread_attr_init(&raw mut ours);
        linux::pthread_attr_setstacksize(&raw mut ours, stack);
        let error = linux::pthread_create(thread, &raw const ours, begin, start.cast());
        if error != 0 {
            drop(Box::from_raw(start));
        }
        number(error)
    }
}

unsafe extern "C" fn join(thread: usize, result: *mut *mut c_void) -> c_int {
    // SAFETY: a thread `create` gave the caller.
    number(unsafe { linux::pthread_join(thread, result) })
}

unsafe extern "C" fn detach(thread: usize) -> c_int {
    // SAFETY: a thread `create` gave the caller, which it neither joined nor detached yet.
    number(unsafe { linux::pthread_detach(thread) })
}

/// `int pthread_setname_np(const char *)`: on an iPhone a thread names only itself. Linux keeps 15 bytes of it.
unsafe extern "C" fn set_name(name: *const c_char) -> c_int {
    // SAFETY: the caller's text.
    let name = unsafe { CStr::from_ptr(name) }.to_bytes();
    let mut short = [0u8; 16];
    let size = name.len().min(15);
    short[..size].copy_from_slice(&name[..size]);
    // SAFETY: this very thread, and a text that ends.
    number(unsafe { linux::pthread_setname_np(linux::pthread_self(), short.as_ptr().cast()) })
}

unsafe extern "C" fn thread_id(thread: usize, to: *mut u64) -> c_int {
    if thread != 0 {
        stop!("_pthread_threadid_np has no answer yet for another thread");
    }
    // SAFETY: the caller's place for a number.
    unsafe { to.write(linux::gettid() as u64) };
    0
}

unsafe extern "C" fn kind_init(kind: *mut Kind) -> c_int {
    // SAFETY: the caller's place for one.
    unsafe { kind.write(Kind { mark: KIND, is: 0 }) };
    0
}

/// Normal is 0 on both; Apple's 1 checks for errors and its 2 may be locked again, on Linux the other way round.
unsafe extern "C" fn kind_set(kind: *mut Kind, to: c_int) -> c_int {
    if to != 0 {
        stop!("_pthread_mutexattr_settype has no answer yet for kind {to}");
    }
    // SAFETY: the caller's.
    unsafe { Kind::of(kind, KIND, "_pthread_mutexattr_settype").write(to) };
    0
}

unsafe extern "C" fn kind_destroy(kind: *mut Kind) -> c_int {
    // SAFETY: the caller's.
    unsafe { Kind::end(kind, KIND, "_pthread_mutexattr_destroy") };
    0
}

/// Every mutex here is a normal one, the only kind there is an answer for.
unsafe extern "C" fn mutex_init(mutex: *mut Mutex, kind: *mut Kind) -> c_int {
    // SAFETY: the caller's kind, if any, and its place for a mutex.
    unsafe {
        if !kind.is_null() {
            Kind::of(kind, KIND, "_pthread_mutex_init");
        }
        (&raw mut (*mutex).mark).write(MUTEX);
        number(linux::pthread_mutex_init(&raw mut (*mutex).is, ptr::null()))
    }
}

unsafe extern "C" fn mutex_lock(mutex: *mut Mutex) -> c_int {
    // SAFETY: the caller's.
    number(unsafe { linux::pthread_mutex_lock(Mutex::of(mutex, MUTEX, "_pthread_mutex_lock")) })
}

unsafe extern "C" fn mutex_try_lock(mutex: *mut Mutex) -> c_int {
    // SAFETY: the caller's.
    number(unsafe {
        linux::pthread_mutex_trylock(Mutex::of(mutex, MUTEX, "_pthread_mutex_trylock"))
    })
}

unsafe extern "C" fn mutex_unlock(mutex: *mut Mutex) -> c_int {
    // SAFETY: the caller's.
    number(unsafe { linux::pthread_mutex_unlock(Mutex::of(mutex, MUTEX, "_pthread_mutex_unlock")) })
}

unsafe extern "C" fn mutex_destroy(mutex: *mut Mutex) -> c_int {
    // SAFETY: the caller's.
    number(unsafe {
        linux::pthread_mutex_destroy(Mutex::end(mutex, MUTEX, "_pthread_mutex_destroy"))
    })
}

/// The first word of a condition as `PTHREAD_COND_INITIALIZER` writes it: the program makes one without a call.
const COND: u64 = 0x3cb0_b1bb;

/// `pthread_cond_t`, 48 bytes, of which all but the first word are zeros at first: here how often someone was told.
type Cond = Marked<AtomicU32>;

const _: () = assert!(size_of::<Cond>() <= 48);

const FUTEX: c_long = 98;
/// For this process alone.
const WAIT: c_int = 128;
const WAKE: c_int = 129;
const ETIMEDOUT: c_int = 110;

/// Waits until it is told, or `at_most` so long; now and then it is back for no reason, which POSIX allows.
unsafe fn wait(cond: *mut Cond, mutex: *mut Mutex, at_most: *const Time, call: &str) -> c_int {
    // SAFETY: the caller's condition, the mutex it holds, and a time or none. The count is read while the mutex is still
    // held, so whoever changes it after that is not missed.
    unsafe {
        let told = Cond::of(cond, COND, call);
        let before = (*told).load(Ordering::Relaxed);
        let error = mutex_unlock(mutex);
        if error != 0 {
            return error;
        }
        let waited = linux::syscall(FUTEX, told, WAIT, before, at_most);
        let over =
            waited == -1 && std::io::Error::last_os_error().raw_os_error() == Some(ETIMEDOUT);
        match mutex_lock(mutex) {
            0 if over => number(ETIMEDOUT),
            error => error,
        }
    }
}

unsafe extern "C" fn cond_wait(cond: *mut Cond, mutex: *mut Mutex) -> c_int {
    // SAFETY: the caller's.
    unsafe { wait(cond, mutex, ptr::null(), "_pthread_cond_wait") }
}

unsafe extern "C" fn cond_wait_for(
    cond: *mut Cond,
    mutex: *mut Mutex,
    at_most: *const Time,
) -> c_int {
    // SAFETY: the caller's.
    unsafe { wait(cond, mutex, at_most, "_pthread_cond_timedwait_relative_np") }
}

/// Until a time of day.
unsafe extern "C" fn cond_wait_until(
    cond: *mut Cond,
    mutex: *mut Mutex,
    until: *const Time,
) -> c_int {
    const SECOND: i128 = 1_000_000_000;
    let all = |time: &Time| i128::from(time.seconds) * SECOND + i128::from(time.nanoseconds);
    // SAFETY: the caller's time.
    let left = (all(unsafe { &*until }) - all(&linux::realtime())).max(0);
    let left = Time {
        seconds: (left / SECOND) as i64,
        nanoseconds: (left % SECOND) as i64,
    };
    // SAFETY: the caller's.
    unsafe { wait(cond, mutex, &raw const left, "_pthread_cond_timedwait") }
}

unsafe fn tell(cond: *mut Cond, how_many: c_int, call: &str) -> c_int {
    // SAFETY: the caller's condition; to wake those who wait at an address touches no memory.
    unsafe {
        let told = Cond::of(cond, COND, call);
        (*told).fetch_add(1, Ordering::Relaxed);
        linux::syscall(FUTEX, told, WAKE, how_many);
    }
    0
}

unsafe extern "C" fn cond_signal(cond: *mut Cond) -> c_int {
    // SAFETY: the caller's.
    unsafe { tell(cond, 1, "_pthread_cond_signal") }
}

unsafe extern "C" fn cond_broadcast(cond: *mut Cond) -> c_int {
    // SAFETY: the caller's.
    unsafe { tell(cond, c_int::MAX, "_pthread_cond_broadcast") }
}

unsafe extern "C" fn cond_destroy(cond: *mut Cond) -> c_int {
    // SAFETY: the caller's.
    unsafe { Cond::end(cond, COND, "_pthread_cond_destroy") };
    0
}
