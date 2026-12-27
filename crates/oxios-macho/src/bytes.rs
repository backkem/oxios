//! Numbers and names out of bytes that may end too soon.

use crate::{Malformed, bad};

/// `size` bytes from `from`.
pub fn at(bytes: &[u8], from: u64, size: u64) -> Result<&[u8], Malformed> {
    let end = from
        .checked_add(size)
        .and_then(|end| usize::try_from(end).ok());
    let from = usize::try_from(from).ok();
    match from.zip(end).and_then(|(from, end)| bytes.get(from..end)) {
        Some(bytes) => Ok(bytes),
        None => bad("it ends too soon"),
    }
}

fn array<const N: usize>(bytes: &[u8], from: u64) -> Result<[u8; N], Malformed> {
    let bytes = at(bytes, from, N as u64)?;
    bytes.try_into().or_else(|_| bad("it ends too soon"))
}

pub fn u16_at(bytes: &[u8], from: u64) -> Result<u16, Malformed> {
    array(bytes, from).map(u16::from_le_bytes)
}

pub fn u32_at(bytes: &[u8], from: u64) -> Result<u32, Malformed> {
    array(bytes, from).map(u32::from_le_bytes)
}

pub fn u64_at(bytes: &[u8], from: u64) -> Result<u64, Malformed> {
    array(bytes, from).map(u64::from_le_bytes)
}

/// The text from `from` to the first zero, or to the end.
pub fn name(bytes: &[u8], from: u64) -> Result<&str, Malformed> {
    let left = (bytes.len() as u64).saturating_sub(from);
    let bytes = at(bytes, from, left)?;
    let name = bytes.split(|byte| *byte == 0).next().unwrap_or(bytes);
    match core::str::from_utf8(name) {
        Ok(name) if !name.is_empty() => Ok(name),
        _ => bad("a name is no text"),
    }
}
