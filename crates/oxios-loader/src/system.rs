//! What the program finds of Apple's system: for each function that one of our programs takes of a library, one
//! written here.
//!
//! Each has the signature an iPhone's has, which is not always Linux's: what differs is said where it is answered.
//! An argument that no program here has passed yet has no answer, and stops the run ([`stop`](crate::stop)).

pub mod arguments;
mod directories;
mod dispatch;
mod errors;
mod events;
mod files;
mod foundation;
mod graphics;
mod layers;
mod memory;
mod network;
mod numbers;
mod objects;
mod processor;
mod signals;
mod sockets;
pub mod thread_locals;
pub mod threads;
pub mod uikit;
pub mod unwind;
#[cfg(feature = "vulkan")]
mod vulkan;

use std::ffi::{c_int, c_void};

use oxios_macho::Import;

use crate::linux::{self, Time};
use crate::stop::stop;

/// The address of a function.
macro_rules! answers {
    ($($symbol:literal => $function:expr,)*) => { &[$(($symbol, || $function as *const () as usize)),*] };
}
use answers;

/// Functions that are there and stop the run when they are called: the standard library brings them along for what
/// our programs have not done yet.
macro_rules! refusals {
    ($($symbol:literal)*) => {
        &[$(($symbol, || {
            extern "C" fn refuse() -> ! {
                stop!("the program calls {}, which has no answer yet", $symbol)
            }
            refuse as *const () as usize
        })),*]
    };
}

use refusals;

