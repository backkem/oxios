//! An app's folder looked at once more, from what is in it alone.

use std::collections::BTreeMap;
use std::path::Path;

use oxios_macho::Program;
use oxios_sign::seal::{self, Seal};

use crate::error::Error;
use crate::info::{Info, version};
use crate::package::files_below;

/// What an app's folder was found to hold.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Checked {
    /// What its `Info.plist` says.
    pub info: Info,
    /// Its files with their sizes, in the order of their names.
    pub files: Vec<(String, usize)>,
    /// The libraries of the phone its program takes something from, and how many functions or values.
    pub takes: BTreeMap<String, usize>,
    /// The number by which a crash report names the program, as such a report writes it; none if it has none.
    pub uuid: Option<String>,
    /// What its signature says; none if it is not signed.
    pub seal: Option<Seal>,
}

/// Checks a folder this crate wrote: `Info.plist` has what an iPhone must be told of an app; the program it names is there,
/// is one that an iPhone's loader takes, as far as `oxios-macho` understands it, and is for the same oldest iOS; and if the app is
/// signed, each byte of it is what was signed.
///
/// # Errors
/// The first of these that does not hold.
pub fn check(folder: &Path) -> Result<Checked, Error> {
    let files = files_below(folder)?;
    let file = |name: &str| {
        let found = files.iter().find(|(there, _)| there == name);
        found.map(|(_, bytes)| bytes.as_slice()).ok_or_else(|| {
            let why = "no such file in the app's folder";
            Error::at(&folder.join(name), why)
        })
    };
    let info = Info::read(&String::from_utf8_lossy(file("Info.plist")?))
        .map_err(Error::with(&folder.join("Info.plist")))?;
    let path = folder.join(&info.executable);
    let program = Program::read(file(&info.executable)?).map_err(Error::with(&path))?;
    if version(&info.oldest) != Some(program.oldest) {
        let [major, minor, patch] = program.oldest;
        let why = format!(
            "is for iOS {major}.{minor}.{patch} and later, and `MinimumOSVersion` is {}",
            info.oldest
        );
        return Err(Error::at(&path, why));
    }
    let mut takes = BTreeMap::new();
    for import in &program.imports {
        *takes.entry(import.library.clone()).or_default() += 1;
    }
    let signed = files
        .iter()
        .any(|(name, _)| name.starts_with("_CodeSignature/"));
    let seal = signed.then(|| seal::check(&files.iter().cloned().collect(), &info.executable));
    let seal = seal.transpose().map_err(Error::with(folder))?;
    Ok(Checked {
        info,
        seal,
        files: files
            .iter()
            .map(|(name, b)| (name.clone(), b.len()))
            .collect(),
        takes,
        uuid: program.uuid.map(spelled),
    })
}

/// A number of sixteen bytes as it is written: `01234567-89AB-CDEF-0123-456789ABCDEF`.
fn spelled(uuid: [u8; 16]) -> String {
    let mut text = String::new();
    for (at, byte) in uuid.iter().enumerate() {
        if matches!(at, 4 | 6 | 8 | 10) {
            text.push('-');
        }
        text.push_str(&format!("{byte:02X}"));
    }
    text
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_uuid_is_spelled_as_reports_do() {
        let uuid = std::array::from_fn(|at| (at * 0x11) as u8);
        assert_eq!(super::spelled(uuid), "00112233-4455-6677-8899-AABBCCDDEEFF");
    }
}
