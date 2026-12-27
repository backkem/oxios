//! The functions of Linux's C library, musl, that the answers are made with, declared as POSIX has them.

use std::ffi::{c_char, c_int, c_long, c_void};

pub const PROT_READ: c_int = 1;
pub const PROT_WRITE: c_int = 2;
pub const PROT_EXEC: c_int = 4;
pub const MAP_PRIVATE: c_int = 2;
pub const MAP_FIXED: c_int = 0x10;
pub const MAP_ANONYMOUS: c_int = 0x20;

/// Linux's clock that only goes on.
pub fn monotonic() -> Time {
    const CLOCK_MONOTONIC: c_int = 1;
    now(CLOCK_MONOTONIC)
}

/// The time of day, since 1970.
pub fn realtime() -> Time {
    const CLOCK_REALTIME: c_int = 0;
    now(CLOCK_REALTIME)
}

fn now(clock: c_int) -> Time {
    let mut time = Time {
        seconds: 0,
        nanoseconds: 0,
    };
    // SAFETY: a place for a time; both clocks are always there.
    unsafe { clock_gettime(clock, &raw mut time) };
    time
}

/// A thread's beginning.
pub type Begin = unsafe extern "C" fn(*mut c_void) -> *mut c_void;

/// `pthread_attr_t`.
#[repr(C)]
pub struct Attr([u64; 7]);

impl Attr {
    pub const EMPTY: Attr = Attr([0; 7]);
}

/// `pthread_mutex_t`.
#[repr(C, align(8))]
pub struct Mutex([u32; 10]);

/// `struct timespec`, the same on both systems.
#[repr(C)]
pub struct Time {
    pub seconds: i64,
    pub nanoseconds: i64,
}

pub const SA_SIGINFO: c_int = 4;
pub const SA_ONSTACK: c_int = 0x0800_0000;
pub const SA_NODEFER: c_int = 0x4000_0000;

/// `struct sigaction`.
#[repr(C)]
pub struct Action {
    pub handler: usize,
    pub mask: [u64; 16],
    pub flags: c_int,
    pub restorer: usize,
}

/// `stack_t`.
#[repr(C)]
pub struct Stack {
    pub start: *mut c_void,
    pub flags: c_int,
    pub size: usize,
}

/// `siginfo_t`, as far as it is read.
#[repr(C)]
pub struct Info {
    pub signal: c_int,
    pub error: c_int,
    pub code: c_int,
    pub address: usize,
}

/// `ucontext_t` for ARM64, without the vector registers after it.
#[repr(C, align(16))]
pub struct Context {
    flags: u64,
    link: *mut Context,
    stack: Stack,
    mask: [u64; 16],
    /// Its `mcontext_t` lies on 16 bytes and begins with the address that was wrong.
    pad: u64,
    pub address: u64,
    /// `x0` to `x30`, the stack and the program counter.
    pub registers: [u64; 33],
    pub state: u64,
}

pub const EPOLL_CTL_ADD: c_int = 1;
pub const EPOLL_CTL_DEL: c_int = 2;
pub const EPOLL_CTL_MOD: c_int = 3;

/// `struct epoll_event`, with a file for its value.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Ready {
    events: u32,
    file: u64,
}

impl Ready {
    pub fn events(self) -> u32 {
        self.events
    }

    pub fn file(self) -> c_int {
        self.file as c_int
    }
}

/// Has `epoll` hear of `file` as `how` says.
pub fn epoll_set(epoll: c_int, how: c_int, file: c_int, events: u32) -> c_int {
    let mut ready = Ready {
        events,
        file: file as u64,
    };
    // SAFETY: ours, for as long as the call.
    unsafe { epoll_ctl(epoll, how, file, &raw mut ready) }
}

