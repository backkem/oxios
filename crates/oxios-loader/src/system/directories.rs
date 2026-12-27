//! Directories: read by an entry at a time, in a form of Apple's.

use std::collections::VecDeque;
use std::ffi::{CStr, OsStr, c_char, c_int};
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirEntryExt, FileTypeExt, MetadataExt};
use std::path::Path;

use super::errors::{self, from};
use super::{Entry, answers};
use crate::linux;

pub const ANSWERS: &[Entry] = answers! {
    "_opendir" => open,
    "_fdopendir" => open_file,
    "_readdir" => read,
    "_closedir" => close,
    "_dirfd" => file_of,
    "_getcwd" => current,
    "_rmdir" => remove,
    "_readlink" => read_link,
};

/// Apple's `struct dirent`.
#[repr(C)]
struct Said {
    file: u64,
    next: u64,
    /// The size of this one.
    size: u16,
    length: u16,
    kind: u8,
    name: [u8; 1024],
}

/// A directory that is read: what was in it when it was opened.
struct Directory {
    is: File,
    left: VecDeque<Named>,
    said: Said,
}

const DIRECTORY: u8 = 4;

/// Its number, what it is, its name.
type Named = (u64, u8, Vec<u8>);

unsafe extern "C" fn open(path: *const c_char) -> *mut Directory {
    // SAFETY: the caller's path.
    let path = unsafe { CStr::from_ptr(path) };
    let path = Path::new(OsStr::from_bytes(path.to_bytes()));
    opened(all(path).and_then(|left| Ok((File::open(path)?, left))))
}

/// The directory is `file` from now on, which the program had opened.
unsafe extern "C" fn open_file(file: c_int) -> *mut Directory {
    let left = all(Path::new(&format!("/proc/self/fd/{file}")));
    // SAFETY: the caller gives its descriptor away.
    opened(left.map(|left| (unsafe { File::from_raw_fd(file) }, left)))
}

fn opened(directory: std::io::Result<(File, VecDeque<Named>)>) -> *mut Directory {
    match directory {
        Ok((is, left)) => Box::into_raw(Box::new(Directory {
            is,
            left,
            said: Said {
                file: 0,
                next: 0,
                size: size_of::<Said>() as u16,
                length: 0,
                kind: 0,
                name: [0; 1024],
            },
        })),
        Err(why) => {
            errors::set(why.raw_os_error().unwrap_or(0));
            std::ptr::null_mut()
        }
    }
}

/// What is in it, itself and the one it is in first, as every system has them.
fn all(path: &Path) -> std::io::Result<VecDeque<Named>> {
    let mut all = VecDeque::new();
    let entries = std::fs::read_dir(path)?;
    for name in [".", ".."] {
        let file = std::fs::metadata(path.join(name))?.ino();
        all.push_back((file, DIRECTORY, name.into()));
    }
    for entry in entries {
        let entry = entry?;
        let is = entry.file_type()?;
        // The numbers of both systems.
        let kind = match () {
            () if is.is_fifo() => 1,
            () if is.is_char_device() => 2,
            () if is.is_dir() => DIRECTORY,
            () if is.is_block_device() => 6,
            () if is.is_file() => 8,
            () if is.is_symlink() => 10,
            () if is.is_socket() => 12,
            () => 0,
        };
        all.push_back((entry.ino(), kind, entry.file_name().into_vec()));
    }
    Ok(all)
}

/// The next entry, which stays until the one after it is asked for; null after the last.
unsafe extern "C" fn read(directory: *mut Directory) -> *mut Said {
    // SAFETY: made by `open`, and its reader is one thread.
    let directory = unsafe { &mut *directory };
    let Some((file, kind, name)) = directory.left.pop_front() else {
        return std::ptr::null_mut();
    };
    let said = &mut directory.said;
    said.next += 1;
    // Linux's names have 255 bytes at most.
    said.name[..name.len()].copy_from_slice(&name);
    said.name[name.len()] = 0;
    (said.file, said.kind, said.length) = (file, kind, name.len() as u16);
    said
}

/// Its descriptor, which stays its own.
unsafe extern "C" fn file_of(directory: *mut Directory) -> c_int {
    // SAFETY: made by `open`.
    unsafe { &*directory }.is.as_raw_fd()
}

unsafe extern "C" fn close(directory: *mut Directory) -> c_int {
    // SAFETY: made by `open`, and the caller gives it back.
    drop(unsafe { Box::from_raw(directory) });
    0
}

unsafe extern "C" fn current(to: *mut c_char, size: usize) -> *mut c_char {
    // SAFETY: the caller's place, or none, for which both systems make one.
    let done = unsafe { linux::getcwd(to, size) };
    if done.is_null() {
        from(-1);
    }
    done
}

unsafe extern "C" fn read_link(path: *const c_char, to: *mut c_char, size: usize) -> isize {
    // SAFETY: the caller's path and place.
    from(unsafe { linux::readlink(path, to, size) } as i64) as isize
}

unsafe extern "C" fn remove(path: *const c_char) -> c_int {
    // SAFETY: the caller's path.
    from(unsafe { linux::rmdir(path) }.into()) as c_int
}
