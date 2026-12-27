//! DER (X.690) put together from its parts: what an app may do, the signature and the request for a certificate are in it.

use x509_cert::der::asn1::{AnyRef, ObjectIdentifier};
use x509_cert::der::{Encode, Tag, TagNumber};

/// One value: its kind and its bytes.
pub fn one(tag: Tag, bytes: &[u8]) -> Vec<u8> {
    let whole = AnyRef::new(tag, bytes).and_then(|any| any.to_der());
    // What `der` refuses is more than 256 MB of one value.
    whole.expect("more bytes than an app's description has")
}

/// Values in their order.
pub fn sequence(parts: &[&[u8]]) -> Vec<u8> {
    one(Tag::Sequence, &parts.concat())
}

/// Values whose order says nothing: in that of their bytes, as DER has them.
pub fn set(mut parts: Vec<Vec<u8>>) -> Vec<u8> {
    parts.sort();
    one(Tag::Set, &parts.concat())
}

/// `[number]` around values.
pub fn context(number: u32, bytes: &[u8]) -> Vec<u8> {
    let number = TagNumber(number);
    let constructed = true;
    one(
        Tag::ContextSpecific {
            constructed,
            number,
        },
        bytes,
    )
}

/// The name of a kind, `1.2.840.113549.1.7.2`.
pub fn oid(text: &str) -> Vec<u8> {
    one(Tag::ObjectIdentifier, oid_bytes(text).as_bytes())
}

/// The same without its head.
pub fn oid_bytes(text: &str) -> ObjectIdentifier {
    ObjectIdentifier::new_unwrap(text)
}

/// A kind of algorithm, which has nothing more to say.
pub fn algorithm(text: &str) -> Vec<u8> {
    sequence(&[&oid(text), &one(Tag::Null, &[])])
}

/// A small whole number.
pub fn whole(number: i64) -> Vec<u8> {
    let bytes = number.to_be_bytes();
    // As few bytes as say it: a first one goes that only repeats the sign.
    let more = bytes
        .windows(2)
        .take_while(|two| two[0] == 0 && two[1] < 0x80 || two[0] == 0xff && two[1] >= 0x80);
    one(Tag::Integer, &bytes[more.count()..])
}

pub fn octets(bytes: &[u8]) -> Vec<u8> {
    one(Tag::OctetString, bytes)
}

pub fn text(text: &str) -> Vec<u8> {
    one(Tag::Utf8String, text.as_bytes())
}
