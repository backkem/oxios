//! A small program made here, byte by byte: what is read of it, and what is refused. `cargo xtask check` reads the
//! linker's own.

use alloc::vec;
use alloc::vec::Vec;

use super::{Import, Program, Target, Way};

const BASE: u64 = 0x1_0000_0000;

fn put(to: &mut Vec<u8>, numbers: &[u32]) {
    to.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
}

fn put_wide(to: &mut Vec<u8>, numbers: &[u64]) {
    to.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
}

fn put_name(to: &mut Vec<u8>, name: &str, size: usize) {
    let end = to.len() + size;
    to.extend(name.bytes());
    to.resize(end, 0);
}

/// Sections are name, address, size, boundary as a power of two, kind.
type Section<'a> = (&'a str, u64, u64, u32, u32);

fn segment(name: &str, numbers: [u64; 4], protection: u32, sections: &[Section]) -> Vec<u8> {
    let mut to = Vec::new();
    put(&mut to, &[0x19, 72 + 80 * sections.len() as u32]);
    put_name(&mut to, name, 16);
    put_wide(&mut to, &numbers);
    put(&mut to, &[protection, protection, sections.len() as u32, 0]);
    for (title, address, size, align, kind) in sections {
        put_name(&mut to, title, 16);
        put_name(&mut to, name, 16);
        put_wide(&mut to, &[*address, *size]);
        put(&mut to, &[0, *align, 0, 0, *kind, 0, 0, 0]);
    }
    to
}

/// A page of instructions, one of data with two pointers in a chain and the threads' variables, one of tables.
fn program() -> Vec<u8> {
    let mut library = Vec::new();
    put(&mut library, &[0xc, 48, 24, 0, 0, 0]);
    put_name(&mut library, "/usr/lib/libX.dylib", 24);
    let mut others = Vec::new();
    put(&mut others, &[0x32, 24, 2, 0x11_0000, 0x11_0000, 0]);
    put(&mut others, &[0x8000_0028, 24, 0x2000, 0, 0, 0]);
    put(&mut others, &[0x8000_0034, 16, 0x8000, 96]);
    put(&mut others, &[0x2c, 24, 0x2000, 0x2000, 0, 0]);
    put(&mut others, &[0x1b, 24, 0x0302_0100, 0, 0, 0x0f00_0000]);
    let thread = [
        ("__thread_data", BASE + 0x4100, 0x10, 3, 0x11),
        ("__thread_bss", BASE + 0x4120, 0x8, 5, 0x12),
    ];
    let commands = [
        segment("__PAGEZERO", [0, BASE, 0, 0], 0, &[]),
        segment("__TEXT", [BASE, 0x4000, 0, 0x4000], 5, &[]),
        segment(
            "__DATA",
            [BASE + 0x4000, 0x4000, 0x4000, 0x4000],
            3,
            &thread,
        ),
        segment("__LINKEDIT", [BASE + 0x8000, 0x4000, 0x8000, 96], 1, &[]),
        library,
        others,
    ];
    let size = commands.iter().map(Vec::len).sum::<usize>() as u32;
    let mut file = Vec::new();
    put(&mut file, &[0xfeed_facf, 0x0100_000c, 0, 2, 10, size, 0, 0]);
    file.extend(commands.concat());
    file.resize(0x4040, 0);
    // To the import, and the next is 16 bytes further: to the program itself.
    put_wide(&mut file, &[1 << 63 | 4 << 51 | 8 << 24, 0, BASE + 0x2004]);
    file.resize(0x8000, 0);
    // The header, the segments' starts at 28, the one segment's at 48, the import at 72, its name at 76.
    put(&mut file, &[0, 28, 72, 76, 1, 1, 0]);
    put(&mut file, &[4, 0, 0, 20, 0]);
    put(
        &mut file,
        &[24, 2 << 16 | 0x4000, 0x4000, 0, 0, 0x40 << 16 | 1],
    );
    put(&mut file, &[1]);
    put_name(&mut file, "_x", 20);
    file
}

