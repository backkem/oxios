//! Reads a program in Apple's file format, Mach-O, as a loader needs it: what must be mapped ([`Segment`]),
//! which of its pointers must be written before it runs ([`Pointer`]), which functions it wants of which library
//! ([`Import`]), what each of its threads has of its own ([`ThreadLocals`]) and where it starts.
//!
//! It reads the one form our own build makes: a 64-bit ARM program for iOS whose pointers are in chains, as
//! LLVM's linker writes it for iOS 13.4 and later. Whatever else a file asks of its loader is an error with its
//! name, never passed over.
//!
//! The bytes are not trusted: no file makes this panic.
//!
//! Every address in here counts from the program's first byte in memory, where its header lies.

#![no_std]

extern crate alloc;

mod bytes;
mod chains;
mod frames;

use alloc::string::String;
use alloc::vec::Vec;
use alloc::{borrow::ToOwned, format};
use core::fmt;
use core::ops::Range;

use bytes::{at, name, u32_at, u64_at};
pub use frames::{Frame, Way};

/// The page of an iPhone: segments begin and end on one.
pub const PAGE: u64 = 0x4000;

/// Why a file is not a program that can be run here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed(String);

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl core::error::Error for Malformed {}

/// `Err` of a sentence.
fn bad<T>(why: impl Into<String>) -> Result<T, Malformed> {
    Err(Malformed(why.into()))
}

/// A stretch of the program's memory.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Segment {
    /// Its name, `__TEXT`.
    pub name: String,
    /// Where it lies, whole pages.
    pub memory: Range<u64>,
    /// The bytes of the file it begins with; what is left of it is zero.
    pub file: Range<u64>,
    /// Whether the program writes to it.
    pub write: bool,
    /// Whether it holds instructions.
    pub execute: bool,
    /// Whether it is written only by its loader, before the program starts.
    pub fixed: bool,
}

/// A function or a value the program takes from a library.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub struct Import {
    /// The library's own name, `/usr/lib/libSystem.B.dylib`.
    pub library: String,
    /// The symbol, `_malloc`.
    pub name: String,
}

/// Eight bytes of the program that hold an address, known only once it is in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Pointer {
    /// Where the eight bytes are.
    pub at: u64,
    /// What they are to hold.
    pub to: Target,
}

/// What a [`Pointer`] is to hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// This place of the program itself.
    Own(u64),
    /// The address of the import of this number, and so many bytes further.
    Import(usize, u8),
}

/// The variables each thread has of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ThreadLocals {
    /// What a thread's block begins with: a copy of these bytes of the program's memory.
    pub initial: Range<u64>,
    /// The size of a thread's block; what follows its first bytes is zero.
    pub size: u64,
    /// The boundary a block lies on.
    pub align: u64,
}

/// A program, read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Program {
    /// The segments, in the order of their addresses, without the empty one before the program.
    pub segments: Vec<Segment>,
    /// The oldest iOS it is for: the three numbers of `17.0.0`.
    pub oldest: [u32; 3],
    /// The number that its linker gave it, by which a crash report names it.
    pub uuid: Option<[u8; 16]>,
    /// The first instruction of `main`.
    pub entry: u64,
    /// What it takes from libraries, each once.
    pub imports: Vec<Import>,
    /// The pointers to write.
    pub pointers: Vec<Pointer>,
    /// What its threads have of their own.
    pub thread_locals: Option<ThreadLocals>,
    /// How the stack is walked, in the order of the instructions; empty if the file says nothing of it.
    pub frames: Vec<Frame>,
}

// The load commands read here, by their numbers.
const LC_SEGMENT_64: u32 = 0x19;
const LC_LOAD_DYLIB: u32 = 0xc;
const LC_LOAD_DYLINKER: u32 = 0xe;
const LC_UUID: u32 = 0x1b;
/// A library loaded late: it would count among the libraries.
const LC_LAZY_LOAD_DYLIB: u32 = 0x20;
const LC_ENCRYPTION_INFO_64: u32 = 0x2c;
const LC_BUILD_VERSION: u32 = 0x32;
const LC_MAIN: u32 = 0x8000_0028;
const LC_DYLD_EXPORTS_TRIE: u32 = 0x8000_0033;
const LC_DYLD_CHAINED_FIXUPS: u32 = 0x8000_0034;
/// The bit of a command that a loader must know or refuse the file.
const LC_REQ_DYLD: u32 = 0x8000_0000;

const PLATFORM_IOS: u32 = 2;

/// The segment that is only written by the loader.
const SG_READ_ONLY: u32 = 0x10;

// The kinds of section that ask something of a loader.
const S_MOD_INIT_FUNC_POINTERS: u32 = 0x9;
const S_THREAD_LOCAL_REGULAR: u32 = 0x11;
const S_THREAD_LOCAL_ZEROFILL: u32 = 0x12;
const S_THREAD_LOCAL_INIT_FUNCTION_POINTERS: u32 = 0x15;
const S_INIT_FUNC_OFFSETS: u32 = 0x16;

