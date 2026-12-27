//! The chains of pointers: a table says where on each page the first one is, and each says how far off the next.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::bytes::{at, name, u16_at, u32_at, u64_at};
use crate::{Import, Malformed, PAGE, Pointer, Segment, Target, bad};

/// A page without a pointer.
const NONE: u16 = 0xffff;
/// The two forms of a pointer read here. They differ in what a pointer to the program itself counts from: the
/// address the program would like to lie at, or its first byte.
const FROM_ZERO: u16 = 2;
const FROM_START: u16 = 6;

/// The imports and the pointers of `file`, whose segments, all of them, start at `starts`, and which would like to
/// lie at `base`.
pub fn read(
    file: &[u8],
    table: &[u8],
    libraries: &[String],
    starts: &[u64],
    segments: &[Segment],
    base: u64,
) -> Result<(Vec<Import>, Vec<Pointer>), Malformed> {
    // Version 0, imports of four bytes each, their names as they are.
    if u32_at(table, 0)? != 0 || u32_at(table, 20)? != 1 || u32_at(table, 24)? != 0 {
        return bad("its chains of pointers are in a form not known here");
    }
    let imports = imports(table, libraries)?;
    let offset = u64::from(u32_at(table, 4)?);
    if u32_at(table, offset)? as usize != starts.len() {
        return bad("its chains are not of its segments");
    }
    let end = segments.last().map_or(0, |last| last.memory.end);
    let mut pointers = Vec::new();
    for (n, start) in (0u64..).zip(starts) {
        let page = u64::from(u32_at(table, offset + 4 + n * 4)?);
        if page == 0 {
            continue;
        }
        let Some(segment) = segments
            .iter()
            .find(|s| s.memory.start == *start && s.write)
        else {
            return bad("a chain is where the program does not write");
        };
        let mut chain = Chain {
            file,
            segment,
            form: 0,
            imports: imports.len(),
            base,
            end,
            pointers: &mut pointers,
        };
        chain.segment(table, offset + page)?;
    }
    Ok((imports, pointers))
}

fn imports(table: &[u8], libraries: &[String]) -> Result<Vec<Import>, Malformed> {
    let (offset, names) = (u64::from(u32_at(table, 8)?), u64::from(u32_at(table, 12)?));
    let mut imports = Vec::new();
    for n in 0..u64::from(u32_at(table, 16)?) {
        let import = u32_at(table, offset + n * 4)?;
        let name = name(table, names + u64::from(import >> 9))?;
        if import & 0x100 != 0 {
            return bad(format!("{name} may be missing, which is not done here"));
        }
        // Libraries count from one.
        let library = (import as usize & 0xff).checked_sub(1);
        let Some(library) = library.and_then(|n| libraries.get(n)) else {
            return bad(format!("{name} is of no library"));
        };
        imports.push(Import {
            library: library.clone(),
            name: name.to_owned(),
        });
    }
    Ok(imports)
}

struct Chain<'a> {
    file: &'a [u8],
    segment: &'a Segment,
    form: u16,
    imports: usize,
    /// Where the program would like to lie, and its size.
    base: u64,
    end: u64,
    pointers: &'a mut Vec<Pointer>,
}

impl Chain<'_> {
    fn segment(&mut self, table: &[u8], starts: u64) -> Result<(), Malformed> {
        self.form = u16_at(table, starts + 6)?;
        if u64::from(u16_at(table, starts + 4)?) != PAGE
            || ![FROM_ZERO, FROM_START].contains(&self.form)
            || u64_at(table, starts + 8)? != self.segment.memory.start
        {
            return bad("its pointers are in a form not known here");
        }
        for page in 0..u64::from(u16_at(table, starts + 20)?) {
            match u16_at(table, starts + 22 + page * 2)? {
                NONE => {}
                first if u64::from(first) < PAGE => self.page(page * PAGE, u64::from(first))?,
                _ => return bad("a page has more than one chain, which is not done here"),
            }
        }
        Ok(())
    }

    /// Follows the chain of the page that begins `page` bytes into the segment.
    fn page(&mut self, page: u64, first: u64) -> Result<(), Malformed> {
        let segment = self.segment;
        let bytes = at(
            self.file,
            segment.file.start,
            segment.file.end - segment.file.start,
        )?;
        let mut offset = first;
        loop {
            if offset + 8 > PAGE {
                return bad("a chain leaves its page");
            }
            let pointer = u64_at(bytes, page + offset)?;
            self.pointers.push(Pointer {
                at: segment.memory.start + page + offset,
                to: self.target(pointer)?,
            });
            // The distance is in steps of four bytes; none ends the chain.
            match pointer >> 51 & 0xfff {
                0 => return Ok(()),
                steps => offset += steps * 4,
            }
        }
    }

    fn target(&self, pointer: u64) -> Result<Target, Malformed> {
        if pointer >> 63 == 1 {
            let import = (pointer & 0xff_ffff) as usize;
            if import >= self.imports {
                return bad("a pointer is to no import");
            }
            return Ok(Target::Import(import, (pointer >> 24 & 0xff) as u8));
        }
        let from = if self.form == FROM_ZERO { self.base } else { 0 };
        let to = (pointer & 0xf_ffff_ffff).checked_sub(from);
        if pointer >> 36 & 0xff != 0 {
            return bad("a pointer has a mark in its highest byte, which is not done here");
        }
        match to {
            Some(to) if to < self.end => Ok(Target::Own(to)),
            _ => bad("a pointer is to nothing of the program"),
        }
    }
}
