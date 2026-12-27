//! Signals: what a program is told of an instruction that could not be carried out, and what it changes so that it
//! goes on elsewhere. Numbers, flags and structures are Apple's to the program and Linux's below.

use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::mem::{offset_of, zeroed};
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

use super::{Entry, answers, errors};
use crate::linux;
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_sigaction" => sigaction,
    "_sigaltstack" => sigaltstack,
    "_sigemptyset" => sigemptyset,
    "_signal" => signal,
};

// Apple's numbers. A bad instruction and a bad address have the same on Linux.
const SIGILL: c_int = 4;
const SIGBUS: c_int = 10;
const SIGSEGV: c_int = 11;
const SA_ONSTACK: c_int = 0x1;
const SA_NODEFER: c_int = 0x10;
const SA_SIGINFO: c_int = 0x40;
const SS_DISABLE: c_int = 4;

const LINUX_SIGBUS: c_int = 7;
const LINUX_SS_DISABLE: c_int = 2;
const SIG_DFL: usize = 0;

/// `struct sigaction`.
#[repr(C)]
struct Action {
    handler: usize,
    mask: u32,
    flags: c_int,
}

/// `stack_t`.
#[repr(C)]
struct Stack {
    start: *mut c_void,
    size: usize,
    flags: c_int,
}

/// `siginfo_t`, 104 bytes.
#[repr(C)]
struct Info {
    signal: c_int,
    error: c_int,
    code: c_int,
    process: c_int,
    user: u32,
    status: c_int,
    address: usize,
    rest: [u64; 9],
}

/// `ucontext_t`.
#[repr(C)]
struct Context {
    on_stack: c_int,
    mask: u32,
    stack: Stack,
    link: *mut Context,
    size: usize,
    machine: *mut Machine,
}

/// `struct __darwin_mcontext64` for ARM64: the exception's, the general and the vector registers.
#[repr(C, align(16))]
struct Machine {
    address: u64,
    syndrome: u32,
    exception: u32,
    /// `x0` to `x28`, the frame, the link, the stack and the program counter: on Linux as well in this order.
    registers: [u64; 33],
    state: u32,
    pad: u32,
    /// Zeros here: nobody has asked yet.
    vectors: [u128; 33],
}

const _: () = assert!(
    size_of::<Info>() == 104
        && size_of::<Machine>() == 816
        && offset_of!(Context, machine) == 48
        && offset_of!(linux::Context, registers) == 184
);

/// What the program wants done at a signal.
struct Wanted {
    signal: c_int,
    handler: AtomicUsize,
    flags: AtomicI32,
}

impl Wanted {
    const fn nothing(signal: c_int) -> Wanted {
        Wanted {
            signal,
            handler: AtomicUsize::new(SIG_DFL),
            flags: AtomicI32::new(0),
        }
    }
}

static WANTED: [Wanted; 3] = [
    Wanted::nothing(SIGILL),
    Wanted::nothing(SIGBUS),
    Wanted::nothing(SIGSEGV),
];

/// Linux's signals that come to the program, with what the loader itself had there before.
static BEFORE: [(c_int, OnceLock<linux::Action>); 3] = [
    (SIGILL, OnceLock::new()),
    (LINUX_SIGBUS, OnceLock::new()),
    (SIGSEGV, OnceLock::new()),
];

/// Only for what an instruction can do wrong, and with the flags that Wasmtime sets.
unsafe extern "C" fn sigaction(signal: c_int, new: *const Action, old: *mut Action) -> c_int {
    const CALL: &str = "_sigaction";
    let Some(wanted) = WANTED.iter().find(|wanted| wanted.signal == signal) else {
        stop!("{CALL} has no answer yet for signal {signal}");
    };
    // SAFETY: the caller's, if there is one.
    let Some(new) = (unsafe { new.as_ref() }) else {
        stop!("{CALL} has no answer yet for a question only");
    };
    let flags = SA_ONSTACK | SA_NODEFER | SA_SIGINFO;
    if new.handler == SIG_DFL || new.flags != flags || new.mask != 0 {
        let Action {
            handler,
            mask,
            flags,
        } = new;
        stop!(
            "{CALL} has no answer yet for {handler:#x} with the flags {flags:#x} and the mask {mask:#x}"
        );
    }
    let before = Action {
        handler: wanted.handler.swap(new.handler, Ordering::AcqRel),
        mask: 0,
        flags: wanted.flags.swap(new.flags, Ordering::AcqRel),
    };
    if !old.is_null() {
        // SAFETY: the caller's place for one.
        unsafe { old.write(before) };
    }
    for (signal, before) in &BEFORE {
        before.get_or_init(|| {
            let ours = linux::Action {
                handler: arrives as *const () as usize,
                mask: [0; 16],
                flags: linux::SA_SIGINFO | linux::SA_ONSTACK | linux::SA_NODEFER,
                restorer: 0,
            };
            // SAFETY: a structure of numbers, a function of the type these flags ask for, and places for each.
            unsafe {
                let mut before = zeroed();
                if linux::sigaction(*signal, &raw const ours, &raw mut before) != 0 {
                    stop!("{CALL}: {}", std::io::Error::last_os_error());
                }
                before
            }
        });
    }
    0
}

