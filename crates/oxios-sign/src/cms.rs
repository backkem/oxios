//! The signature itself: Cryptographic Message Syntax (RFC 5652), signed data without the data, by one signer with RSA and
//! SHA-256 (RFC 5754).

use std::time::SystemTime;

use oxios_plist::Value;
use rsa::sha2::Sha256;
use x509_cert::der::asn1::{AnyRef, UtcTime};
use x509_cert::der::{Decode, Encode, SliceReader};

use crate::code::HASH;
use crate::der::{algorithm, context, octets, oid, sequence, set, whole};
use crate::error::{Error, bad};
use crate::keys::Identity;
use crate::resources::sealed;

const DATA: &str = "1.2.840.113549.1.7.1";
const SIGNED_DATA: &str = "1.2.840.113549.1.7.2";
const CONTENT_TYPE: &str = "1.2.840.113549.1.9.3";
const MESSAGE_DIGEST: &str = "1.2.840.113549.1.9.4";
const SIGNING_TIME: &str = "1.2.840.113549.1.9.5";
const RSA: &str = "1.2.840.113549.1.1.1";
const SHA_256: &str = "2.16.840.1.101.3.4.2.1";
/// Apple's own: the app's hashes once more, as a property list and as a hash with its kind.
const HASHES: &str = "1.2.840.113635.100.9.1";
const HASHES_BY_KIND: &str = "1.2.840.113635.100.9.2";

/// The signature by `with` over `directory`, made at `now`. Its length depends on `with` alone.
pub fn sign(directory: &[u8], with: &Identity, now: SystemTime) -> Result<Vec<u8>, Error> {
    let hash = sealed(directory);
    let listed = Value::List(vec![Value::Data(hash[..HASH].to_vec())]);
    let listed = oxios_plist::write(&Value::of([("cdhashes", listed)]));
    let since = now.duration_since(SystemTime::UNIX_EPOCH);
    let since = since.map_err(Error::with("this machine's clock"))?;
    let time = UtcTime::from_unix_duration(since).and_then(|time| time.to_der());
    let time = time.map_err(Error::with("this machine's clock"))?;
    let told = |kind: &str, value: Vec<u8>| sequence(&[&oid(kind), &set(vec![value])]);
    let mut told = set(vec![
        told(CONTENT_TYPE, oid(DATA)),
        told(SIGNING_TIME, time),
        told(MESSAGE_DIGEST, octets(&hash)),
        told(HASHES, octets(listed.as_bytes())),
        told(HASHES_BY_KIND, sequence(&[&oid(SHA_256), &octets(&hash)])),
    ]);
    // It is signed as a set and stands there as `[0]`.
    let signature = with.key.pkcs1v15_sign::<Sha256>(&told);
    let signature = signature.map_err(Error::with("the key does not sign"))?;
    told[0] = 0xa0;

    let leaf = with.leaf.tbs_certificate();
    let issuer = leaf.issuer().to_der().and_then(|issuer| {
        let number = leaf.serial_number().to_der()?;
        Ok(sequence(&[&issuer, &number]))
    });
    let issuer = issuer.map_err(Error::with("the certificate"))?;
    let (hashed, signed) = (algorithm(SHA_256), algorithm(RSA));
    let signer = sequence(&[
        &whole(1),
        &issuer,
        &hashed,
        &told,
        &signed,
        &octets(&signature),
    ]);
    let mut certificates = with.chain.clone();
    certificates.sort();
    let data = sequence(&[
        &whole(1),
        &set(vec![hashed]),
        &sequence(&[&oid(DATA)]),
        &context(0, &certificates.concat()),
        &set(vec![signer]),
    ]);
    Ok(sequence(&[&oid(SIGNED_DATA), &context(0, &data)]))
}

/// What is signed in `file`, which holds it itself, as Apple's profiles do. Whether the signature is good is not looked at:
/// the phone does.
pub fn content(file: &[u8]) -> Result<Vec<u8>, Error> {
    let read = || {
        let mut outer = inside(AnyRef::from_der(file)?)?;
        let kind = AnyRef::decode(&mut outer)?;
        let data = AnyRef::from_der(AnyRef::decode(&mut outer)?.value())?;
        let mut data = inside(data)?;
        // A version and the kinds of hashes, then what is signed.
        AnyRef::decode(&mut data)?;
        AnyRef::decode(&mut data)?;
        let mut signed = inside(AnyRef::decode(&mut data)?)?;
        AnyRef::decode(&mut signed)?;
        let bytes = AnyRef::from_der(AnyRef::decode(&mut signed)?.value())?;
        let known = kind.to_der()? == oid(SIGNED_DATA);
        Ok::<_, x509_cert::der::Error>(known.then(|| bytes.value().to_vec()))
    };
    match read() {
        Ok(Some(bytes)) => Ok(bytes),
        _ => bad("it is no signed file"),
    }
}

fn inside(of: AnyRef<'_>) -> Result<SliceReader<'_>, x509_cert::der::Error> {
    SliceReader::new(of.value())
}
