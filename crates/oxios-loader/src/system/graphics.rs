//! What is needed of Core Graphics: an image over bytes of the program's.
//!
//! The bytes stay the program's until it is told that they are needed no more. Until then it may neither change them
//! nor give them back, and here both stop the run.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::{Arc, LazyLock, Mutex};

use super::foundation::{PLAIN, constant, nothing, string_of};
use super::objects::{Held, Id, Kind, body, locked, release};
use super::{Entry, answers};
use crate::stop::stop;

pub const LIBRARY: &str = "/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics";

pub const ANSWERS: &[Entry] = answers! {
    "_CGColorSpaceCreateWithName" => space,
    "_CGColorSpaceRelease" => release,
    "_CGDataProviderCreateWithData" => provider,
    "_CGDataProviderRelease" => release,
    "_CGImageCreate" => image,
    "_CGImageRelease" => release,
};

pub const VALUES: &[Entry] = &[
    ("_kCGColorSpaceSRGB", || *SRGB),
    // Names of others, of which none is made here.
    ("_kCGColorSpaceDisplayP3", || {
        named("kCGColorSpaceDisplayP3")
    }),
    ("_kCGColorSpaceExtendedLinearSRGB", || {
        named("kCGColorSpaceExtendedLinearSRGB")
    }),
    ("_kCGColorSpaceExtendedSRGB", || {
        named("kCGColorSpaceExtendedSRGB")
    }),
];

/// They are no classes of Objective-C's, and are held and let go all the same.
pub const KINDS: &[Kind] = &[
    Kind {
        name: "CGColorSpace",
        ..PLAIN
    },
    Kind {
        name: "CGDataProvider",
        ..PLAIN
    },
    Kind {
        name: "CGImage",
        ..PLAIN
    },
];

static SRGB: LazyLock<usize> = LazyLock::new(|| named("kCGColorSpaceSRGB"));

fn named(name: &str) -> usize {
    constant(string_of(name))
}

type Release = unsafe extern "C" fn(*mut c_void, *const c_void, usize);

/// Bytes of the program's.
struct Provider {
    data: usize,
    size: usize,
    /// Of the bytes, when they were handed over.
    sum: u64,
    info: usize,
    release: Option<Release>,
}

/// An image that a program made.
pub struct Image {
    pub width: usize,
    pub height: usize,
    row: usize,
    provider: Held,
}

/// Where bytes begin that an image still needs, and how many times.
static NEEDED: Mutex<BTreeMap<usize, usize>> = Mutex::new(BTreeMap::new());

/// Stops the run if memory that is given back, `size` bytes at `at`, holds bytes that an image needs.
pub fn given_back(at: usize, size: usize) {
    if let Some((data, _)) = locked(&NEEDED).range(at..at + size).next() {
        stop!("the memory at {data:#x} is given back, and an image still has its pixels there");
    }
}

impl Provider {
    fn bytes(&self) -> &[u8] {
        // SAFETY: the program's word: so many bytes until it is told otherwise. That it keeps it is looked at.
        unsafe {
            std::slice::from_raw_parts(std::ptr::with_exposed_provenance(self.data), self.size)
        }
    }

    fn check(&self) {
        if sum(self.bytes()) != self.sum {
            stop!("pixels were changed while an image had them");
        }
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        self.check();
        {
            let mut needed = locked(&NEEDED);
            if let Some(times) = needed.get_mut(&self.data) {
                *times -= 1;
                if *times == 0 {
                    needed.remove(&self.data);
                }
            }
        }
        if let Some(release) = self.release {
            let info = std::ptr::with_exposed_provenance_mut(self.info);
            let data = std::ptr::with_exposed_provenance(self.data);
            // SAFETY: as `CGDataProviderCreateWithData` is documented to do, once.
            unsafe { release(info, data, self.size) };
        }
    }
}