/// A symbol and what gives its address.
type Entry = (&'static str, fn() -> usize);

const ANSWERS: &[Entry] = answers! {
    "_abort" => linux::abort,
    "_exit" => exit_now,
    "_getpid" => getpid,
    "_getenv" => linux::getenv,

    "_malloc" => linux::malloc,
    "_calloc" => linux::calloc,
    "_realloc" => realloc,
    "_free" => free,
    "_posix_memalign" => linux::posix_memalign,
    "_bzero" => bzero,
    "_CCRandomGenerateBytes" => random,
    "_memcmp" => linux::memcmp,
    "_memcpy" => linux::memcpy,
    "_memmove" => linux::memmove,
    "_memset" => linux::memset,
    "_memset_pattern16" => set_pattern,
    "_strlen" => linux::strlen,

    "_clock_gettime" => clock_gettime,
    "_clock_getres" => clock_getres,
    "_gettimeofday" => time_of_day,
    "_nanosleep" => nanosleep,
    "_sys_icache_invalidate" => icache_invalidate,
};

const REFUSALS: &[Entry] = refusals! {
    // To open again a standard stream that was closed.
    "_dup"
    // To give a file other times.
    "_fsetattrlist"
    // To say in a backtrace what lies where, and to unwind through tables of a form that is not used here.
    "__Unwind_Backtrace"
    "__Unwind_GetDataRelBase"
    "__Unwind_GetTextRelBase"
    "__dyld_get_image_header"
    "__dyld_get_image_name"
    "__dyld_get_image_vmaddr_slide"
    "__dyld_image_count"
    // Of Wasmtime: to tell apart who writes a profile, and to hear by Mach's messages of what goes wrong.
    "_getpid"
    "_mach_msg"
    "_mach_port_allocate"
    "_mach_port_deallocate"
    "_mach_port_destroy"
    "_mach_port_insert_right"
    "_mach_thread_self"
    "_pthread_atfork"
    "_thread_get_state"
    "_thread_set_exception_ports"
    "_thread_set_state"
    // Of WebGPU's library, to wait and to draw by Metal: there is no GPU for that here.
    "__Block_copy"
    "__Block_release"
    "_dispatch_data_create"
    "_mach_absolute_time"
    "_mach_timebase_info"
    // Of the crate `objc2`.
    "_pthread_main_np"
};

/// To look for a font of the system's.
const CORE_FOUNDATION: &[Entry] = refusals! {
    "_CFDictionaryCreate"
    "_CFRelease"
    "_CFStringCreateWithBytes"
    "_CFStringGetBytes"
    "_CFStringGetLength"
};

const CORE_TEXT: &[Entry] = refusals! {
    "_CTFontCopyFamilyName"
    "_CTFontCreateForString"
    "_CTFontCreateForStringWithLanguage"
    "_CTFontCreateWithFontDescriptor"
    "_CTFontDescriptorCreateWithAttributes"
};

/// To put a layer for Vulkan into a window.
const OBJECTS: &[Entry] = refusals! {
    "_class_addIvar"
    "_class_getInstanceVariable"
    "_class_getName"
    "_class_isMetaClass"
    "_class_respondsToSelector"
    "_ivar_getOffset"
    "_objc_destroyWeak"
    "_objc_disposeClassPair"
    "_objc_initWeak"
    "_objc_loadWeakRetained"
    "_objc_msgSendSuper"
    "_objc_retainAutoreleasedReturnValue"
    "_sel_getName"
};

const METAL: &[Entry] = answers! {
    "_MTLCreateSystemDefaultDevice" => no_gpu,
};

const FOUNDATION: &[Entry] = &[("_NSKeyValueChangeNewKey", || {
    (&raw const NOTHING).expose_provenance()
})];

/// Values that are read before a function above stops the run.
const VALUES: &[Entry] = &[
    ("_NDR_record", || (&raw const NOTHING).expose_provenance()),
    ("_mach_task_self_", || {
        (&raw const NOTHING).expose_provenance()
    }),
    ("__NSConcreteStackBlock", || {
        (&raw const NOTHING).expose_provenance()
    }),
];

static NOTHING: u64 = 0;

/// Every library, with what it has.
const LIBRARIES: &[(&str, &[&[Entry]])] = &[
    (
        "/usr/lib/libSystem.B.dylib",
        &[
            ANSWERS,
            arguments::ANSWERS,
            directories::ANSWERS,
            dispatch::ANSWERS,
            errors::ANSWERS,
            events::ANSWERS,
            files::ANSWERS,
            memory::ANSWERS,
            processor::ANSWERS,
            numbers::ANSWERS,
            signals::ANSWERS,
            sockets::ANSWERS,
            sockets::REFUSALS,
            unwind::ANSWERS,
            #[cfg(feature = "vulkan")]
            vulkan::ANSWERS,
            VALUES,
            thread_locals::ANSWERS,
            threads::ANSWERS,
            REFUSALS,
        ],
    ),
    (
        "/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation",
        &[CORE_FOUNDATION],
    ),
    (
        "/System/Library/Frameworks/CoreText.framework/CoreText",
        &[CORE_TEXT],
    ),
    // Brought along by the crate `libc`; nobody takes anything of it.
    ("/usr/lib/libiconv.2.dylib", &[]),
    ("/System/Library/Frameworks/Metal.framework/Metal", &[METAL]),
    (objects::LIBRARY, &[objects::ANSWERS, OBJECTS]),
    (foundation::LIBRARY, &[foundation::ANSWERS, FOUNDATION]),
    (graphics::LIBRARY, &[graphics::ANSWERS, graphics::VALUES]),
    (layers::LIBRARY, &[layers::ANSWERS]),
    (uikit::LIBRARY, &[uikit::ANSWERS]),
];

/// The address that answers `import`, if one does.
pub fn answer(import: &Import) -> Option<usize> {
    let (_, tables) = LIBRARIES
        .iter()
        .find(|(library, _)| import.library == *library)?;
    let mut all = tables.iter().copied().flatten();
    let (_, address) = all.find(|(symbol, _)| import.name == *symbol)?;
    Some(address())
}

/// The end of the program, when its `main` is back. C++'s standard has the thread that ends it give up its own
/// variables first; that iOS does so too is for a phone to confirm.
pub fn exit(code: c_int) -> ! {
    thread_locals::end();
    // SAFETY: it takes any number. Of the program nothing is left to be done, and of this loader neither.
    unsafe { linux::_exit(code) }
}

/// C's `exit`, from whatever thread: what is to be done at the end is done, and nothing of the program is.
extern "C" fn exit_now(code: c_int) -> ! {
    exit(code)
}

/// What a phone says that has no GPU for Metal, as Apple's reference has it: none.
extern "C" fn no_gpu() -> *mut c_void {
    std::ptr::null_mut()
}

extern "C" fn getpid() -> c_int {
    std::process::id() as c_int
}

/// Memory that an image still needs is not given back unseen.
unsafe extern "C" fn free(memory: *mut c_void) {
    // SAFETY: the caller's memory, or nothing.
    unsafe {
        graphics::given_back(
            memory.expose_provenance(),
            linux::malloc_usable_size(memory),
        );
        linux::free(memory);
    }
}

unsafe extern "C" fn realloc(memory: *mut c_void, size: usize) -> *mut c_void {
    // SAFETY: as before.
    unsafe {
        graphics::given_back(
            memory.expose_provenance(),
            linux::malloc_usable_size(memory),
        );
        linux::realloc(memory, size)
    }
}

unsafe extern "C" fn bzero(at: *mut c_void, size: usize) {
    // SAFETY: so many bytes of the caller's.
    unsafe { std::ptr::write_bytes(at.cast::<u8>(), 0, size) }
}

/// Fills `size` bytes with 16 of them again and again; the last time it may be a part.
unsafe extern "C" fn set_pattern(at: *mut c_void, pattern: *const c_void, size: usize) {
    // SAFETY: so many bytes of the caller's, and 16 that it does not change.
    unsafe {
        let pattern = pattern.cast::<[u8; 16]>().read_unaligned();
        let at = std::slice::from_raw_parts_mut(at.cast::<u8>(), size);
        for part in at.chunks_mut(16) {
            part.copy_from_slice(&pattern[..part.len()]);
        }
    }
}

/// `CCRNGStatus`, 0 of which is success.
unsafe extern "C" fn random(at: *mut c_void, size: usize) -> c_int {
    // SAFETY: so many bytes of the caller's.
    if unsafe { linux::getrandom(at, size, 0) } != size as isize {
        stop!(
            "_CCRandomGenerateBytes: {}",
            std::io::Error::last_os_error()
        );
    }
    0
}

/// Has the processor read instructions again that were just written: here nobody can execute such.
extern "C" fn icache_invalidate(_: *mut c_void, _: usize) {}

/// Apple numbers its clocks in its own way, and the one that stands still while a phone sleeps is Linux's monotonic.
fn clock(clock: c_int, call: &str) -> c_int {
    match clock {
        // CLOCK_REALTIME
        0 => 0,
        // CLOCK_UPTIME_RAW: CLOCK_MONOTONIC
        8 => 1,
        _ => stop!("{call} has no answer yet for clock {clock}"),
    }
}

unsafe extern "C" fn clock_gettime(of: c_int, time: *mut Time) -> c_int {
    let of = clock(of, "_clock_gettime");
    // SAFETY: the caller's place for a time, of the same form on both.
    errors::from(unsafe { linux::clock_gettime(of, time) }.into()) as c_int
}

/// The smallest step of a clock. An iPhone's is another than Linux's.
unsafe extern "C" fn clock_getres(of: c_int, time: *mut Time) -> c_int {
    let of = clock(of, "_clock_getres");
    // SAFETY: as before.
    errors::from(unsafe { linux::clock_getres(of, time) }.into()) as c_int
}

/// `struct timeval`, whose second number is a smaller one than Linux's.
#[repr(C)]
struct TimeOfDay {
    seconds: i64,
    microseconds: i32,
}

unsafe extern "C" fn time_of_day(time: *mut TimeOfDay, zone: *mut c_void) -> c_int {
    if !zone.is_null() {
        stop!("_gettimeofday has no answer yet for a time zone");
    }
    let now = linux::realtime();
    // SAFETY: the caller's place for a time.
    unsafe {
        time.write(TimeOfDay {
            seconds: now.seconds,
            microseconds: (now.nanoseconds / 1000) as i32,
        });
    }
    0
}

unsafe extern "C" fn nanosleep(time: *const Time, left: *mut Time) -> c_int {
    // SAFETY: the caller's times, of the same form on both.
    errors::from(unsafe { linux::nanosleep(time, left) }.into()) as c_int
}
