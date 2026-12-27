//! Reads a signed app back: whether each byte of its folder is what was signed. It shares no code with what signs but for
//! the hash and a few numbers.
//!
//! By whom it was signed, and whether a phone trusts them, is not looked at here: `openssl cms` can.

use std::collections::{BTreeMap, BTreeSet};

use oxios_plist::Value;

use crate::code::{DIRECTORY, EMBEDDED};
use crate::error::{Error, bad};
use crate::program::{LC_CODE_SIGNATURE, commands, u32_at};
use crate::resources::{PLACE, sealed};

/// What a program's signature says, once every page of it is what was signed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Seal {
    /// The app's own name.
    pub identifier: String,
    /// The team that signed it; empty if nobody did, as a linker leaves it.
    pub team: String,
    /// What a phone calls this very app: the hash of all the hashes, cut to twenty bytes.
    pub hash: String,
    /// The hashes of what else is signed with it, by their numbers.
    special: BTreeMap<u32, Vec<u8>>,
    /// The signature's parts, by the numbers of their places.
    parts: BTreeMap<u32, Vec<u8>>,
}

impl Seal {
    /// The signature over the directory (CMS, in DER), and the directory it is over. The first is none if nobody signed it.
    pub fn signature(&self) -> (Option<&[u8]>, &[u8]) {
        let signed = self.parts.get(&0x1_0000).and_then(|blob| blob.get(8..));
        (signed, self.parts.get(&0).map_or(&[], Vec::as_slice))
    }
}

/// Reads a program's signature, and compares each page of it.
///
/// # Errors
/// It has none, or one that is not of this program.
pub fn program(file: &[u8]) -> Result<Seal, Error> {
    oxios_macho::Program::read(file).map_err(Error::with("the program"))?;
    let commands = commands(file)?;
    let Some((at, ..)) = commands
        .iter()
        .find(|(_, kind, _)| *kind == LC_CODE_SIGNATURE)
    else {
        return bad("the program is not signed");
    };
    let (start, size) = (
        u32_at(file, at + 8)? as usize,
        u32_at(file, at + 12)? as usize,
    );
    let blob = file.get(start..).and_then(|rest| rest.get(..size));
    let blob = blob.ok_or_else(|| Error::new("the signature is not in the program"))?;
    let read = Blob(blob);
    if read.u32(0)? != EMBEDDED {
        return bad("the signature is of a kind not known here");
    }
    let mut parts = BTreeMap::new();
    for n in 0..read.u32(8)? as usize {
        let (place, at) = (read.u32(12 + 8 * n)?, read.u32(16 + 8 * n)? as usize);
        let size = read.u32(at + 4)? as usize;
        parts.insert(place, read.bytes(at, size)?.to_vec());
    }

    let Some(directory) = parts.get(&0) else {
        return bad("the signature has no directory");
    };
    let read = Blob(directory);
    if read.u32(0)? != DIRECTORY || read.u32(8)? < 0x2_0400 {
        return bad("the directory is of a kind not known here");
    }
    let (hashes, slots, pages) = (
        read.u32(16)? as usize,
        read.u32(24)?,
        read.u32(28)? as usize,
    );
    let [32, 2, _, power @ 12..=14] = *read.bytes(36, 4)? else {
        return bad("the directory's hashes are of a kind not known here");
    };
    if read.u32(32)? as usize != start {
        return bad("what is signed does not end where the signature begins");
    }
    let given: Vec<&[u8]> = file[..start].chunks(1 << power).collect();
    if given.len() != pages {
        return bad("the directory is of another program");
    }
    for (n, page) in given.into_iter().enumerate() {
        if read.bytes(hashes + 32 * n, 32)? != sealed(page) {
            return bad(format!("page {n} of the program is not what was signed"));
        }
    }
    let mut special = BTreeMap::new();
    for slot in 1..=slots {
        let at = hashes.checked_sub(32 * slot as usize);
        let hash = read.bytes(at.ok_or_else(ends)?, 32)?;
        if hash != [0; 32] {
            special.insert(slot, hash.to_vec());
        }
    }
    let team = match read.u32(48)? as usize {
        0 => String::new(),
        at => read.text(at)?,
    };
    let hash = sealed(directory);
    Ok(Seal {
        identifier: read.text(read.u32(20)? as usize)?,
        team,
        hash: hash[..20]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
        special,
        parts,
    })
}

/// Reads an app back, whose folder holds `files` and whose program is `name`: the program, what is signed with it, and every
/// file.
///
/// # Errors
/// The first thing that is not what was signed.
pub fn check(files: &BTreeMap<String, Vec<u8>>, name: &str) -> Result<Seal, Error> {
    let file = |name: &str| {
        let file = files.get(name).map(Vec::as_slice);
        file.ok_or_else(|| Error::new(format!("{name}: it is not there")))
    };
    let seal = program(file(name)?)?;
    let part = |place| seal.parts.get(&place).map_or(&[][..], Vec::as_slice);
    let list = file(PLACE)?;
    for (slot, what, bytes) in [
        (1, "Info.plist", file("Info.plist")?),
        (2, "what the app is known by", part(2)),
        (3, PLACE, list),
        (5, "what the app may do", part(5)),
        (7, "what the app may do, in DER", part(7)),
    ] {
        if seal.special.get(&slot) != Some(&sealed(bytes)) {
            return bad(format!("{what}: it is not what was signed"));
        }
    }

    let list = oxios_plist::read(&String::from_utf8_lossy(list)).map_err(Error::with(PLACE))?;
    let list = list.dict().and_then(|all| all.get("files2")?.dict());
    let list = list.ok_or_else(|| Error::new(format!("{PLACE}: it lists no files")))?;
    for (name, told) in list {
        let hash = told.dict().and_then(|told| told.get("hash2"));
        if hash != Some(&Value::Data(sealed(file(name)?))) {
            return bad(format!("{name}: it is not what was signed"));
        }
    }
    let known: BTreeSet<&str> = [name, "Info.plist", "PkgInfo", PLACE].into();
    let more = files
        .keys()
        .find(|name| !known.contains(name.as_str()) && !list.contains_key(*name));
    match more {
        Some(name) => bad(format!("{name}: it came after the app was signed")),
        None => Ok(seal),
    }
}

/// Bytes whose numbers have their highest byte first.
struct Blob<'a>(&'a [u8]);

fn ends() -> Error {
    Error::new("the signature is cut off")
}

impl Blob<'_> {
    fn bytes(&self, at: usize, size: usize) -> Result<&[u8], Error> {
        self.0
            .get(at..)
            .and_then(|rest| rest.get(..size))
            .ok_or_else(ends)
    }

    fn u32(&self, at: usize) -> Result<u32, Error> {
        let four = self.0.get(at..).and_then(|rest| rest.first_chunk());
        four.map(|four| u32::from_be_bytes(*four)).ok_or_else(ends)
    }

    /// A text up to its zero.
    fn text(&self, at: usize) -> Result<String, Error> {
        let rest = self.0.get(at..).unwrap_or_default();
        let end = rest.iter().position(|b| *b == 0).ok_or_else(ends)?;
        Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
    }
}
