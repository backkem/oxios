//! What the program was started with.

use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::ptr;
use std::sync::OnceLock;

use super::{Entry, answers};
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "__NSGetArgc" => count,
    "__NSGetArgv" => texts,
};

/// The addresses of C's `argc` and `argv`, which stay until the end.
static PLACES: OnceLock<(usize, usize)> = OnceLock::new();

/// Keeps `args` as a program of C has them: how many, and the addresses of the texts with a null after the last.
pub fn keep(args: Vec<OsString>) -> (c_int, *mut *mut c_char) {
    let mut texts: Vec<*mut c_char> = args
        .into_iter()
        .filter_map(|arg| Some(CString::new(arg.into_vec()).ok()?.into_raw()))
        .collect();
    let count = c_int::try_from(texts.len()).unwrap_or(c_int::MAX);
    texts.push(ptr::null_mut());
    let texts = Box::leak(texts.into_boxed_slice()).as_mut_ptr();
    let places = (
        Box::into_raw(Box::new(count)).expose_provenance(),
        Box::into_raw(Box::new(texts)).expose_provenance(),
    );
    if PLACES.set(places).is_err() {
        stop!("the program's arguments are there twice");
    }
    (count, texts)
}

fn places() -> (usize, usize) {
    *PLACES
        .get()
        .unwrap_or_else(|| stop!("the program has no arguments yet"))
}

/// `int *_NSGetArgc(void)`
extern "C" fn count() -> *mut c_int {
    ptr::with_exposed_provenance_mut(places().0)
}

/// `char ***_NSGetArgv(void)`
extern "C" fn texts() -> *mut *mut *mut c_char {
    ptr::with_exposed_provenance_mut(places().1)
}

/// The program's file.
pub fn program() -> PathBuf {
    // SAFETY: `keep` put the texts there for good, and the first is the program's name.
    let name = unsafe { CStr::from_ptr(**texts()) };
    PathBuf::from(OsStr::from_bytes(name.to_bytes()))
}
