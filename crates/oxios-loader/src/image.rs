//! The program in memory.

use std::ffi::{c_int, c_void};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::ptr;

use oxios_macho::{PAGE, Program, Segment, Target};

use crate::linux::{self, MAP_ANONYMOUS, MAP_FIXED, MAP_PRIVATE, PROT_EXEC, PROT_READ, PROT_WRITE};
use crate::stop::stop;

/// The program, mapped and ready. It stays until the process ends.
pub struct Image {
    /// Where its first byte is.
    base: usize,
}

impl Image {
    /// Maps `program` out of its `file`, writes its pointers, to its own places and to `imports`, and closes to
    /// writing what is written only now.
    pub fn map(program: &Program, file: &File, imports: &[usize]) -> Image {
        let size = program.segments.last().map_or(0, |last| last.memory.end) as usize;
        // A place where all of it fits, and from there the next page of an iPhone, which is four of Linux's.
        let room = map(
            0,
            size + PAGE as usize,
            0,
            MAP_PRIVATE | MAP_ANONYMOUS,
            None,
        );
        let image = Image {
            base: room.next_multiple_of(PAGE as usize),
        };
        for segment in &program.segments {
            image.segment(segment, file);
        }
        for pointer in &program.pointers {
            let to = match pointer.to {
                Target::Own(place) => image.address(place),
                // The reader has seen that there is an import of that number.
                Target::Import(number, further) => imports[number] + usize::from(further),
            };
            // SAFETY: the reader has seen that these eight bytes are in a segment that is written to, mapped above.
            unsafe {
                ptr::write_unaligned(
                    ptr::with_exposed_provenance_mut(image.address(pointer.at)),
                    to,
                )
            };
        }
        for segment in program.segments.iter().filter(|segment| segment.fixed) {
            let (start, size) = image.place(segment);
            // SAFETY: the segment's own pages, to which nothing here points.
            if unsafe { linux::mprotect(ptr::with_exposed_provenance_mut(start), size, PROT_READ) }
                != 0
            {
                stop!("{}: {}", segment.name, std::io::Error::last_os_error());
            }
        }
        image
    }

    /// Where the byte `place` of the program is.
    pub fn address(&self, place: u64) -> usize {
        self.base + place as usize
    }

    fn place(&self, segment: &Segment) -> (usize, usize) {
        let size = segment.memory.end - segment.memory.start;
        (self.address(segment.memory.start), size as usize)
    }

    fn segment(&self, segment: &Segment, file: &File) {
        let (start, size) = self.place(segment);
        let protection = match (segment.write, segment.execute) {
            (true, _) => PROT_READ | PROT_WRITE,
            (_, true) => PROT_READ | PROT_EXEC,
            _ => PROT_READ,
        };
        let fixed = MAP_PRIVATE | MAP_FIXED;
        let filled = (segment.file.end - segment.file.start) as usize;
        if filled < size {
            map(start, size, protection, fixed | MAP_ANONYMOUS, None);
        }
        if filled > 0 {
            map(
                start,
                filled,
                protection,
                fixed,
                Some((file, segment.file.start)),
            );
        }
        // The file goes on after what is the segment's, to the end of the page.
        let rest = (filled.next_multiple_of(PAGE as usize) - filled).min(size - filled);
        if segment.write && rest > 0 {
            // SAFETY: the rest of the last page that was filled, in the segment, which is written to.
            unsafe {
                ptr::write_bytes(
                    ptr::with_exposed_provenance_mut::<u8>(start + filled),
                    0,
                    rest,
                )
            };
        }
    }
}

/// `mmap`, which must be granted. What it is given is either nothing's yet or the program's own room.
fn map(
    at: usize,
    size: usize,
    protection: c_int,
    flags: c_int,
    file: Option<(&File, u64)>,
) -> usize {
    let (file, offset) = file.map_or((-1, 0), |(file, offset)| (file.as_raw_fd(), offset as i64));
    // SAFETY: a fixed place is one inside the room that was mapped first and that nothing else points into.
    let got = unsafe {
        linux::mmap(
            ptr::with_exposed_provenance_mut(at),
            size,
            protection,
            flags,
            file,
            offset,
        )
    };
    if got == ptr::without_provenance_mut::<c_void>(usize::MAX) {
        stop!(
            "no memory for the program: {}",
            std::io::Error::last_os_error()
        );
    }
    got.expose_provenance()
}
