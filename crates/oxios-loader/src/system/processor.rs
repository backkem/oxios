//! What the program asks of the processor it runs on. The answers are those of the machine that is played on, not a
//! phone's: an instruction that is said to be there is executed.

use std::ffi::{CStr, c_char, c_int, c_long, c_void};

use super::{Entry, answers};
use crate::linux;
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_sysconf" => sysconf,
    "_sysctlbyname" => by_name,
};

extern "C" fn sysconf(name: c_int) -> c_long {
    const SC_PAGESIZE: c_int = 29;
    const SC_NPROCESSORS_ONLN: c_int = 58;
    match name {
        SC_PAGESIZE => oxios_macho::PAGE as c_long,
        SC_NPROCESSORS_ONLN => {
            std::thread::available_parallelism().map_or(1, |n| n.get() as c_long)
        }
        _ => stop!("_sysconf has no answer yet for {name}"),
    }
}

/// Which instructions the processor has: 1 for those that are there, 0 for others.
unsafe extern "C" fn by_name(
    name: *const c_char,
    answer: *mut c_int,
    size: *mut usize,
    new: *const c_void,
    _new_size: usize,
) -> c_int {
    // SAFETY: the caller's name.
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    // Linux's `asm/hwcap.h` for ARM64.
    let flag = match &*name {
        "hw.optional.arm.FEAT_DIT" => 1 << 24,
        "hw.optional.arm.FEAT_SHA3" | "hw.optional.armv8_2_sha3" => 1 << 17,
        "hw.optional.arm.FEAT_SHA512" | "hw.optional.armv8_2_sha512" => 1 << 21,
        _ => stop!("_sysctlbyname has no answer yet for {name}"),
    };
    if !new.is_null() || answer.is_null() || size.is_null() {
        stop!("_sysctlbyname has no answer yet for a call that does not only ask");
    }
    const AT_HWCAP: u64 = 16;
    // SAFETY: it only says something; and the caller's places for a number and its size.
    unsafe {
        if *size < size_of::<c_int>() {
            stop!("_sysctlbyname has no answer yet for {} bytes", *size);
        }
        *answer = c_int::from(linux::getauxval(AT_HWCAP) & flag != 0);
        *size = size_of::<c_int>();
    }
    0
}
