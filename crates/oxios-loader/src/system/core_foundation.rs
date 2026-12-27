//! What is needed of Core Foundation: its texts, arrays and dictionaries, a file's address, and how each is held and let go.
//!
//! A text of its is an `NSString` and an array of its an `NSArray`, as Apple's documentation has it ("toll-free bridged").

use std::ffi::c_void;
use std::sync::Arc;

use super::foundation::{PLAIN, Text, Things, nothing, string_of};
use super::objects::{Held, Id, Kind, body, kind_of, release};
use super::{Entry, answers};
use crate::stop::stop;

pub const LIBRARY: &str = "/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation";

pub const ANSWERS: &[Entry] = answers! {
    "_CFArrayGetCount" => count,
    "_CFArrayGetValueAtIndex" => value_at,
    "_CFDictionaryCreate" => dictionary,
    "_CFGetTypeID" => type_of,
    "_CFRelease" => let_go,
    "_CFRetain" => hold,
    "_CFStringCreateWithBytes" => string,
    "_CFStringGetBytes" => bytes,
    "_CFStringGetLength" => length,
    "_CFURLCopyFileSystemPath" => path_of,
    "_CFURLGetTypeID" => type_of_url,
};

pub const KINDS: &[Kind] = &[
    Kind {
        name: "CFDictionary",
        ..PLAIN
    },
    Kind {
        name: "CFURL",
        ..PLAIN
    },
];

/// The address of the file at a path.
struct File(&'static str);

/// `CFRange`.
#[repr(C)]
pub struct Range {
    location: isize,
    length: isize,
}

/// The kinds that a program can tell apart by a number. Apple's reference says of the numbers that they change.
const TYPES: [&str; 4] = ["NSString", "NSArray", "CFDictionary", "CFURL"];

fn type_named(kind: &str) -> usize {
    match TYPES.iter().position(|known| *known == kind) {
        Some(at) => at + 1,
        None => stop!("_CFGetTypeID has no answer yet for {kind}"),
    }
}

extern "C" fn type_of(object: Id) -> usize {
    type_named(&kind_of(object, "_CFGetTypeID"))
}

extern "C" fn type_of_url() -> usize {
    type_named("CFURL")
}

/// Unlike `objc_retain`, it is not to be given nothing.
extern "C" fn hold(object: Id) -> Id {
    Held::keep(object, "_CFRetain").give()
}

/// As above.
extern "C" fn let_go(object: Id) {
    if object == Id::NONE {
        stop!("_CFRelease is given nothing");
    }
    release(object);
}

extern "C" fn count(array: Id) -> isize {
    body::<Things>(array, "_CFArrayGetCount").0.len() as isize
}

/// The array's own: who wants it for longer holds it.
extern "C" fn value_at(array: Id, at: isize) -> Id {
    let things = body::<Things>(array, "_CFArrayGetValueAtIndex");
    match usize::try_from(at).ok().and_then(|at| things.0.get(at)) {
        Some(object) => object.id(),
        None => stop!(
            "_CFArrayGetValueAtIndex is asked for {at} of {}",
            things.0.len()
        ),
    }
}

/// An empty one is all that a program here has made.
extern "C" fn dictionary(
    allocator: Id,
    _keys: *const Id,
    _values: *const Id,
    count: isize,
    _of_keys: *const c_void,
    _of_values: *const c_void,
) -> Id {
    if allocator != Id::NONE || count != 0 {
        stop!("_CFDictionaryCreate has no answer yet for {count} pairs, or an allocator");
    }
    Held::new("CFDictionary", nothing()).give()
}

/// Stops the run for an encoding that is not kCFStringEncodingUTF8, or a form with a mark at its beginning.
fn only_utf8(encoding: u32, external: bool, call: &str) {
    if (encoding, external) != (0x0800_0100, false) {
        stop!("{call} has no answer yet for the encoding {encoding:#x}, external: {external}");
    }
}

/// Bytes that are no text give nothing.
unsafe extern "C" fn string(
    allocator: Id,
    bytes: *const u8,
    count: isize,
    encoding: u32,
    external: bool,
) -> Id {
    const CALL: &str = "_CFStringCreateWithBytes";
    only_utf8(encoding, external, CALL);
    let Ok(count) = usize::try_from(count) else {
        stop!("{CALL} is given {count} bytes");
    };
    if allocator != Id::NONE || bytes.is_null() {
        stop!("{CALL} has no answer yet for an allocator, or for no bytes");
    }
    // SAFETY: so many bytes of the caller's.
    let bytes = unsafe { std::slice::from_raw_parts(bytes, count) };
    std::str::from_utf8(bytes).map_or(Id::NONE, |text| string_of(text).give())
}

/// How many UTF-16 has of it.
extern "C" fn length(string: Id) -> isize {
    let text = body::<Text>(string, "_CFStringGetLength");
    text.0.encode_utf16().count() as isize
}

/// Writes of the characters in `range` as many as there is room for, each whole. Gives how many of UTF-16's that were, and
/// in `used` how many bytes. With no buffer it only counts.
#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn bytes(
    string: Id,
    range: Range,
    encoding: u32,
    _loss: u8,
    external: bool,
    buffer: *mut u8,
    room: isize,
    used: *mut isize,
) -> isize {
    const CALL: &str = "_CFStringGetBytes";
    only_utf8(encoding, external, CALL);
    let text = body::<Text>(string, CALL);
    let Some((all, _)) = part(&text.0, &range) else {
        stop!(
            "{CALL} is asked for {} from {}, which are not whole characters of the text",
            range.length,
            range.location
        );
    };
    let room = match buffer.is_null() {
        true => all.len(),
        false => usize::try_from(room).unwrap_or(0),
    };
    let fits = &all[..all.floor_char_boundary(room)];
    // SAFETY: the caller's room for so many, and its place for a number, if it has them.
    unsafe {
        if !buffer.is_null() {
            buffer.copy_from_nonoverlapping(fits.as_ptr(), fits.len());
        }
        if !used.is_null() {
            used.write(fits.len() as isize);
        }
    }
    fits.encode_utf16().count() as isize
}

/// What of `text` lies in `range`, which counts as UTF-16 does, and what comes after.
fn part<'t>(text: &'t str, range: &Range) -> Option<(&'t str, &'t str)> {
    let cut = |text: &'t str, at: isize| {
        let mut left = usize::try_from(at).ok()?;
        for (byte, letter) in text.char_indices() {
            if left == 0 {
                return Some(text.split_at(byte));
            }
            left = left.checked_sub(letter.len_utf16())?;
        }
        (left == 0).then_some((text, ""))
    };
    cut(cut(text, range.location)?.1, range.length)
}

/// Stops the run if `range` does not lie in `text`.
pub fn in_text(string: Id, range: &Range, call: &str) {
    if part(&body::<Text>(string, call).0, range).is_none() {
        stop!("{call} is given a range that is not in its text");
    }
}

/// The path as POSIX writes one, which is style 0.
extern "C" fn path_of(url: Id, style: isize) -> Id {
    const CALL: &str = "_CFURLCopyFileSystemPath";
    if style != 0 {
        stop!("{CALL} has no answer yet for the style {style}");
    }
    string_of(body::<File>(url, CALL).0).give()
}

/// The address of the file at `path`.
pub fn file(path: &'static str) -> Held {
    Held::new("CFURL", Arc::new(File(path)))
}