impl Image {
    /// The colours, row after row, each with how many pixels in a row have it: red, green and blue in a number.
    pub fn colours(&self) -> Vec<(usize, u32)> {
        let provider = body::<Provider>(self.provider.id(), "the display");
        provider.check();
        let mut runs: Vec<(usize, u32)> = Vec::new();
        for row in provider.bytes().chunks_exact(self.row).take(self.height) {
            let (row, _) = row[..self.width * 4].as_chunks::<4>();
            for run in row.chunk_by(|one, next| one == next) {
                let [red, green, blue, _] = run[0];
                let colour = u32::from_be_bytes([0, red, green, blue]);
                match runs.last_mut() {
                    Some((count, last)) if *last == colour => *count += run.len(),
                    _ => runs.push((run.len(), colour)),
                }
            }
        }
        runs
    }
}

/// A number that is another one if a byte is: sums, and sums of the sums, side by side so that it is quick.
fn sum(bytes: &[u8]) -> u64 {
    let (blocks, rest) = bytes.as_chunks::<32>();
    let (mut ones, mut twos) = ([0u64; 4], [0u64; 4]);
    for block in blocks {
        let (words, _) = block.as_chunks::<8>();
        for (at, word) in words.iter().enumerate() {
            ones[at] = ones[at].wrapping_add(u64::from_le_bytes(*word));
            twos[at] = twos[at].wrapping_add(ones[at]);
        }
    }
    let step = |sum: u64, word: &u64| (sum.rotate_left(5) ^ word).wrapping_mul(0x0100_0000_01b3);
    let sum = ones.iter().chain(&twos).fold(0, step);
    rest.iter()
        .fold(sum, |sum, byte| step(sum, &u64::from(*byte)))
}

extern "C" fn space(name: Id) -> Id {
    // SAFETY: `constant` put an object's address there for good.
    if name != unsafe { *std::ptr::with_exposed_provenance::<Id>(*SRGB) } {
        stop!("_CGColorSpaceCreateWithName has no answer yet for another than kCGColorSpaceSRGB");
    }
    Held::new("CGColorSpace", nothing()).give()
}

unsafe extern "C" fn provider(
    info: *mut c_void,
    data: *const c_void,
    size: usize,
    release: Option<Release>,
) -> Id {
    if data.is_null() || size == 0 {
        stop!("_CGDataProviderCreateWithData is given no bytes");
    }
    let mut provider = Provider {
        data: data.expose_provenance(),
        size,
        sum: 0,
        info: info.expose_provenance(),
        release,
    };
    provider.sum = sum(provider.bytes());
    *locked(&NEEDED).entry(provider.data).or_insert(0) += 1;
    Held::new("CGDataProvider", Arc::new(provider)).give()
}

/// Of all forms a picture can have, the one ours have: four bytes a pixel, the last of them nothing.
#[allow(clippy::too_many_arguments)]
extern "C" fn image(
    width: usize,
    height: usize,
    component: usize,
    pixel: usize,
    row: usize,
    space: Id,
    bitmap: u32,
    provider: Id,
    decode: *const f64,
    small: u64,
) -> Id {
    const CALL: &str = "_CGImageCreate";
    // The last two arguments, a yes or no and four bytes, are the first on the stack that are smaller than eight
    // bytes. There an iPhone puts each on its own boundary, and Linux each in eight bytes.
    let (interpolate, intent) = (small as u8 != 0, (small >> 32) as i32);
    // kCGImageAlphaNoneSkipLast, and kCGRenderingIntentDefault.
    let form = (component, pixel, bitmap, intent, interpolate);
    if form != (8, 32, 5, 0, false) || !decode.is_null() {
        stop!("{CALL} has no answer yet for pixels of the form {form:?}");
    }
    body::<super::foundation::Nothing>(space, CALL);
    let bytes = body::<Provider>(provider, CALL).size;
    let enough = row >= width * 4 && row * height <= bytes;
    if width == 0 || height == 0 || !enough {
        stop!("{CALL}: {bytes} bytes are not {height} rows of {row}, or a row not {width} pixels");
    }
    let image = Image {
        width,
        height,
        row,
        provider: Held::keep(provider, CALL),
    };
    Held::new("CGImage", Arc::new(image)).give()
}