impl Program {
    /// Reads the file `file`.
    ///
    /// # Errors
    ///
    /// If it is damaged, or asks for something that is not done here: another processor or system, pointers in
    /// another form, functions to run before `main`.
    pub fn read(file: &[u8]) -> Result<Program, Malformed> {
        if u32_at(file, 0)? != 0xfeed_facf {
            return bad("it is not a 64-bit Mach-O file");
        }
        if u32_at(file, 4)? != 0x0100_000c || u32_at(file, 8)? & 0xff_ffff != 0 {
            return bad("it is not for ARM64");
        }
        if u32_at(file, 12)? != 2 {
            return bad("it is not a program");
        }
        let mut read = Reader::default();
        let mut offset = 32;
        for _ in 0..u32_at(file, 16)? {
            let size = u32_at(file, offset + 4)?;
            if size < 8 || size % 8 != 0 {
                return bad("a load command has no size");
            }
            read.command(at(file, offset, u64::from(size))?)?;
            offset += u64::from(size);
        }
        read.end(file)
    }
}

/// What the load commands have said so far.
#[derive(Default)]
struct Reader {
    /// Where the program would like to lie.
    base: Option<u64>,
    /// Every segment, the empty one too, since the chains count them all: where it lies, and what is kept of it.
    segments: Vec<(u64, Option<Segment>)>,
    libraries: Vec<String>,
    entry: Option<u64>,
    chains: Option<Range<u64>>,
    /// The oldest iOS, if it is for iOS at all.
    ios: Option<[u32; 3]>,
    uuid: Option<[u8; 16]>,
    /// The sections of the thread's variables: address, size, boundary, whether they are zero.
    thread: Vec<(u64, u64, u64, bool)>,
    /// The section that says how the stack is walked, and that of the longer descriptions.
    frames: Option<Range<u64>>,
    descriptions: Option<Range<u64>>,
}

impl Reader {
    fn command(&mut self, command: &[u8]) -> Result<(), Malformed> {
        match u32_at(command, 0)? {
            LC_SEGMENT_64 => self.segment(command),
            LC_LOAD_DYLIB => {
                let library = name(command, u64::from(u32_at(command, 8)?))?;
                self.libraries.push(library.to_owned());
                Ok(())
            }
            LC_LOAD_DYLINKER | LC_DYLD_EXPORTS_TRIE => Ok(()),
            LC_BUILD_VERSION => {
                let oldest = u32_at(command, 12)?;
                let oldest = [oldest >> 16, oldest >> 8 & 0xff, oldest & 0xff];
                self.ios = (u32_at(command, 8)? == PLATFORM_IOS).then_some(oldest);
                Ok(())
            }
            LC_UUID => {
                self.uuid = at(command, 8, 16)?.try_into().ok();
                Ok(())
            }
            LC_MAIN => {
                self.entry = Some(u64_at(command, 8)?);
                Ok(())
            }
            LC_ENCRYPTION_INFO_64 if u32_at(command, 16)? != 0 => bad("it is encrypted"),
            LC_DYLD_CHAINED_FIXUPS => {
                let start = u64::from(u32_at(command, 8)?);
                self.chains = Some(start..start + u64::from(u32_at(command, 12)?));
                Ok(())
            }
            // The others describe the file, for a debugger or a signature's check.
            other if other & LC_REQ_DYLD == 0 && other != LC_LAZY_LOAD_DYLIB => Ok(()),
            other => bad(format!("load command {other:#x} is not known here")),
        }
    }

    fn segment(&mut self, command: &[u8]) -> Result<(), Malformed> {
        let title = name(command.get(..24).unwrap_or(command), 8)?;
        let (address, size) = (u64_at(command, 24)?, u64_at(command, 32)?);
        let (offset, length) = (u64_at(command, 40)?, u64_at(command, 48)?);
        let (most, first) = (u32_at(command, 56)?, u32_at(command, 60)?);
        let flags = u32_at(command, 68)?;
        if first == 0 && length == 0 {
            // The empty one, there so that nothing lies at a small address.
            self.segments.push((address, None));
            return Ok(());
        }
        let whole = address % PAGE == 0 && size % PAGE == 0 && offset % PAGE == 0;
        let (end, file) = (address.checked_add(size), offset.checked_add(length));
        let (Some(end), Some(file), true) = (end, file, whole && length <= size) else {
            return bad(format!("segment {title} does not lie on pages"));
        };
        // The first is the one with the header: the file's first byte.
        let base = *self.base.get_or_insert(address);
        if (address == base) != (offset == 0) || address < base {
            return bad(format!("segment {title} is not in its order"));
        }
        let (write, execute) = (first & 2 != 0, first & 4 != 0);
        if first & 1 == 0 || write && execute || most & first != first {
            return bad(format!(
                "segment {title} may be used in a way not known here"
            ));
        }
        let segment = Segment {
            name: title.to_owned(),
            memory: address - base..end - base,
            file: offset..file,
            write,
            execute,
            fixed: flags & SG_READ_ONLY != 0,
        };
        for n in 0..u64::from(u32_at(command, 64)?) {
            self.section(at(command, 72 + n * 80, 80)?, &segment, base)?;
        }
        self.segments.push((address - base, Some(segment)));
        Ok(())
    }

