//! The blobs of a signature that lies in a program: each begins with a number for its kind and its size, all numbers with
//! their highest byte first.

use crate::der::oid_bytes;
use crate::error::{Error, bad};
use crate::keys::Identity;
use crate::resources::sealed;

pub const DIRECTORY: u32 = 0xfade_0c02;
pub const EMBEDDED: u32 = 0xfade_0cc0;
const REQUIREMENT: u32 = 0xfade_0c00;
const REQUIREMENTS: u32 = 0xfade_0c01;
pub const ENTITLEMENTS: u32 = 0xfade_7171;
pub const ENTITLEMENTS_DER: u32 = 0xfade_7172;
/// Any other bytes: here, the signature over the directory.
pub const WRAPPER: u32 = 0xfade_0b01;

/// How much of the program a hash is of.
pub const PAGE: usize = 4096;
/// As many bytes of a directory's hash are its name.
pub const HASH: usize = 20;
/// The hashes besides those of the pages, by their numbers: `Info.plist`, the requirements, the files' list, the entitlements
/// and the same in DER. Four and six are nothing's in an app.
pub const SPECIAL: [u32; 5] = [1, 2, 3, 5, 7];
/// The first version whose directory tells of the segment with the instructions, which iOS 15 and later want.
const VERSION: u32 = 0x2_0400;
/// The program is one that is started, no library; a debugger may look into it.
const MAIN_BINARY: u64 = 1;
const DEBUGGED: u64 = 0x10;

/// A blob of this kind around `bytes`.
pub fn blob(kind: u32, bytes: &[u8]) -> Vec<u8> {
    let size = bytes.len() as u32 + 8;
    [&kind.to_be_bytes(), &size.to_be_bytes(), bytes].concat()
}

/// What a program's signature is of: each blob with its place in the list.
pub fn embedded(blobs: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut list = (blobs.len() as u32).to_be_bytes().to_vec();
    let mut at = 12 + 8 * blobs.len() as u32;
    for (place, blob) in blobs {
        list.extend(place.to_be_bytes());
        list.extend(at.to_be_bytes());
        at += blob.len() as u32;
    }
    for (_, blob) in blobs {
        list.extend(blob);
    }
    self::blob(EMBEDDED, &list)
}

/// What the directory is to say.
pub struct Told<'a> {
    pub identifier: &'a str,
    pub team: &'a str,
    /// The program up to its signature.
    pub file: &'a [u8],
    /// How much of it its instructions' segment takes.
    pub text: u64,
    pub debugged: bool,
    /// What the numbers of [`SPECIAL`] are the hashes of.
    pub special: [&'a [u8]; 5],
}

/// The directory: the hash of each page of the program and of what else is signed with it.
pub fn directory(told: &Told<'_>) -> Result<Vec<u8>, Error> {
    let Ok(limit) = u32::try_from(told.file.len()) else {
        return bad("the program is too large");
    };
    const HEAD: u32 = 88;
    let names = [told.identifier, "\0", told.team, "\0"].concat();
    let team = HEAD + told.identifier.len() as u32 + 1;
    let slots = SPECIAL[SPECIAL.len() - 1];
    let hashes = HEAD + names.len() as u32 + slots * 32;
    let mut body = Vec::new();
    let pages = told.file.chunks(PAGE);
    for word in [
        VERSION,
        0, // no flags: it is signed by somebody, and nothing asks for more
        hashes,
        HEAD,
        slots,
        pages.len() as u32,
        limit,
    ] {
        body.extend(word.to_be_bytes());
    }
    // A hash's size, that it is SHA-256, no platform, and the page's size as a power of two.
    body.extend([32, 2, 0, PAGE.ilog2() as u8]);
    // Nothing, no scattered pages, the team, nothing, and that the size before is not too small for the program's.
    for word in [0, 0, team, 0, 0, 0] {
        body.extend(word.to_be_bytes());
    }
    let flags = MAIN_BINARY | if told.debugged { DEBUGGED } else { 0 };
    for long in [0, told.text, flags] {
        body.extend(long.to_be_bytes());
    }
    body.extend(names.as_bytes());
    for slot in (1..=slots).rev() {
        match SPECIAL.iter().position(|known| *known == slot) {
            Some(at) => body.extend(sealed(told.special[at])),
            None => body.extend([0; 32]),
        }
    }
    pages.for_each(|page| body.extend(sealed(page)));
    Ok(blob(DIRECTORY, &body))
}

/// By what a later version of the app is known as the same one's: its name, that Apple's authority stands behind it,
/// who signed it, and that they had their certificate from Apple's office for developers.
pub fn requirements(identifier: &str, with: &Identity) -> Vec<u8> {
    let text = |bytes: &[u8]| {
        let mut text = (bytes.len() as u32).to_be_bytes().to_vec();
        text.extend(bytes);
        text.resize(text.len().next_multiple_of(4), 0);
        text
    };
    let words = |words: &[u32]| {
        words
            .iter()
            .flat_map(|w| w.to_be_bytes())
            .collect::<Vec<u8>>()
    };
    const IDENTIFIER: u32 = 2;
    const AND: u32 = 6;
    const FIELD: u32 = 11;
    const EXTENSION: u32 = 14;
    const APPLES: u32 = 15;
    const EXISTS: u32 = 0;
    const EQUAL: u32 = 1;
    let office = oid_bytes("1.2.840.113635.100.6.2.1");
    let expression = [
        words(&[1, AND, IDENTIFIER]),
        text(identifier.as_bytes()),
        words(&[AND, APPLES, AND, FIELD, 0]),
        text(b"subject.CN"),
        words(&[EQUAL]),
        text(with.name.as_bytes()),
        words(&[EXTENSION, 1]),
        text(office.as_bytes()),
        words(&[EXISTS]),
    ];
    // One of them, the third kind, "designated", after the count and its place.
    let list = [words(&[1, 3, 20]), blob(REQUIREMENT, &expression.concat())];
    blob(REQUIREMENTS, &list.concat())
}
