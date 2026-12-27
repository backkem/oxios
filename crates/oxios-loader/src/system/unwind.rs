//! Walking the stack, which is how a panic comes to where it is caught.
//!
//! LLVM's unwinder does it, which Rust links into a program for Linux: what is called of it is of the same form on both
//! systems. It cannot read what
//! Apple's linker says of the frames, so [`know`] says it over again in DWARF's form.
//!
//! A program may also describe the frames of code that it brings along (`___register_frame`), for a debugger or a crash's
//! report. Those are checked and kept, and not walked.

use std::collections::BTreeSet;
use std::ffi::c_void;
use std::sync::Mutex;

use oxios_macho::{Program, Way};

use super::objects::locked;
use super::{Entry, answers};
use crate::linux;
use crate::stop::stop;

/// The function that begins to unwind. A program without it is one whose panics end it.
const RAISE: &str = "__Unwind_RaiseException";

pub const ANSWERS: &[Entry] = answers! {
    "__Unwind_RaiseException" => linux::_Unwind_RaiseException,
    "__Unwind_Resume" => linux::_Unwind_Resume,
    "__Unwind_DeleteException" => linux::_Unwind_DeleteException,
    "__Unwind_GetIP" => linux::_Unwind_GetIP,
    "__Unwind_GetIPInfo" => linux::_Unwind_GetIPInfo,
    "__Unwind_GetLanguageSpecificData" => linux::_Unwind_GetLanguageSpecificData,
    "__Unwind_GetRegionStart" => linux::_Unwind_GetRegionStart,
    "__Unwind_SetGR" => linux::_Unwind_SetGR,
    "__Unwind_SetIP" => linux::_Unwind_SetIP,
    "___register_frame" => register,
    "___deregister_frame" => deregister,
};

/// Tells the unwinder how the stack is walked from each function of `program`, which lies where `address` says.
pub fn know(program: &Program, address: impl Fn(u64) -> usize) {
    if !program.imports.iter().any(|import| import.name == RAISE) {
        return;
    }
    let mut table = vec![0; 4];
    table.extend(COMMON);
    let mut starts = Vec::new();
    let mut described = Vec::new();
    end(&mut table, 0);
    for frame in &program.frames {
        let rules = match frame.way {
            Way::Described(at) => {
                described.push(address(at));
                continue;
            }
            Way::Pointer(pairs) => by_pointer(pairs),
            Way::Size(size, pairs) => by_size(size, pairs),
        };
        let start = table.len();
        starts.push(start);
        table.extend([0; 4]);
        // How far back that lies what it has in common with the others: the table's beginning.
        table.extend((start as u32 + 4).to_le_bytes());
        table.extend(address(frame.code.start).to_le_bytes());
        table.extend((frame.code.end - frame.code.start).to_le_bytes());
        // It says no more.
        table.push(0);
        table.extend(rules);
        end(&mut table, start);
    }
    let table = table.leak();
    let ours = starts.iter().map(|start| table[*start..].as_ptr().cast());
    let theirs = described.into_iter().map(with_address);
    for frame in ours.chain(theirs) {
        // SAFETY: LLVM's takes the description of one frame, which is there for good.
        unsafe { linux::__register_frame(frame) }
    }
}

fn with_address<T>(address: usize) -> *const T {
    std::ptr::with_exposed_provenance(address)
}

// The numbers of DWARF 5, section 7.24, and of the ABI's DWARF for the 64-bit Arm architecture: `x29` is 29, the stack
// 31, `d8` 72.
const DW_CFA_DEF_CFA: u8 = 0x0c;
const DW_CFA_OFFSET: u8 = 0x80;
const DW_CFA_OFFSET_EXTENDED: u8 = 0x05;

/// What all have in common: no number of its own, version 1, that each may say more after its length and has whole
/// addresses, steps of one instruction's byte and of eight bytes down the stack, the return address in `x30`; and the
/// stack as it was at a function's first instruction.
const COMMON: [u8; 16] = [
    0,
    0,
    0,
    0,
    1,
    b'z',
    b'R',
    0,
    1,
    0x78,
    30,
    1,
    0,
    DW_CFA_DEF_CFA,
    31,
    0,
];

/// Two words above where `x29` points was the stack; below it lie the return address, the caller's `x29`, and the pairs.
fn by_pointer(pairs: u16) -> Vec<u8> {
    let mut rules = vec![DW_CFA_DEF_CFA, 29, 16];
    save(&mut rules, &[30, 29], pairs);
    rules
}

/// Says that `first`, and then the pairs, lie from the caller's stack downwards.
fn save(rules: &mut Vec<u8>, first: &[u8], pairs: u16) {
    let x = (0..5).map(|pair| (pair, 19 + 2 * pair));
    let d = (8..12).map(|pair| (pair, 72 + 2 * (pair - 8)));
    let saved = x.chain(d).filter(|(pair, _)| pairs & 1 << pair != 0);
    let registers = saved.flat_map(|(_, first)| [first, first + 1]);
    for (register, place) in first.iter().copied().chain(registers).zip(1..) {
        if register < 64 {
            rules.extend([DW_CFA_OFFSET | register, place]);
        } else {
            rules.extend([DW_CFA_OFFSET_EXTENDED, register, place]);
        }
    }
}

fn by_size(mut size: u32, pairs: u16) -> Vec<u8> {
    let mut rules = vec![DW_CFA_DEF_CFA, 31];
    // Seven bits at a time, the lowest first.
    while size > 0x7f {
        rules.push(size as u8 | 0x80);
        size >>= 7;
    }
    rules.push(size as u8);
    save(&mut rules, &[], pairs);
    rules
}

/// Ends the entry that began at `start`: writes its length.
fn end(table: &mut [u8], start: usize) {
    let length = (table.len() - start - 4) as u32;
    table[start..start + 4].copy_from_slice(&length.to_le_bytes());
}

/// The descriptions that are known, each by its address.
static KNOWN: Mutex<BTreeSet<usize>> = Mutex::new(BTreeSet::new());

/// Takes the description of one function's frame, as LLVM's libunwind does. libgcc takes a whole table, and a program
/// that takes this system for that one is stopped: a table begins with what its frames have in common, by the number 0.
unsafe extern "C" fn register(frame: *const c_void) {
    // SAFETY: the caller's description: its length, and how far before it lies what it has in common with others.
    let (length, common) = unsafe {
        let words = frame.cast::<u32>();
        (words.read_unaligned(), words.add(1).read_unaligned())
    };
    if length == 0 || common == 0 {
        stop!("___register_frame is given no description of one frame: {length}, {common}");
    }
    if !locked(&KNOWN).insert(frame.addr()) {
        stop!("___register_frame is given the frame at {frame:?} twice");
    }
}

unsafe extern "C" fn deregister(frame: *const c_void) {
    if !locked(&KNOWN).remove(&frame.addr()) {
        stop!("___deregister_frame is given the frame at {frame:?}, which it does not know");
    }
}
