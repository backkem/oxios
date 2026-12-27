//! Files. Apple's flags have other numbers than Linux's, its `stat` another form, and the arguments of a variadic
//! call after the named ones lie on the stack, where Linux has them in registers.

use std::ffi::{CStr, OsStr, c_char, c_int, c_void};
use std::fs::{File, Metadata};
use std::mem::ManuallyDrop;
use std::os::fd::FromRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;

use super::errors::from;
use super::{Entry, answers, events, network, uikit};
use crate::linux;
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_open" => open,
    "_openat" => open_in,
    "_close" => close,
    "_fcntl" => fcntl,
    "_fstat" => fstat,
    "_lseek" => lseek,
    "_read" => read,
    "_write" => write,
    "_writev" => writev,
    "_stat" => stat,
    "_mkdir" => mkdir,
    "_rename" => rename,
    "_unlink" => unlink,
    "_unlinkat" => unlink_in,
    "_lstat" => lstat,
    "_fstatat" => stat_in,
    "_chmod" => chmod,
    "_ftruncate" => truncate,
};

/// `int open(const char *, int, ...)`: fetches the third argument to where Linux has it.
///
/// It fetches it also where the program passed none; then it is whatever the program has there, and not looked at.
#[unsafe(naked)]
unsafe extern "C" fn open() {
    std::arch::naked_asm!("ldr w2, [sp]", "b {open}", open = sym open_with);
}

/// Apple's flags of `open` and Linux's (for ARM64).
const FLAGS: [(&str, c_int, c_int); 10] = [
    ("O_WRONLY", 0x1, 0x1),
    ("O_RDWR", 0x2, 0x2),
    ("O_NONBLOCK", 0x4, 0x800),
    ("O_APPEND", 0x8, 0x400),
    ("O_NOFOLLOW", 0x100, 0x8000),
    ("O_CREAT", 0x200, 0x40),
    ("O_TRUNC", 0x400, 0x200),
    ("O_EXCL", 0x800, 0x80),
    ("O_DIRECTORY", 0x10_0000, 0x4000),
    ("O_CLOEXEC", 0x100_0000, 0x8_0000),
];

unsafe extern "C" fn open_with(path: *const c_char, flags: c_int, mode: c_int) -> c_int {
    // SAFETY: as the caller's own call.
    unsafe { opened("_open", HERE, path, flags, mode) }
}

/// `int openat(int, const char *, int, ...)`, as `open`.
#[unsafe(naked)]
unsafe extern "C" fn open_in() {
    std::arch::naked_asm!("ldr w3, [sp]", "b {open}", open = sym open_in_with);
}

unsafe extern "C" fn open_in_with(
    directory: c_int,
    path: *const c_char,
    flags: c_int,
    mode: c_int,
) -> c_int {
    // SAFETY: as the caller's own call.
    unsafe {
        opened(
            "_openat",
            directory_of("_openat", directory),
            path,
            flags,
            mode,
        )
    }
}

/// The directory a program works in (`AT_FDCWD`), in Linux's number.
const HERE: c_int = -100;

/// The directory that `call` is given, in Linux's number.
fn directory_of(call: &str, directory: c_int) -> c_int {
    match directory {
        -2 => HERE,
        0.. => directory,
        _ => stop!("{call} has no answer yet for the directory {directory}"),
    }
}

/// Opens the file `path` in a directory, or says that there is no answer to `call` with these flags.
///
/// # Safety
///
/// `path` is a text, and `mode` there if the flags want one.
unsafe fn opened(
    call: &str,
    directory: c_int,
    path: *const c_char,
    flags: c_int,
    mode: c_int,
) -> c_int {
    let (mut left, mut ours) = (flags, 0);
    for (_, apple, linux) in FLAGS {
        if flags & apple != 0 {
            left &= !apple;
            ours |= linux;
        }
    }
    if left != 0 {
        stop!("{call} has no answer yet for the flags {left:#x}");
    }
    const O_CREAT: c_int = 0x200;
    let mode = if flags & O_CREAT != 0 { mode } else { 0 };
    // SAFETY: the caller's path; the mode is there, as Linux wants it with its flag for a new file.
    from(unsafe { linux::openat(directory, path, ours, mode) }.into()) as c_int
}

unsafe extern "C" fn close(file: c_int) -> c_int {
    events::closed(file);
    network::closed(file);
    // SAFETY: the caller's descriptor.
    from(unsafe { linux::close(file) }.into()) as c_int
}

