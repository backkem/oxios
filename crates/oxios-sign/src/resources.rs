//! `_CodeSignature/CodeResources`: the hash of every file of the app but its program.

use std::collections::BTreeMap;

use oxios_plist::Value;
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::error::{Error, bad};

/// Where the list lies in the app's folder.
pub const PLACE: &str = "_CodeSignature/CodeResources";

/// The files that are not on the newer list, since the signature names them itself or nobody needs them.
const APART: [&str; 2] = ["Info.plist", "PkgInfo"];

/// The list for `files`, whose program is `program`.
///
/// # Errors
/// One of them is code of its own, which would have to be signed for itself.
pub fn list(files: &BTreeMap<String, Vec<u8>>, program: &str) -> Result<Value, Error> {
    let (mut old, mut new) = (BTreeMap::new(), BTreeMap::new());
    for (name, bytes) in files {
        if name == program || name.starts_with("_CodeSignature/") {
            continue;
        }
        if code(bytes) {
            return bad(format!(
                "{name}: a second program in an app is not signed here"
            ));
        }
        // A language's own files: an app is whole without them.
        let optional = name.contains(".lproj/") && !name.starts_with("Base.lproj/");
        let hash = Value::Data(Sha1::digest(bytes).to_vec());
        let mut entry = BTreeMap::from([("hash2".to_owned(), Value::Data(sealed(bytes)))]);
        let mut first = hash.clone();
        if optional {
            entry.insert("optional".to_owned(), Value::Truth(true));
            first = Value::of([("hash", hash), ("optional", Value::Truth(true))]);
        }
        old.insert(name.clone(), first);
        if !APART.contains(&name.as_str()) {
            new.insert(name.clone(), Value::Dict(entry));
        }
    }
    let (rules, rules2) = rules();
    Ok(Value::of([
        ("files", Value::Dict(old)),
        ("files2", Value::Dict(new)),
        ("rules", rules),
        ("rules2", rules2),
    ]))
}

/// The hash that counts.
pub fn sealed(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

/// Whether a file begins as a program or a library does, for one processor or several.
fn code(bytes: &[u8]) -> bool {
    let first = bytes.first_chunk().map(|four| u32::from_be_bytes(*four));
    matches!(
        first,
        Some(0xcffa_edfe | 0xcefa_edfe | 0xcafe_babe | 0xcafe_babf)
    )
}

/// Which files are on the lists, and which may be missing, by the names' form: as every app has them.
fn rules() -> (Value, Value) {
    let rule = |weight: &str, more: Option<&str>| {
        let mut rule = BTreeMap::from([("weight".to_owned(), Value::Real(weight.to_owned()))]);
        rule.extend(more.map(|more| (more.to_owned(), Value::Truth(true))));
        Value::Dict(rule)
    };
    let languages = [
        ("^.*", Value::Truth(true)),
        ("^.*\\.lproj/", rule("1000", Some("optional"))),
        ("^.*\\.lproj/locversion.plist$", rule("1100", Some("omit"))),
        ("^Base\\.lproj/", rule("1010", None)),
    ];
    let of = |more: Vec<(&str, Value)>| {
        let all = languages.iter().cloned().chain(more);
        Value::Dict(all.map(|(key, value)| (key.to_owned(), value)).collect())
    };
    let old = of(vec![("^version.plist$", Value::Truth(true))]);
    let new = of(vec![
        (".*\\.dSYM($|/)", rule("11", None)),
        ("^(.*/)?\\.DS_Store$", rule("2000", Some("omit"))),
        ("^Info\\.plist$", rule("20", Some("omit"))),
        ("^PkgInfo$", rule("20", Some("omit"))),
        ("^embedded\\.provisionprofile$", rule("20", None)),
        ("^version\\.plist$", rule("20", None)),
    ]);
    (old, new)
}