/// Linux says that an instruction went wrong: the program hears it as an iPhone would say it.
unsafe extern "C" fn arrives(signal: c_int, info: *mut linux::Info, context: *mut linux::Context) {
    // SEGV_ACCERR: the address is there and may not be used so. On an iPhone this is a bus error.
    const NOT_ALLOWED: c_int = 2;
    // SAFETY: Linux's own, ours while this function runs.
    let (info, context) = unsafe { (&*info, &mut *context) };
    let apples = match signal {
        LINUX_SIGBUS => SIGBUS,
        SIGSEGV if info.code == NOT_ALLOWED => SIGBUS,
        other => other,
    };
    let wanted = WANTED.iter().find(|wanted| wanted.signal == apples);
    let handler = wanted.map_or(SIG_DFL, |wanted| wanted.handler.load(Ordering::Acquire));
    if handler == SIG_DFL {
        // The loader's own is put back, and hears it when the instruction goes wrong once more.
        for (_, before) in BEFORE.iter().filter(|(number, _)| *number == signal) {
            if let Some(before) = before.get() {
                // SAFETY: what Linux gave before.
                unsafe { linux::sigaction(signal, before, ptr::null_mut()) };
            }
        }
        return;
    }
    let mut machine = Machine {
        address: context.address,
        syndrome: 0,
        exception: 0,
        registers: context.registers,
        state: context.state as u32,
        pad: 0,
        vectors: [0; 33],
    };
    let mut theirs = Context {
        on_stack: 0,
        mask: 0,
        stack: Stack {
            start: ptr::null_mut(),
            size: 0,
            flags: SS_DISABLE,
        },
        link: ptr::null_mut(),
        size: size_of::<Machine>(),
        machine: &raw mut machine,
    };
    let mut told = Info {
        signal: apples,
        error: 0,
        code: info.code,
        process: 0,
        user: 0,
        status: 0,
        address: info.address,
        rest: [0; 9],
    };
    // SAFETY: the program gave a function of these types, by its flags; what it is handed lives until it is back.
    unsafe {
        let handler = std::mem::transmute::<
            usize,
            unsafe extern "C" fn(c_int, *mut Info, *mut Context),
        >(handler);
        handler(apples, &raw mut told, &raw mut theirs);
    }
    if machine.vectors != [0; 33] {
        stop!("a handler of signals changed vector registers, which has no answer yet");
    }
    context.registers = machine.registers;
}

/// Only what Rust does before `main`: a pipe that nobody reads is an error and no end.
extern "C" fn signal(signal: c_int, handler: usize) -> usize {
    const SIGPIPE: c_int = 13;
    const SIG_IGN: usize = 1;
    if (signal, handler) != (SIGPIPE, SIG_IGN) {
        stop!("_signal has no answer yet for signal {signal} and {handler:#x}");
    }
    // SAFETY: nothing is called; both numbers are the same on Linux.
    unsafe { linux::signal(signal, handler) }
}

unsafe extern "C" fn sigemptyset(set: *mut u32) -> c_int {
    // SAFETY: the caller's place for one.
    unsafe { set.write(0) };
    0
}

thread_local! {
    /// The stack for signals that the program gave this thread. That the loader has one is not told.
    static STACK: Cell<(*mut c_void, usize)> = const { Cell::new((ptr::null_mut(), 0)) };
}

unsafe extern "C" fn sigaltstack(new: *const Stack, old: *mut Stack) -> c_int {
    let (start, size) = STACK.get();
    if !old.is_null() {
        let flags = if start.is_null() { SS_DISABLE } else { 0 };
        // SAFETY: the caller's place for one.
        unsafe { old.write(Stack { start, size, flags }) };
    }
    // SAFETY: the caller's, if there is one.
    let Some(new) = (unsafe { new.as_ref() }) else {
        return 0;
    };
    let (kept, flags) = match new.flags {
        0 => ((new.start, new.size), 0),
        SS_DISABLE => ((ptr::null_mut(), 0), LINUX_SS_DISABLE),
        other => stop!("_sigaltstack has no answer yet for the flags {other:#x}"),
    };
    let ours = linux::Stack {
        start: new.start,
        flags,
        size: new.size,
    };
    STACK.set(kept);
    // SAFETY: the caller's memory, which stays until it says otherwise.
    errors::from(unsafe { linux::sigaltstack(&raw const ours, ptr::null_mut()) }.into()) as c_int
}