/// `int fcntl(int, int, ...)`: fetches the third argument as `open` does.
#[unsafe(naked)]
unsafe extern "C" fn fcntl() {
    std::arch::naked_asm!("ldr x2, [sp]", "b {fcntl}", fcntl = sym fcntl_with);
}

unsafe extern "C" fn fcntl_with(file: c_int, command: c_int, with: usize) -> c_int {
    const O_NONBLOCK: (c_int, c_int) = (0x4, 0x800);
    let does = |command: c_int, with: c_int| {
        // SAFETY: the caller's descriptor, and no address with it.
        from(unsafe { linux::fcntl(file, command, with) }.into()) as c_int
    };
    match command {
        // F_GETFD, F_SETFD with FD_CLOEXEC or none
        1 => does(1, 0),
        2 if with as c_int & !1 == 0 => does(2, with as c_int),
        // F_GETFL: how it is open, which both systems say in the same two bits, and whether it waits
        3 => match does(3, 0) {
            -1 => -1,
            flags => {
                let waits = flags & O_NONBLOCK.1 != 0;
                flags & 0x3 | if waits { O_NONBLOCK.0 } else { 0 }
            }
        },
        // F_SETFL
        4 if with as c_int & !(0x3 | O_NONBLOCK.0) == 0 => {
            let waits = with as c_int & O_NONBLOCK.0 != 0;
            does(4, if waits { O_NONBLOCK.1 } else { 0 })
        }
        // F_FULLFSYNC: all the way to where it lasts, which is what Linux's own does.
        // SAFETY: the caller's descriptor.
        51 => from(unsafe { linux::fsync(file) }.into()) as c_int,
        // F_DUPFD_CLOEXEC
        67 => {
            let other = does(1030, with as c_int);
            if other != -1 {
                events::copied(file, other);
                network::copied(file, other);
            }
            other
        }
        _ => stop!("_fcntl has no answer yet for command {command} with {with:#x}"),
    }
}

/// Apple's `struct stat`.
#[repr(C)]
struct Stat {
    dev: i32,
    mode: u16,
    nlink: u16,
    ino: u64,
    uid: u32,
    gid: u32,
    rdev: i32,
    /// Read, written, changed, made: seconds and nanoseconds of each.
    times: [[i64; 2]; 4],
    size: i64,
    blocks: i64,
    blksize: i32,
    flags: u32,
    gen_: u32,
    spare: i32,
    more: [i64; 2],
}

const _: () = assert!(size_of::<Stat>() == 144);

unsafe extern "C" fn fstat(file: c_int, to: *mut Stat) -> c_int {
    // SAFETY: the caller's descriptor, which is not closed here.
    let file = ManuallyDrop::new(unsafe { File::from_raw_fd(file) });
    // SAFETY: the caller's place.
    unsafe { tell(file.metadata(), to) }
}

unsafe extern "C" fn stat(path: *const c_char, to: *mut Stat) -> c_int {
    // SAFETY: the caller's path.
    let path = unsafe { CStr::from_ptr(path) };
    let is = std::fs::metadata(OsStr::from_bytes(path.to_bytes()));
    // SAFETY: the caller's place.
    unsafe { tell(is, to) }
}

unsafe extern "C" fn lstat(path: *const c_char, to: *mut Stat) -> c_int {
    // SAFETY: the caller's path.
    let path = unsafe { CStr::from_ptr(path) };
    let is = std::fs::symlink_metadata(OsStr::from_bytes(path.to_bytes()));
    // SAFETY: the caller's place.
    unsafe { tell(is, to) }
}

/// The same of what a directory has.
unsafe extern "C" fn stat_in(
    directory: c_int,
    name: *const c_char,
    to: *mut Stat,
    flags: c_int,
) -> c_int {
    const AT_SYMLINK_NOFOLLOW: c_int = 0x20;
    const O_CLOEXEC: c_int = 0x8_0000;
    const O_NOFOLLOW: c_int = 0x8000;
    const O_PATH: c_int = 0x20_0000;
    if directory < 0 || flags & !AT_SYMLINK_NOFOLLOW != 0 {
        stop!("_fstatat has no answer yet for the directory {directory} and the flags {flags:#x}");
    }
    let stays = if flags == 0 { 0 } else { O_NOFOLLOW };
    // SAFETY: the caller's directory and name. What is opened is not read, only looked at.
    let file = unsafe { linux::openat(directory, name, O_PATH | O_CLOEXEC | stays) };
    if from(file.into()) == -1 {
        return -1;
    }
    // SAFETY: opened here, and closed at the end.
    let file = unsafe { File::from_raw_fd(file) };
    // SAFETY: the caller's place.
    unsafe { tell(file.metadata(), to) }
}