#[test]
fn a_program_is_read() {
    let program = Program::read(&program()).unwrap();
    let names: Vec<&str> = program.segments.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["__TEXT", "__DATA", "__LINKEDIT"]);
    assert!(program.segments[0].execute && program.segments[1].write);
    assert_eq!(program.segments[1].memory, 0x4000..0x8000);
    assert_eq!(program.entry, 0x2000);
    assert_eq!(program.oldest, [17, 0, 0]);
    let uuid = [0, 1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 15];
    assert_eq!(program.uuid, Some(uuid));
    let x = Import {
        library: "/usr/lib/libX.dylib".into(),
        name: "_x".into(),
    };
    assert_eq!(program.imports, vec![x]);
    let pointers: Vec<_> = program.pointers.iter().map(|p| (p.at, p.to)).collect();
    let want = [
        (0x4040, Target::Import(0, 8)),
        (0x4050, Target::Own(0x2004)),
    ];
    assert_eq!(pointers, want);
    let thread = program.thread_locals.unwrap();
    assert_eq!(
        (thread.initial, thread.size, thread.align),
        (0x4100..0x4110, 0x28, 32)
    );
}

#[test]
fn what_is_not_done_is_said() {
    // Where the four bytes are, what is put there, and a word of the answer.
    let platform = 32 + 72 + 72 + (72 + 160) + 72 + 48 + 8;
    let wrong = [
        (0, 0xfeed_face, "64-bit"),
        (4, 0x0100_0007, "ARM64"),
        (12, 6, "not a program"),
        (32, 0x8000_0022, "0x80000022"),
        (platform, 1, "not for iOS"),
        (platform + 72, 1, "encrypted"),
        (0x8014, 2, "form"),
        (0x8048, 0x101, "missing"),
        (0x8048, 2, "of no library"),
        (0x4040, 1, "no import"),
    ];
    for (at, number, word) in wrong {
        let mut file = program();
        file[at..at + 4].copy_from_slice(&u32::to_le_bytes(number));
        let said = Program::read(&file).unwrap_err().0;
        assert!(said.contains(word), "{at:#x}: {said}");
    }
}

#[test]
fn no_file_makes_it_panic() {
    let whole = program();
    for end in (0..0x400).chain(0x3ff0..0x4100).chain(0x7ff0..whole.len()) {
        assert!(Program::read(&whole[..end]).is_err(), "{end}");
    }
    let mut file = whole.clone();
    for at in (0..0x400).chain(0x4040..0x4058).chain(0x8000..whole.len()) {
        for byte in [0, 1, 0x7f, 0x80, 0xff] {
            file[at] = byte;
            let _ = Program::read(&file);
        }
        file[at] = whole[at];
    }
}

/// A table of frames: two words that are common, a page of the plain kind and one of the short kind.
fn frames() -> Vec<u8> {
    let mut table = Vec::new();
    put(&mut table, &[1, 28, 2, 36, 0, 36, 3]);
    put(&mut table, &[0x0400_0101, 0x0300_0020]);
    put(&mut table, &[0x4000, 72, 0, 0x5000, 96, 0, 0x6000, 0, 0]);
    // The kind; where the entries begin and how many there are; then the place and the word of each.
    put(&mut table, &[2, 2 << 16 | 8]);
    put(&mut table, &[0x4000, 0x0200_1001, 0x4010, 0]);
    // Further, where the page's own words are, and how many.
    put(&mut table, &[3, 3 << 16 | 12, 1 << 16 | 24]);
    put(&mut table, &[0, 1 << 24 | 8, 2 << 24 | 16]);
    put(&mut table, &[0x0400_001f]);
    table
}

#[test]
fn frames_are_read() {
    let read = |table: &[u8]| super::frames::read(table, Some(&(0x9000..0x9100)));
    let found: Vec<_> = read(&frames())
        .unwrap()
        .into_iter()
        .map(|frame| (frame.code, frame.way))
        .collect();
    let want = [
        (0x4000..0x4010, Way::Size(16, 1)),
        (0x5000..0x5008, Way::Pointer(0x101)),
        (0x5008..0x5010, Way::Described(0x9020)),
        (0x5010..0x6000, Way::Pointer(0x1f)),
    ];
    assert_eq!(found, want);
    // Where the four bytes are, what is put there, and a word of the answer.
    for (at, number, word) in [
        (0, 2, "another form"),
        (32, 0x0300_0100, "nowhere"),
        (28, 0x1400_0101, "0x14000101"),
        (72, 4, "of the kind 4"),
        (88, 0x3000, "order"),
    ] {
        let mut table = frames();
        table[at..at + 4].copy_from_slice(&u32::to_le_bytes(number));
        let said = read(&table).unwrap_err().0;
        assert!(said.contains(word), "{at}: {said}");
    }
    for end in 0..frames().len() {
        assert!(read(&frames()[..end]).is_err(), "{end}");
    }
}
