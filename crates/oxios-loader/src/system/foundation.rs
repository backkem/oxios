//! What is needed of Foundation: texts, sets and arrays, and the main thread's loop.

use std::ffi::{CString, c_char};
use std::sync::{Arc, LazyLock};

use super::objects::{Body, Held, Id, Kind, alloc, body, init, messages, new, release, text};
use super::{Entry, uikit};
use crate::stop::stop;

pub const LIBRARY: &str = "/System/Library/Frameworks/Foundation.framework/Foundation";

pub const ANSWERS: &[Entry] = &[
    ("_NSRunLoopCommonModes", || *COMMON_MODES),
    ("_NSHomeDirectory", || home as *const () as usize),
    ("_NSSearchPathForDirectoriesInDomains", || {
        directories as *const () as usize
    }),
];

pub const KINDS: &[Kind] = &[
    Kind {
        name: "NSObject",
        parent: "",
        main: false,
        make: Some(nothing),
        own: messages! {
            "init" "@@:" => init,
            "performSelectorOnMainThread:withObject:waitUntilDone:" "v@::@B" => uikit::on_main,
        },
        class: messages! {
            "alloc" "@@:" => alloc,
            "new" "@@:" => new,
        },
    },
    Kind {
        name: "Protocol",
        ..PLAIN
    },
    Kind {
        name: "NSString",
        own: messages! {
            "UTF8String" "*@:" => bytes,
            "lengthOfBytesUsingEncoding:" "Q@:Q" => length,
        },
        class: messages! { "stringWithUTF8String:" "@@:*" => string, },
        ..PLAIN
    },
    Kind {
        name: "NSSet",
        own: messages! { "allObjects" "@@:" => all_objects, },
        ..PLAIN
    },
    Kind {
        name: "NSArray",
        make: Some(|| Arc::new(Things(Vec::new()))),
        own: messages! {
            "initWithObjects:count:" "@@:r^@Q" => array_with,
            "countByEnumeratingWithState:objects:count:" "Q@:^{?=Q^@^Q[5Q]}^@Q" => some_of,
            "count" "Q@:" => count,
            "objectAtIndex:" "@@:Q" => object_at,
        },
        class: messages! {
            "alloc" "@@:" => alloc,
            "arrayWithObject:" "@@:@" => array_of,
        },
        ..PLAIN
    },
    Kind {
        name: "NSRunLoop",
        class: messages! { "mainRunLoop" "@@:" => main_loop, },
        ..PLAIN
    },
];

/// A class that a program makes no object of.
pub const PLAIN: Kind = Kind {
    name: "",
    parent: "NSObject",
    main: false,
    make: None,
    own: &[],
    class: &[],
};

/// The body of an object that is only itself.
pub struct Nothing;

pub fn nothing() -> Body {
    Arc::new(Nothing)
}

/// An `NSString`.
pub struct Text(pub String);

/// An `NSSet` or an `NSArray`.
pub struct Things(pub Vec<Held>);

/// The address of a constant that is the address of an object: what a program takes from a library as a value.
pub fn constant(object: Held) -> usize {
    (&raw const *Box::leak(Box::new(object.give()))).expose_provenance()
}

static COMMON_MODES: LazyLock<usize> =
    LazyLock::new(|| constant(string_of("NSRunLoopCommonModes")));

/// Whether `id` is the text of that constant.
pub fn is_common_modes(id: Id) -> bool {
    is_constant(id, *COMMON_MODES)
}

/// Whether `id` is the object of the constant at `at`, which [`constant`] gave.
pub fn is_constant(id: Id, at: usize) -> bool {
    // SAFETY: `constant` put an object's address there for good.
    id == unsafe { *std::ptr::with_exposed_provenance::<Id>(at) }
}

pub fn string_of(text: &str) -> Held {
    Held::new("NSString", Arc::new(Text(text.to_owned())))
}

unsafe extern "C" fn string(_class: Id, _selector: usize, from: *const c_char) -> Id {
    // SAFETY: the program's text.
    string_of(&unsafe { text(from, "stringWithUTF8String:") }).lend()
}

/// The bytes stay for the whole run; on a phone they go with the text, or with the pool.
extern "C" fn bytes(string: Id, _selector: usize) -> *const c_char {
    let text = body::<Text>(string, "UTF8String").0.clone();
    CString::new(text).unwrap_or_default().into_raw()
}