    fn section(&mut self, section: &[u8], of: &Segment, base: u64) -> Result<(), Malformed> {
        let title = name(section.get(..16).unwrap_or(section), 0)?;
        let (address, size) = (u64_at(section, 32)?, u64_at(section, 40)?);
        let start = address.checked_sub(base);
        let inside = start.filter(|start| {
            let end = start.checked_add(size);
            *start >= of.memory.start && end.is_some_and(|end| end <= of.memory.end)
        });
        let Some(start) = inside else {
            return bad(format!("section {title} is not in its segment"));
        };
        match title {
            "__unwind_info" => self.frames = Some(start..start + size),
            "__eh_frame" => self.descriptions = Some(start..start + size),
            _ => {}
        }
        let kind = u32_at(section, 64)? & 0xff;
        match kind {
            S_THREAD_LOCAL_REGULAR | S_THREAD_LOCAL_ZEROFILL => {
                let Some(align) = 1u64
                    .checked_shl(u32_at(section, 52)?)
                    .filter(|a| *a <= PAGE)
                else {
                    return bad(format!("section {title} has no boundary"));
                };
                self.thread
                    .push((start, size, align, kind == S_THREAD_LOCAL_ZEROFILL));
                Ok(())
            }
            S_MOD_INIT_FUNC_POINTERS
            | S_INIT_FUNC_OFFSETS
            | S_THREAD_LOCAL_INIT_FUNCTION_POINTERS => bad(format!(
                "section {title} holds functions to run before main, which is not done here"
            )),
            _ => Ok(()),
        }
    }

    fn end(self, file: &[u8]) -> Result<Program, Malformed> {
        let Some(oldest) = self.ios else {
            return bad("it is not for iOS");
        };
        let thread_locals = self.thread_locals()?;
        let (Some(entry), Some(chains)) = (self.entry, self.chains) else {
            return bad("it says no start, or no chains of pointers");
        };
        let starts: Vec<u64> = self.segments.iter().map(|(start, _)| *start).collect();
        let segments: Vec<Segment> = self.segments.into_iter().filter_map(|(_, s)| s).collect();
        for pair in segments.windows(2) {
            if let [one, next] = pair
                && next.memory.start < one.memory.end
            {
                return bad(format!("segment {} lies in another", next.name));
            }
        }
        for segment in &segments {
            at(
                file,
                segment.file.start,
                segment.file.end - segment.file.start,
            )?;
        }
        if !segments
            .iter()
            .any(|s| s.execute && s.memory.contains(&entry))
            || entry % 4 != 0
        {
            return bad("it starts where no instructions are");
        }
        let frames = match &self.frames {
            Some(table) => {
                frames::read(in_file(file, &segments, table)?, self.descriptions.as_ref())?
            }
            None => Vec::new(),
        };
        let table = at(file, chains.start, chains.end - chains.start)?;
        let (imports, pointers) = chains::read(
            file,
            table,
            &self.libraries,
            &starts,
            &segments,
            self.base.unwrap_or(0),
        )?;
        Ok(Program {
            segments,
            oldest,
            uuid: self.uuid,
            entry,
            imports,
            pointers,
            thread_locals,
            frames,
        })
    }

    /// The block is all sections of thread's variables as they lie, from the first one's start.
    fn thread_locals(&self) -> Result<Option<ThreadLocals>, Malformed> {
        let Some((start, ..)) = self.thread.first().copied() else {
            return Ok(None);
        };
        let (mut end, mut initial, mut most, mut zero) = (start, start, 1, false);
        for (address, size, align, zeros) in self.thread.iter().copied() {
            // Zeros after all that has a value, each after the last with no more than a boundary's gap.
            if address < end || address - end >= align.max(1) || zero && !zeros {
                return bad("the threads' variables do not lie together");
            }
            end = address + size;
            most = most.max(align);
            zero = zeros;
            if !zeros {
                initial = end;
            }
        }
        Ok(Some(ThreadLocals {
            initial: start..initial,
            size: end - start,
            align: most,
        }))
    }
}

/// The bytes of the file that lie at `place` in memory.
fn in_file<'a>(
    file: &'a [u8],
    segments: &[Segment],
    place: &Range<u64>,
) -> Result<&'a [u8], Malformed> {
    let of = segments.iter().find(|s| s.memory.contains(&place.start));
    match of {
        Some(of) => at(
            file,
            of.file.start + (place.start - of.memory.start),
            place.end - place.start,
        ),
        None => bad("a section is in no segment"),
    }
}

#[cfg(test)]
mod tests;
