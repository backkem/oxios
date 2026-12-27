//! How the stack is walked from a function to its caller: what the linker says of each.
//!
//! Section `__unwind_info` has a short word for most functions, and for the others the place of a longer description,
//! in DWARF's form, in section `__eh_frame`.

use alloc::format;
use alloc::vec::Vec;
use core::ops::Range;

use crate::bytes::{u16_at, u32_at};
use crate::{Malformed, bad};

/// A stretch of instructions and what is said of its frame. Neighbours of which the same is said are one.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Frame {
    /// The instructions.
    pub code: Range<u64>,
    /// How the caller's frame is found.
    pub way: Way,
}

/// How the caller's frame is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// By the frame's own pointer, `x29`: at it lie the caller's and the return address. Below lie the registers that
    /// the function saved, two and two: a bit is set for each pair, the lowest for `x19` and `x20`, up to bit 4;
    /// from bit 8 on for `d8` and `d9`, up to bit 11.
    Pointer(u16),
    /// The stack is so many bytes larger than the caller's, and the return address is still in `x30`: a function that calls no
    /// other. The pairs it saved, as above, lie at the upper end of its bytes. The word does not say so: it is where the
    /// compiler puts them.
    Size(u32, u16),
    /// As it is described at this place, in DWARF's form.
    Described(u64),
}

/// The pairs of registers that a word may name.
const PAIRS: u32 = 0xf1f;

/// Reads the section `table`, which counts from the program's first byte, as `descriptions` does.
pub fn read(table: &[u8], descriptions: Option<&Range<u64>>) -> Result<Vec<Frame>, Malformed> {
    if u32_at(table, 0)? != 1 {
        return bad("what is said of its frames is in another form");
    }
    let word = |at: u64| u32_at(table, at);
    let (common, commons) = (u64::from(word(4)?), u64::from(word(8)?));
    let (index, pages) = (u64::from(word(20)?), u64::from(word(24)?));
    let mut frames: Vec<Frame> = Vec::new();
    // Each is ended by the next: where it starts, and its word.
    let mut last: Option<(u64, u32)> = None;
    let mut next = |start: u64, word: u32| -> Result<(), Malformed> {
        if let Some((from, word)) = last.replace((start, word)) {
            if start <= from {
                return bad("its functions are not in their order");
            }
            if let Some(way) = way(word, descriptions)? {
                let code = from..start;
                frames.push(Frame { code, way });
            }
        }
        Ok(())
    };
    // The last entry of the index has no page: it says where the instructions end.
    for page in 0..pages {
        let entry = index + 12 * page;
        let first = u64::from(word(entry)?);
        let at = u64::from(word(entry + 4)?);
        if at == 0 {
            next(first, 0)?;
            break;
        }
        let (entries, count) = (
            at + u64::from(u16_at(table, at + 4)?),
            u64::from(u16_at(table, at + 6)?),
        );
        match word(at)? {
            2 => {
                for n in 0..count {
                    let entry = entries + 8 * n;
                    next(word(entry)?.into(), word(entry + 4)?)?;
                }
            }
            3 => {
                let own = at + u64::from(u16_at(table, at + 8)?);
                for n in 0..count {
                    let entry = word(entries + 4 * n)?;
                    let number = u64::from(entry >> 24);
                    let said = match number.checked_sub(commons) {
                        Some(number) => own + 4 * number,
                        None => common + 4 * number,
                    };
                    next(first + u64::from(entry & 0xff_ffff), word(said)?)?;
                }
            }
            other => return bad(format!("a page of its frames is of the kind {other}")),
        }
    }
    Ok(frames)
}

/// What a function's word says; nothing if it says nothing.
fn way(word: u32, descriptions: Option<&Range<u64>>) -> Result<Option<Way>, Malformed> {
    let (kind, rest) = (word >> 24 & 0xf, word & 0xff_ffff);
    let way = match kind {
        _ if word == 0 => return Ok(None),
        // In 16 bytes, from bit 12 on.
        2 if rest & 0xfff & !PAIRS == 0 => Way::Size((rest >> 12) * 16, (rest & PAIRS) as u16),
        3 => {
            let at = descriptions.and_then(|all| {
                let at = all.start + u64::from(rest);
                (at < all.end).then_some(at)
            });
            match at {
                Some(at) => Way::Described(at),
                None => return bad("a frame's description is nowhere"),
            }
        }
        4 if rest & !PAIRS == 0 => Way::Pointer(rest as u16),
        _ => return bad(format!("the word {word:#x} of a frame is not known here")),
    };
    // What a function of another language wants to be asked would be named in these; Rust's are always described.
    if kind != 3 && word >> 28 != 0 {
        return bad(format!("the word {word:#x} of a frame is not known here"));
    }
    Ok(Some(way))
}