/// How many bytes `UTF8String` has, without its end.
extern "C" fn length(string: Id, _selector: usize, encoding: usize) -> usize {
    // NSUTF8StringEncoding.
    if encoding != 4 {
        stop!("lengthOfBytesUsingEncoding: has no answer yet for the encoding {encoding}");
    }
    body::<Text>(string, "lengthOfBytesUsingEncoding:").0.len()
}

extern "C" fn array_of(_class: Id, _selector: usize, object: Id) -> Id {
    let object = Held::keep(object, "arrayWithObject:");
    Held::new("NSArray", Arc::new(Things(vec![object]))).lend()
}

/// What is begun is another object than `alloc` gave, as Apple's documentation allows.
unsafe extern "C" fn array_with(
    array: Id,
    _selector: usize,
    objects: *const Id,
    count: usize,
) -> Id {
    release(array);
    // SAFETY: so many of the caller's.
    let objects = (0..count).map(|at| unsafe { objects.add(at).read() });
    let objects = objects.map(|object| Held::keep(object, "initWithObjects:count:"));
    Held::new("NSArray", Arc::new(Things(objects.collect()))).give()
}

/// `NSFastEnumerationState`.
#[repr(C)]
struct Going {
    /// How many were given.
    state: usize,
    items: *mut Id,
    /// A number that changes when the array does.
    changes: *const usize,
    extra: [usize; 5],
}

/// Hands over the next of an array, as many as the caller has room for.
unsafe extern "C" fn some_of(
    array: Id,
    _selector: usize,
    going: *mut Going,
    room: *mut Id,
    count: usize,
) -> usize {
    static NEVER: usize = 0;
    let things = body::<Things>(array, "countByEnumeratingWithState:objects:count:");
    // SAFETY: the caller's state, which it cleared before the first call, and its room for so many.
    unsafe {
        let begin = (*going).state;
        let some = things.0.iter().skip(begin).take(count);
        let some = some.enumerate().map(|(at, thing)| {
            room.add(at).write(thing.id());
        });
        let some = some.count();
        (*going).state = begin + some;
        (*going).items = room;
        (*going).changes = &raw const NEVER;
        some
    }
}

/// The app's own part of the phone.
const HOME: &str = "/container";

/// Of what an iPhone has there, `Library` alone is made.
extern "C" fn home() -> Id {
    if let Err(why) = std::fs::create_dir_all(format!("{HOME}/Library")) {
        stop!("{HOME}: {why}");
    }
    string_of(HOME).lend()
}

/// Where a kind of file may lie, the app's own place first and the system's last. A phone too names some that are not there.
extern "C" fn directories(kind: usize, domains: usize, whole: bool) -> Id {
    // NSLibraryDirectory, NSAllDomainsMask.
    if (kind, domains, whole) != (5, 0xffff, true) {
        stop!("_NSSearchPathForDirectoriesInDomains has no answer yet for {kind} in {domains:#x}");
    }
    let own = format!("{HOME}/Library");
    let all = [own.as_str(), "/Library", "/System/Library"].map(string_of);
    Held::new("NSArray", Arc::new(Things(all.into()))).lend()
}

/// A set has no order, and a program may not count on one: they come the other way round than they went in.
extern "C" fn all_objects(set: Id, _selector: usize) -> Id {
    let things = body::<Things>(set, "allObjects");
    let turned = things.0.iter().rev().cloned().collect();
    Held::new("NSArray", Arc::new(Things(turned))).lend()
}

extern "C" fn count(array: Id, _selector: usize) -> usize {
    body::<Things>(array, "count").0.len()
}

extern "C" fn object_at(array: Id, _selector: usize, at: usize) -> Id {
    let things = body::<Things>(array, "objectAtIndex:");
    match things.0.get(at) {
        Some(object) => object.id(),
        None => stop!("objectAtIndex: is asked for {at} of {}", things.0.len()),
    }
}

extern "C" fn main_loop(_class: Id, _selector: usize) -> Id {
    static LOOP: LazyLock<Held> = LazyLock::new(|| Held::new("NSRunLoop", nothing()));
    LOOP.id()
}
