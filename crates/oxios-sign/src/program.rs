//! The program's file with room for a signature: one more load command that says where it lies, and the last segment
//! grown to hold it.

use oxios_macho::{PAGE, Program};

use crate::error::{Error, bad};

const LC_SEGMENT_64: u32 = 0x19;
pub const LC_CODE_SIGNATURE: u32 = 0x1d;
/// The size of that command.
const COMMAND: usize = 16;

/// A program with room for its signature.
pub struct Room {
    /// The file up to where the signature begins, every byte as it will be signed.
    pub file: Vec<u8>,
    /// How much of the file its instructions' segment takes, from the first byte.
    pub text: u64,
}

/// The number at `at`. All are read from a file that [`Program::read`] took, whose commands lie within it.
pub fn u32_at(file: &[u8], at: usize) -> Result<u32, Error> {
    let four = file.get(at..).and_then(|rest| rest.first_chunk());
    let four = four.ok_or_else(|| Error::new("the program ends in a load command"))?;
    Ok(u32::from_le_bytes(*four))
}

fn u64_at(file: &[u8], at: usize) -> Result<u64, Error> {
    let (low, high) = (u32_at(file, at)?, u32_at(file, at + 4)?);
    Ok(u64::from(high) << 32 | u64::from(low))
}

/// Each load command: where it begins, its number and its size.
pub fn commands(file: &[u8]) -> Result<Vec<(usize, u32, usize)>, Error> {
    let (mut all, mut at) = (Vec::new(), 32);
    for _ in 0..u32_at(file, 16)? {
        let (kind, size) = (u32_at(file, at)?, u32_at(file, at + 4)? as usize);
        if size < 8 || size > file.len() - at {
            return bad("a load command has no size");
        }
        all.push((at, kind, size));
        at += size;
    }
    Ok(all)
}

/// `file` with room for a signature of `size` bytes at its end. One that it has already is taken away.
pub fn room(file: &[u8], size: u32) -> Result<Room, Error> {
    Program::read(file).map_err(Error::with("the program"))?;
    let mut file = file.to_vec();
    let mut all = commands(&file)?;
    if let Some((at, ..)) = all.iter().find(|(_, kind, _)| *kind == LC_CODE_SIGNATURE) {
        let (at, end) = (*at, u32_at(&file, 20)? as usize + 32);
        if at + COMMAND != end {
            return bad("the program's signature is not its last load command");
        }
        let (start, length) = (
            u32_at(&file, at + 8)? as usize,
            u32_at(&file, at + 12)? as usize,
        );
        if start.checked_add(length) != Some(file.len()) {
            return bad("the program's signature is not at its end");
        }
        file.truncate(start);
        let one_less = all.len() as u32 - 1;
        header(&mut file, one_less, at - 32);
        file[at..end].fill(0);
        all.pop();
    }
    file.resize(file.len().next_multiple_of(16), 0);

    // The new command lies where nothing is yet, between the last one and the first section.
    let end = all.last().map_or(32, |(at, _, size)| at + size);
    let (mut text, mut last, mut first) = (0, None, u64::MAX);
    for (at, kind, _) in &all {
        if *kind != LC_SEGMENT_64 {
            continue;
        }
        let (start, length) = (u64_at(&file, at + 40)?, u64_at(&file, at + 48)?);
        if start == 0 && length > 0 {
            text = length;
        }
        if length > 0 && last.is_none_or(|(_, before)| start > before) {
            last = Some((*at, start));
        }
        for n in 0..u32_at(&file, at + 64)? as usize {
            let offset = u64::from(u32_at(&file, at + 72 + n * 80 + 48)?);
            first = if offset > 0 { first.min(offset) } else { first };
        }
    }
    let free = file
        .get(end..end + COMMAND)
        .is_some_and(|b| b.iter().all(|b| *b == 0));
    if !free || first < (end + COMMAND) as u64 {
        return bad("the program has no room for one more load command");
    }
    let whole = file.len() as u64 + u64::from(size);
    let (Some((segment, start)), Ok(limit), Ok(_)) =
        (last, u32::try_from(file.len()), u32::try_from(whole))
    else {
        return bad("the program is too large");
    };
    let command = [LC_CODE_SIGNATURE, COMMAND as u32, limit, size];
    for (n, word) in command.iter().enumerate() {
        file[end + 4 * n..][..4].copy_from_slice(&word.to_le_bytes());
    }
    header(&mut file, all.len() as u32 + 1, end + COMMAND - 32);
    let length = whole - start;
    let memory = length
        .next_multiple_of(PAGE)
        .max(u64_at(&file, segment + 32)?);
    file[segment + 32..][..8].copy_from_slice(&memory.to_le_bytes());
    file[segment + 48..][..8].copy_from_slice(&length.to_le_bytes());
    Ok(Room { file, text })
}

/// Writes how many load commands there are, and their size.
fn header(file: &mut [u8], count: u32, size: usize) {
    file[16..20].copy_from_slice(&count.to_le_bytes());
    file[20..24].copy_from_slice(&(size as u32).to_le_bytes());
}
