//! A library that a program opens while it runs. There is one, Vulkan's, and only in a loader built with the feature
//! `vulkan`: all that is drawn is then drawn by a library of Linux's, which the image has as `libvulkan.so.1`.
//!
//! An iPhone has no library of this name; an app would bring one along that draws by Metal. The program is handed
//! Linux's own functions, for ARM64 has the same convention for them on both systems: none has a variable number of
//! arguments. (Arguments smaller than eight bytes that no register is left for lie otherwise on an iPhone's stack; no
//! function that was called yet has such.)

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

use super::{Entry, answers};
use crate::linux;
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_dlclose" => close,
    "_dlerror" => error,
    "_dlopen" => open,
    "_dlsym" => symbol,
};

/// The name a program knows it by, and Linux's.
const NAME: &CStr = c"libvulkan.dylib";
const LINUX: &CStr = c"libvulkan.so.1";
/// By this one a program gets all others.
const FIND: &CStr = c"vkGetInstanceProcAddr";

thread_local! {
    static ERROR: Cell<Option<&'static CStr>> = const { Cell::new(None) };
}

unsafe extern "C" fn open(name: *const c_char, _: c_int) -> *mut c_void {
    const RTLD_NOW: c_int = 2;
    if name.is_null() {
        stop!("_dlopen is asked for the program itself");
    }
    // SAFETY: a text of the caller's.
    if unsafe { CStr::from_ptr(name) } != NAME {
        ERROR.set(Some(c"no such library here"));
        return ptr::null_mut();
    }
    // SAFETY: a text.
    let library = unsafe { linux::dlopen(LINUX.as_ptr(), RTLD_NOW) };
    if library.is_null() {
        // SAFETY: after an error there is a text.
        let why = unsafe { CStr::from_ptr(linux::dlerror()) };
        stop!("{}", why.to_string_lossy());
    }
    library
}

unsafe extern "C" fn symbol(library: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: a text of the caller's.
    let asked = unsafe { CStr::from_ptr(name) };
    if asked != FIND {
        stop!("_dlsym is asked for {asked:?}");
    }
    // SAFETY: what `open` gave: there is no other.
    unsafe { linux::dlsym(library, name) }
}

/// It stays open: another opening gives it again.
extern "C" fn close(_: *mut c_void) -> c_int {
    0
}

extern "C" fn error() -> *const c_char {
    ERROR.take().map_or(ptr::null(), CStr::as_ptr)
}