/// The rights as of `mkdir`.
unsafe extern "C" fn chmod(path: *const c_char, rights: u16) -> c_int {
    // SAFETY: the caller's path.
    from(unsafe { linux::chmod(path, rights.into()) }.into()) as c_int
}

unsafe extern "C" fn truncate(file: c_int, size: i64) -> c_int {
    // SAFETY: the caller's descriptor.
    from(unsafe { linux::ftruncate(file, size) }.into()) as c_int
}

/// Writes what Linux has just said of a file, or failed to say, in Apple's form.
///
/// # Safety
///
/// `to` has room for it.
unsafe fn tell(is: std::io::Result<Metadata>, to: *mut Stat) -> c_int {
    let Ok(is) = is else {
        return from(-1) as c_int;
    };
    let changed = [is.ctime(), is.ctime_nsec()];
    let stat = Stat {
        dev: is.dev() as i32,
        mode: is.mode() as u16,
        nlink: is.nlink() as u16,
        ino: is.ino(),
        uid: is.uid(),
        gid: is.gid(),
        rdev: is.rdev() as i32,
        // Linux may not know when a file was made: not later than its last change.
        times: [
            [is.atime(), is.atime_nsec()],
            [is.mtime(), is.mtime_nsec()],
            changed,
            changed,
        ],
        size: is.size() as i64,
        blocks: is.blocks() as i64,
        blksize: is.blksize() as i32,
        flags: 0,
        gen_: 0,
        spare: 0,
        more: [0; 2],
    };
    // SAFETY: the caller's place for a `struct stat`.
    unsafe { to.write(stat) };
    0
}

/// The rights are 16 bits on an iPhone, and mean the same.
unsafe extern "C" fn mkdir(path: *const c_char, rights: u16) -> c_int {
    // SAFETY: the caller's path.
    from(unsafe { linux::mkdir(path, rights.into()) }.into()) as c_int
}

unsafe extern "C" fn rename(old: *const c_char, new: *const c_char) -> c_int {
    // SAFETY: the caller's paths.
    from(unsafe { linux::rename(old, new) }.into()) as c_int
}

unsafe extern "C" fn unlink(path: *const c_char) -> c_int {
    // SAFETY: the caller's path.
    from(unsafe { linux::unlink(path) }.into()) as c_int
}

unsafe extern "C" fn unlink_in(directory: c_int, path: *const c_char, flags: c_int) -> c_int {
    // AT_REMOVEDIR: it is a directory.
    let flags = match flags {
        0 => 0,
        0x80 => 0x200,
        _ => stop!("_unlinkat has no answer yet for the flags {flags:#x}"),
    };
    let directory = directory_of("_unlinkat", directory);
    // SAFETY: the caller's directory and path.
    from(unsafe { linux::unlinkat(directory, path, flags) }.into()) as c_int
}

unsafe extern "C" fn lseek(file: c_int, offset: i64, whence: c_int) -> i64 {
    // From the start, from here, from the end: the same numbers on both.
    if !(0..=2).contains(&whence) {
        stop!("_lseek has no answer yet for {whence}");
    }
    // SAFETY: the caller's descriptor.
    from(unsafe { linux::lseek(file, offset, whence) })
}

unsafe extern "C" fn read(file: c_int, to: *mut c_void, size: usize) -> isize {
    if !network::hears(file) {
        return -1;
    }
    // SAFETY: the caller's descriptor and memory.
    from(unsafe { linux::read(file, to, size) } as i64) as isize
}

unsafe extern "C" fn write(file: c_int, bytes: *const c_void, size: usize) -> isize {
    if matches!(file, 1 | 2) && !bytes.is_null() {
        // SAFETY: the caller's memory.
        uikit::says(unsafe { std::slice::from_raw_parts(bytes.cast(), size) });
    }
    if !network::sends(file) {
        return -1;
    }
    // SAFETY: the caller's descriptor and memory.
    from(unsafe { linux::write(file, bytes, size) } as i64) as isize
}

/// Its parts are an address and a size each, on both systems.
unsafe extern "C" fn writev(file: c_int, parts: *const c_void, count: c_int) -> isize {
    if !network::sends(file) {
        return -1;
    }
    // SAFETY: the caller's descriptor and list.
    from(unsafe { linux::writev(file, parts, count) } as i64) as isize
}
