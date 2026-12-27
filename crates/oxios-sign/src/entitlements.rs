//! What the app may do, signed with it: as a property list, and once more in DER, which is what a phone goes by.

use std::collections::BTreeMap;

use oxios_plist::Value;
use x509_cert::der::{Tag, TagNumber};

use crate::der;
use crate::error::{Error, bad};
use crate::keys::Profile;

/// What the app `identifier` says of itself of what its `profile` allows: who it is, whose it is, and whether a debugger may
/// look into it.
pub fn of(profile: &Profile, identifier: &str) -> Value {
    let mut all = BTreeMap::new();
    let prefix = &profile.prefix;
    let own = format!("{prefix}.{identifier}");
    all.insert("application-identifier".to_owned(), Value::Text(own));
    for key in ["com.apple.developer.team-identifier", "get-task-allow"] {
        if let Some(value) = profile.allowed.get(key) {
            all.insert(key.to_owned(), value.clone());
        }
    }
    Value::Dict(all)
}

/// The same in DER: `[APPLICATION 16] { INTEGER 1, value }`, where a dictionary is `[16]` around its entries, each a sequence
/// of its key and its value, in the order of the keys.
pub fn in_der(value: &Value) -> Result<Vec<u8>, Error> {
    let tag = Tag::Application {
        constructed: true,
        number: TagNumber(16),
    };
    Ok(der::one(tag, &[der::whole(1), put(value)?].concat()))
}

fn put(value: &Value) -> Result<Vec<u8>, Error> {
    Ok(match value {
        Value::Text(it) => der::text(it),
        Value::Whole(it) => der::whole(*it),
        Value::Truth(it) => der::one(Tag::Boolean, &[if *it { 0xff } else { 0 }]),
        Value::List(all) => {
            let all = all.iter().map(put).collect::<Result<Vec<_>, _>>()?;
            der::one(Tag::Sequence, &all.concat())
        }
        Value::Dict(all) => {
            let entry = |(key, value): (&String, &Value)| {
                Ok(der::sequence(&[&der::text(key), &put(value)?]))
            };
            let all = all.iter().map(entry).collect::<Result<Vec<_>, Error>>()?;
            der::context(16, &all.concat())
        }
        other => return bad(format!("what an app may do cannot be told by {other:?}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_where_it_belongs() {
        let value = Value::of([
            ("a", Value::Truth(true)),
            ("b", Value::List(vec![Value::from("x"), Value::Whole(300)])),
        ]);
        let told = [
            0x70, 0x1b, // [APPLICATION 16]
            0x02, 0x01, 0x01, // version 1
            0xb0, 0x16, // a dictionary
            0x30, 0x06, 0x0c, 0x01, b'a', 0x01, 0x01, 0xff, // a: true
            0x30, 0x0c, 0x0c, 0x01, b'b', // b:
            0x30, 0x07, 0x0c, 0x01, b'x', 0x02, 0x02, 0x01, 0x2c, // a list
        ];
        assert_eq!(in_der(&value).unwrap(), told);
        assert!(in_der(&Value::Data(Vec::new())).is_err());
    }
}
