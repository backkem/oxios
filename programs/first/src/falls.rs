//! Whether a function still has in its registers what it had there, after a panic that it caught went through others which
//! had put numbers of their own there. For this the program is built with panics that unwind.

use std::hint::black_box;
use std::panic::catch_unwind;

/// Says what it has after three of them.
pub fn run() {
    let (mut whole, mut parts) = (
        [1u64, 2, 4, 8, 16, 32, 64, 128],
        [0.5f64, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0],
    );
    for turn in 0..3 {
        // Every number is in use before the panic and after it.
        let [a, b, c, d, e, f, g, h] = whole.map(|number| black_box(number + turn));
        let [i, j, k, l, m, n, o, p] = parts.map(|number| black_box(number * 1.5));
        let caught = catch_unwind(|| saves(goes_wrong));
        assert!(caught.is_err(), "nobody panicked");
        whole = [a + b, b + c, c + d, d + e, e + f, f + g, g + h, h + a];
        parts = [i + j, j + k, k + l, l + m, m + n, n + o, o + p, p + i];
    }
    println!("fall: caught three times, with {whole:?} {parts:?}");
}

extern "C-unwind" fn goes_wrong() {
    black_box(through(black_box(6), black_box(0.25)));
}

/// Calls `on`, as is.
#[cfg(not(all(target_vendor = "apple", target_arch = "aarch64")))]
fn saves(on: extern "C-unwind" fn()) {
    on();
}

/// Calls `on` after it has saved every register that is its caller's, and put zeros into them. The compiler makes few
/// functions whose frames are said in the short form with all of them; this one is.
#[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
#[unsafe(naked)]
extern "C-unwind" fn saves(on: extern "C-unwind" fn()) {
    std::arch::naked_asm!(
        ".cfi_startproc",
        "sub sp, sp, #160",
        "stp x29, x30, [sp, #144]",
        "stp x20, x19, [sp, #128]",
        "stp x22, x21, [sp, #112]",
        "stp x24, x23, [sp, #96]",
        "stp x26, x25, [sp, #80]",
        "stp x28, x27, [sp, #64]",
        "stp d9, d8, [sp, #48]",
        "stp d11, d10, [sp, #32]",
        "stp d13, d12, [sp, #16]",
        "stp d15, d14, [sp]",
        "add x29, sp, #144",
        ".cfi_def_cfa w29, 16",
        ".cfi_offset w30, -8",
        ".cfi_offset w29, -16",
        ".cfi_offset w19, -24",
        ".cfi_offset w20, -32",
        ".cfi_offset w21, -40",
        ".cfi_offset w22, -48",
        ".cfi_offset w23, -56",
        ".cfi_offset w24, -64",
        ".cfi_offset w25, -72",
        ".cfi_offset w26, -80",
        ".cfi_offset w27, -88",
        ".cfi_offset w28, -96",
        ".cfi_offset b8, -104",
        ".cfi_offset b9, -112",
        ".cfi_offset b10, -120",
        ".cfi_offset b11, -128",
        ".cfi_offset b12, -136",
        ".cfi_offset b13, -144",
        ".cfi_offset b14, -152",
        ".cfi_offset b15, -160",
        "mov x19, #0",
        "mov x20, #0",
        "mov x21, #0",
        "mov x22, #0",
        "mov x23, #0",
        "mov x24, #0",
        "mov x25, #0",
        "mov x26, #0",
        "mov x27, #0",
        "mov x28, #0",
        "movi d8, #0",
        "movi d9, #0",
        "movi d10, #0",
        "movi d11, #0",
        "movi d12, #0",
        "movi d13, #0",
        "movi d14, #0",
        "movi d15, #0",
        // It does not come back.
        "blr x0",
        "brk #1",
        ".cfi_endproc",
    )
}

/// Fills registers with numbers that it needs again, goes on so deep, and panics there.
#[inline(never)]
fn through(deep: u64, part: f64) -> f64 {
    let whole = [1, 2, 3, 4, 5, 6, 7, 8].map(|number| black_box(number * 1000 + deep));
    let parts = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0].map(|number| black_box(number * part));
    if deep == 0 {
        std::panic::resume_unwind(Box::new(()));
    }
    let further = through(deep - 1, part + 1.0);
    further + parts.iter().sum::<f64>() + whole.iter().sum::<u64>() as f64
}