unsafe extern "C" {
    pub static environ: *const *const c_char;

    #[cfg(feature = "vulkan")]
    pub fn dlopen(name: *const c_char, mode: c_int) -> *mut c_void;
    #[cfg(feature = "vulkan")]
    pub fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    #[cfg(feature = "vulkan")]
    pub fn dlerror() -> *const c_char;

    // LLVM's unwinder. As the Itanium C++ ABI names them; their
    // arguments are the program's and are not looked at.
    pub fn _Unwind_RaiseException();
    pub fn _Unwind_Resume();
    pub fn _Unwind_DeleteException();
    pub fn _Unwind_GetIP();
    pub fn _Unwind_GetIPInfo();
    pub fn _Unwind_GetLanguageSpecificData();
    pub fn _Unwind_GetRegionStart();
    pub fn _Unwind_SetGR();
    pub fn _Unwind_SetIP();
    pub fn __register_frame(frame: *const c_void);

    pub fn _exit(code: c_int) -> !;
    pub fn abort() -> !;
    pub fn getauxval(of: u64) -> u64;
    pub fn getenv(name: *const c_char) -> *mut c_char;
    pub fn signal(signal: c_int, handler: usize) -> usize;
    pub fn sigaction(signal: c_int, new: *const Action, old: *mut Action) -> c_int;
    pub fn sigaltstack(new: *const Stack, old: *mut Stack) -> c_int;

    pub fn getrandom(at: *mut c_void, size: usize, flags: u32) -> isize;

    pub fn malloc(size: usize) -> *mut c_void;
    pub fn calloc(count: usize, size: usize) -> *mut c_void;
    pub fn realloc(memory: *mut c_void, size: usize) -> *mut c_void;
    pub fn free(memory: *mut c_void);
    pub fn malloc_usable_size(memory: *mut c_void) -> usize;
    pub fn posix_memalign(memory: *mut *mut c_void, align: usize, size: usize) -> c_int;
    pub fn memcmp(one: *const c_void, other: *const c_void, size: usize) -> c_int;
    pub fn memcpy(to: *mut c_void, from: *const c_void, size: usize) -> *mut c_void;
    pub fn memmove(to: *mut c_void, from: *const c_void, size: usize) -> *mut c_void;
    pub fn memset(at: *mut c_void, byte: c_int, size: usize) -> *mut c_void;
    pub fn strlen(text: *const c_char) -> usize;
    pub fn mmap(
        at: *mut c_void,
        size: usize,
        protection: c_int,
        flags: c_int,
        file: c_int,
        offset: i64,
    ) -> *mut c_void;
    pub fn munmap(at: *mut c_void, size: usize) -> c_int;
    pub fn mprotect(at: *mut c_void, size: usize, protection: c_int) -> c_int;

    pub fn openat(directory: c_int, path: *const c_char, flags: c_int, ...) -> c_int;
    pub fn close(file: c_int) -> c_int;
    pub fn fcntl(file: c_int, command: c_int, ...) -> c_int;
    pub fn lseek(file: c_int, offset: i64, from: c_int) -> i64;
    pub fn read(file: c_int, to: *mut c_void, size: usize) -> isize;
    pub fn write(file: c_int, from: *const c_void, size: usize) -> isize;
    pub fn writev(file: c_int, parts: *const c_void, count: c_int) -> isize;
    pub fn mkdir(path: *const c_char, rights: u32) -> c_int;
    pub fn rename(old: *const c_char, new: *const c_char) -> c_int;
    pub fn unlink(path: *const c_char) -> c_int;
    pub fn unlinkat(directory: c_int, path: *const c_char, flags: c_int) -> c_int;
    pub fn readlink(path: *const c_char, to: *mut c_char, size: usize) -> isize;
    pub fn rmdir(path: *const c_char) -> c_int;
    pub fn chmod(path: *const c_char, rights: u32) -> c_int;
    pub fn ftruncate(file: c_int, size: i64) -> c_int;
    pub fn fsync(file: c_int) -> c_int;
    pub fn getcwd(to: *mut c_char, size: usize) -> *mut c_char;

    pub fn clock_gettime(clock: c_int, time: *mut Time) -> c_int;
    pub fn clock_getres(clock: c_int, time: *mut Time) -> c_int;
    pub fn nanosleep(time: *const Time, left: *mut Time) -> c_int;

    pub fn sched_yield() -> c_int;
    pub fn gettid() -> c_int;
    pub fn pthread_self() -> usize;
    pub fn pthread_setname_np(thread: usize, name: *const c_char) -> c_int;
    pub fn pthread_create(
        thread: *mut usize,
        attr: *const Attr,
        begin: Begin,
        with: *mut c_void,
    ) -> c_int;
    pub fn pthread_detach(thread: usize) -> c_int;
    pub fn pthread_join(thread: usize, result: *mut *mut c_void) -> c_int;
    pub fn pthread_attr_init(attr: *mut Attr) -> c_int;
    pub fn pthread_attr_setstacksize(attr: *mut Attr, size: usize) -> c_int;
    pub fn pthread_mutex_init(mutex: *mut Mutex, attr: *const c_void) -> c_int;
    pub fn pthread_mutex_destroy(mutex: *mut Mutex) -> c_int;
    pub fn pthread_mutex_lock(mutex: *mut Mutex) -> c_int;
    pub fn pthread_mutex_trylock(mutex: *mut Mutex) -> c_int;
    pub fn pthread_mutex_unlock(mutex: *mut Mutex) -> c_int;

    pub fn socket(family: c_int, kind: c_int, protocol: c_int) -> c_int;
    pub fn bind(socket: c_int, at: *const c_void, size: u32) -> c_int;
    pub fn listen(socket: c_int, waiting: c_int) -> c_int;
    pub fn accept4(socket: c_int, at: *mut c_void, size: *mut u32, flags: c_int) -> c_int;
    pub fn connect(socket: c_int, to: *const c_void, size: u32) -> c_int;
    pub fn shutdown(socket: c_int, how: c_int) -> c_int;
    pub fn getsockname(socket: c_int, at: *mut c_void, size: *mut u32) -> c_int;
    pub fn getpeername(socket: c_int, at: *mut c_void, size: *mut u32) -> c_int;
    pub fn getsockopt(
        socket: c_int,
        level: c_int,
        name: c_int,
        value: *mut c_void,
        size: *mut u32,
    ) -> c_int;
    pub fn setsockopt(
        socket: c_int,
        level: c_int,
        name: c_int,
        value: *const c_void,
        size: u32,
    ) -> c_int;
    pub fn recvfrom(
        socket: c_int,
        to: *mut c_void,
        size: usize,
        flags: c_int,
        at: *mut c_void,
        length: *mut u32,
    ) -> isize;
    pub fn sendto(
        socket: c_int,
        what: *const c_void,
        size: usize,
        flags: c_int,
        to: *const c_void,
        length: u32,
    ) -> isize;
    pub fn ioctl(file: c_int, request: c_int, ...) -> c_int;
    pub fn poll(all: *mut c_void, count: u64, milliseconds: c_int) -> c_int;
    pub fn epoll_create1(flags: c_int) -> c_int;
    fn epoll_ctl(epoll: c_int, how: c_int, file: c_int, ready: *mut Ready) -> c_int;
    pub fn epoll_wait(epoll: c_int, ready: *mut Ready, most: c_int, milliseconds: c_int) -> c_int;
    pub fn eventfd(start: u32, flags: c_int) -> c_int;

    /// Where the thread has the number of its last error.
    pub fn __errno_location() -> *mut c_int;
    pub fn syscall(number: c_long, ...) -> c_long;

    pub fn atan2(one: f64, other: f64) -> f64;
    pub fn fmod(one: f64, other: f64) -> f64;
    pub fn hypot(one: f64, other: f64) -> f64;
    pub fn pow(one: f64, other: f64) -> f64;
    pub fn atan2f(one: f32, other: f32) -> f32;
    pub fn fmodf(one: f32, other: f32) -> f32;
    pub fn hypotf(one: f32, other: f32) -> f32;
    pub fn powf(one: f32, other: f32) -> f32;
    pub fn acos(of: f64) -> f64;
    pub fn acosh(of: f64) -> f64;
    pub fn asin(of: f64) -> f64;
    pub fn asinh(of: f64) -> f64;
    pub fn atan(of: f64) -> f64;
    pub fn cbrt(of: f64) -> f64;
    pub fn cos(of: f64) -> f64;
    pub fn cosh(of: f64) -> f64;
    pub fn exp(of: f64) -> f64;
    pub fn exp2(of: f64) -> f64;
    pub fn log(of: f64) -> f64;
    pub fn log1p(of: f64) -> f64;
    pub fn log2(of: f64) -> f64;
    pub fn sin(of: f64) -> f64;
    pub fn sinh(of: f64) -> f64;
    pub fn tan(of: f64) -> f64;
    pub fn tanh(of: f64) -> f64;
    pub fn acosf(of: f32) -> f32;
    pub fn asinf(of: f32) -> f32;
    pub fn atanf(of: f32) -> f32;
    pub fn cbrtf(of: f32) -> f32;
    pub fn cosf(of: f32) -> f32;
    pub fn coshf(of: f32) -> f32;
    pub fn exp2f(of: f32) -> f32;
    pub fn expf(of: f32) -> f32;
    pub fn log1pf(of: f32) -> f32;
    pub fn log2f(of: f32) -> f32;
    pub fn logf(of: f32) -> f32;
    pub fn sinf(of: f32) -> f32;
    pub fn sinhf(of: f32) -> f32;
    pub fn tanf(of: f32) -> f32;
    pub fn tanhf(of: f32) -> f32;
}
