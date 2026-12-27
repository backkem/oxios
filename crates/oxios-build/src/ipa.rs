//! An app as one file, as a phone fetches it: `NAME.ipa`, a zip whose `Payload` holds the app's folder; and what tells the
//! phone of it, a manifest.
//!
//! The files are in the zip as they are, not compressed. Written to PKWARE's "APPNOTE.TXT - .ZIP File Format Specification", 6.3.10.

use std::path::Path;

use oxios_plist::Value;

use crate::error::Error;
use crate::info::Info;
use crate::package::files_below;

/// What stands in a [`manifest`] where the address of the `.ipa` is to be: whoever serves it knows that.
pub const ADDRESS: &str = "https://ipa.invalid/";

/// The app in `folder` as an `.ipa`. The same folder gives the same bytes: no times are kept.
///
/// # Errors
/// The folder is no app, or too large for this form of a zip, 4 GB.
pub fn ipa(folder: &Path) -> Result<Vec<u8>, Error> {
    let files = files_below(folder)?;
    let text = files.iter().find(|(name, _)| name == "Info.plist");
    let text = text.ok_or_else(|| Error::at(folder, "it has no Info.plist"))?;
    let info = Info::read(&String::from_utf8_lossy(&text.1)).map_err(Error::with(folder))?;
    let files = files.into_iter().map(|(name, bytes)| {
        // The rights a Unix gives them, which a phone keeps.
        let mode = if name == info.executable {
            0o755
        } else {
            0o644
        };
        (
            format!("Payload/{}.app/{name}", info.executable),
            bytes,
            mode,
        )
    });
    zip(files).ok_or_else(|| Error::at(folder, "it is too large for an .ipa"))
}

/// The manifest of the app `info`, with [`ADDRESS`] where its `.ipa` is.
pub fn manifest(info: &Info) -> String {
    let text = |key: &str| {
        info.all
            .get(key)
            .cloned()
            .unwrap_or(Value::Text(String::new()))
    };
    let asset = Value::of([
        ("kind", Value::from("software-package")),
        ("url", Value::from(ADDRESS)),
    ]);
    let metadata = Value::of([
        ("bundle-identifier", text("CFBundleIdentifier")),
        ("bundle-version", text("CFBundleShortVersionString")),
        ("kind", Value::from("software")),
        ("title", text("CFBundleName")),
    ]);
    let item = Value::of([("assets", Value::List(vec![asset])), ("metadata", metadata)]);
    oxios_plist::write(&Value::of([("items", Value::List(vec![item]))]))
}

/// A zip of `files`, each with its name, its bytes and its rights; none if one is too large, or there are too many.
fn zip(files: impl Iterator<Item = (String, Vec<u8>, u32)>) -> Option<Vec<u8>> {
    let (mut all, mut list, mut count) = (Vec::new(), Vec::new(), 0u16);
    for (name, bytes, mode) in files {
        let at = u32::try_from(all.len()).ok()?;
        let size = u32::try_from(bytes.len()).ok()?;
        // Version 2.0 is needed; the names are in UTF-8; the files as they are; the first day such a file can tell of.
        let mut both = Vec::new();
        for half in [20u16, 1 << 11, 0, 0, 1 << 5 | 1] {
            both.extend(half.to_le_bytes());
        }
        for word in [sum(&bytes), size, size] {
            both.extend(word.to_le_bytes());
        }
        both.extend(u16::try_from(name.len()).ok()?.to_le_bytes());
        both.extend([0; 2]);
        all.extend(b"PK\x03\x04");
        all.extend(&both);
        all.extend(name.as_bytes());
        all.extend(bytes);

        list.extend(b"PK\x01\x02");
        // Made by a Unix, as the rights say.
        list.extend([20, 3]);
        list.extend(&both);
        list.extend([0; 6]);
        list.extend(((0o100_000 | mode) << 16).to_le_bytes());
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
        count = count.checked_add(1)?;
    }
    let (at, size) = (
        u32::try_from(all.len()).ok()?,
        u32::try_from(list.len()).ok()?,
    );
    all.extend(list);
    all.extend(b"PK\x05\x06\0\0\0\0");
    all.extend(count.to_le_bytes());
    all.extend(count.to_le_bytes());
    all.extend(size.to_le_bytes());
    all.extend(at.to_le_bytes());
    all.extend([0; 2]);
    Some(all)
}

/// The sum by which a zip knows its files: CRC-32.
fn sum(bytes: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|byte| {
        (0..8).fold(byte as u32, |sum, _| (sum >> 1) ^ ((sum & 1) * 0xedb8_8320))
    });
    !bytes.iter().fold(!0, |sum, byte| {
        (sum >> 8) ^ table[(sum as u8 ^ byte) as usize]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sum_is_the_known_one() {
        assert_eq!(sum(b"123456789"), 0xcbf4_3926);
        assert_eq!(sum(b""), 0);
    }

    #[test]
    fn a_zip_has_each_file_where_it_says() {
        let files = [("a/b", &b"one"[..], 0o755), ("a/c", b"", 0o644)];
        let files = files.map(|(name, bytes, mode)| (name.to_owned(), bytes.to_vec(), mode));
        let zip = zip(files.into_iter()).unwrap();
        // The local head of 30 bytes, the name of 3, the bytes; then the second's.
        assert_eq!(&zip[30..36], b"a/bone");
        assert_eq!(&zip[36..40], b"PK\x03\x04");
        let list = 36 + 33;
        assert_eq!(&zip[list..list + 4], b"PK\x01\x02");
        // The second one's place, and the list's at the end.
        assert_eq!(zip[list + 49 + 42..][..4], 36u32.to_le_bytes());
        assert_eq!(zip[zip.len() - 6..][..4], (list as u32).to_le_bytes());
        assert_eq!(zip.len(), list + 2 * 49 + 22);
    }
}
