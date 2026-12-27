//! A thread's own variables.
//!
//! For each such variable the program has a *descriptor* of three words: a function, a key, and where the variable
//! is in a thread's block. To find it the program calls the function with the descriptor's address. The linker
//! writes `_tlv_bootstrap` there; on an iPhone the loader puts another in its place, here it is that function.

use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};
use std::cell::Cell;
use std::ptr;
use std::sync::OnceLock;

use oxios_macho::ThreadLocals;

use super::{Entry, answers};
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "__tlv_bootstrap" => variable,
    "__tlv_atexit" => at_exit,
};

/// What a thread's block is made from.
struct Block {
    /// The first bytes, in the program's memory: where and how many.
    initial: (usize, usize),
    layout: Layout,
}

static BLOCK: OnceLock<Block> = OnceLock::new();

/// To be called when the thread ends, with what.
type Exit = (unsafe extern "C" fn(*mut u8), *mut u8);

thread_local! {
    /// This thread's block, once it has asked for a variable.
    static OWN: Cell<*mut u8> = const { Cell::new(ptr::null_mut()) };
    static EXITS: Cell<Vec<Exit>> = const { Cell::new(Vec::new()) };
    static ENDING: Cell<bool> = const { Cell::new(false) };
}

/// Says what a thread's block is; its first bytes are at `initial`.
pub fn prepare(initial: usize, own: &ThreadLocals) {
    let Ok(layout) = Layout::from_size_align(own.size.max(1) as usize, own.align as usize) else {
        stop!("a thread's variables have no size");
    };
    let size = (own.initial.end - own.initial.start) as usize;
    let _ = BLOCK.set(Block {
        initial: (initial, size),
        layout,
    });
}

/// This thread's block.
extern "C" fn block() -> *mut u8 {
    let own = OWN.get();
    if !own.is_null() {
        return own;
    }
    let Some(block) = BLOCK.get() else {
        stop!("the program asks for a thread's variable and has none");
    };
    // SAFETY: its size is not zero.
    let own = unsafe { alloc_zeroed(block.layout) };
    if own.is_null() {
        handle_alloc_error(block.layout);
    }
    let (from, size) = block.initial;
    // SAFETY: the program's bytes, which stay as they are, into a block that is no smaller, as the reader has seen.
    unsafe { ptr::copy_nonoverlapping(ptr::with_exposed_provenance(from), own, size) };
    OWN.set(own);
    own
}

/// The address of the variable whose descriptor is at `x0`, in `x0`. The compiler counts on every other register
/// being as it was, but for `x16`, `x17` and `x30`: those that a function here may change are kept, with the whole of
/// the vectors.
#[unsafe(naked)]
unsafe extern "C" fn variable() {
    std::arch::naked_asm!(
        "stp x29, x30, [sp, #-16]!",
        "mov x29, sp",
        "sub sp, sp, #656",
        "stp x1, x2, [sp]",
        "stp x3, x4, [sp, #16]",
        "stp x5, x6, [sp, #32]",
        "stp x7, x8, [sp, #48]",
        "stp x9, x10, [sp, #64]",
        "stp x11, x12, [sp, #80]",
        "stp x13, x14, [sp, #96]",
        "stp x15, x18, [sp, #112]",
        "stp q0, q1, [sp, #128]",
        "stp q2, q3, [sp, #160]",
        "stp q4, q5, [sp, #192]",
        "stp q6, q7, [sp, #224]",
        "stp q8, q9, [sp, #256]",
        "stp q10, q11, [sp, #288]",
        "stp q12, q13, [sp, #320]",
        "stp q14, q15, [sp, #352]",
        "stp q16, q17, [sp, #384]",
        "stp q18, q19, [sp, #416]",
        "stp q20, q21, [sp, #448]",
        "stp q22, q23, [sp, #480]",
        "stp q24, q25, [sp, #512]",
        "stp q26, q27, [sp, #544]",
        "stp q28, q29, [sp, #576]",
        "stp q30, q31, [sp, #608]",
        "ldr x0, [x0, #16]",
        "str x0, [sp, #640]",
        "bl {block}",
        "ldr x16, [sp, #640]",
        "add x0, x0, x16",
        "ldp x1, x2, [sp]",
        "ldp x3, x4, [sp, #16]",
        "ldp x5, x6, [sp, #32]",
        "ldp x7, x8, [sp, #48]",
        "ldp x9, x10, [sp, #64]",
        "ldp x11, x12, [sp, #80]",
        "ldp x13, x14, [sp, #96]",
        "ldp x15, x18, [sp, #112]",
        "ldp q0, q1, [sp, #128]",
        "ldp q2, q3, [sp, #160]",
        "ldp q4, q5, [sp, #192]",
        "ldp q6, q7, [sp, #224]",
        "ldp q8, q9, [sp, #256]",
        "ldp q10, q11, [sp, #288]",
        "ldp q12, q13, [sp, #320]",
        "ldp q14, q15, [sp, #352]",
        "ldp q16, q17, [sp, #384]",
        "ldp q18, q19, [sp, #416]",
        "ldp q20, q21, [sp, #448]",
        "ldp q22, q23, [sp, #480]",
        "ldp q24, q25, [sp, #512]",
        "ldp q26, q27, [sp, #544]",
        "ldp q28, q29, [sp, #576]",
        "ldp q30, q31, [sp, #608]",
        "add sp, sp, #656",
        "ldp x29, x30, [sp], #16",
        "ret",
        block = sym block,
    );
}

/// `void _tlv_atexit(void (*)(void *), void *)`: `exit` is called with `with` when this thread ends.
unsafe extern "C" fn at_exit(exit: unsafe extern "C" fn(*mut u8), with: *mut u8) {
    if ENDING.get() {
        stop!(
            "the program calls __tlv_atexit while the thread's variables are given up, which is not allowed"
        );
    }
    let mut exits = EXITS.take();
    exits.push((exit, with));
    EXITS.set(exits);
}

/// Gives up this thread's variables, the last registered first, and its block.
pub fn end() {
    ENDING.set(true);
    for (exit, with) in EXITS.take().into_iter().rev() {
        // SAFETY: the program registered it to be called so, once.
        unsafe { exit(with) };
    }
    let own = OWN.replace(ptr::null_mut());
    if let Some(block) = BLOCK.get().filter(|_| !own.is_null()) {
        // SAFETY: it was made with this layout in `block`, and the thread runs nothing more of the program.
        unsafe { dealloc(own, block.layout) };
    }
}
