//! Where an app may keep files.

use std::ffi::CStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use oxios_objc::pool;

use crate::ffi;

/// The directory for what an app keeps for itself, which is there: `Library/Application Support` in its own part of the
/// phone. It stays when the app is updated, and goes with it when that is taken off.
///
/// # Errors
///
/// If it is not there and cannot be made.
pub fn directory() -> io::Result<PathBuf> {
    let home = pool(|| {
        // SAFETY: the function takes nothing and gives a text; its bytes are copied while the text is there.
        let bytes = unsafe { CStr::from_ptr(ffi::BYTES.send(ffi::NSHomeDirectory())) };
        PathBuf::from(std::ffi::OsStr::from_bytes(bytes.to_bytes()))
    });
    let directory = home.join("Library/Application Support");
    std::fs::create_dir_all(&directory)?;
    Ok(directory)
}
