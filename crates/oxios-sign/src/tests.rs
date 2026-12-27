//! An app signed with the made-up keys of `made-up`, and read back.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rsa::pkcs8::DecodePublicKey;
use rsa::sha2::{Digest, Sha256};
use x509_cert::der::{Decode, Encode};

use super::*;

const INFO: &str = "<plist><dict><key>CFBundleExecutable</key><string>app</string>\
    <key>CFBundleIdentifier</key><string>org.oxios.app</string></dict></plist>";

type Files = BTreeMap<String, Vec<u8>>;

fn made_up() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("made-up")
}

/// Noon of 2026-12-26.
fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_286_400)
}

fn nobody() -> Identity {
    keys::find(&made_up(), "org.oxios.app", now()).unwrap()
}

/// The least that is a program for iOS: a page of nothing but the head and one instruction, and one of tables.
fn plain() -> Vec<u8> {
    let words = |words: &[u32]| {
        words
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect::<Vec<u8>>()
    };
    let segment = |name: &str, at: u32, size: u32, protection: u32| {
        let mut to = words(&[0x19, 72]);
        to.extend(name.bytes());
        to.resize(24, 0);
        // Where it lies in memory, how much of it, and the same of the file.
        to.extend(words(&[at, 1, 0x4000, 0, at, 0, size, 0]));
        to.extend(words(&[protection, protection, 0, 0]));
        to
    };
    let mut file = words(&[
        0xfeed_facf,
        0x0100_000c,
        0,
        2,
        5,
        72 * 2 + 24 * 2 + 16,
        0,
        0,
    ]);
    file.extend(segment("__TEXT", 0, 0x4000, 5));
    file.extend(segment("__LINKEDIT", 0x4000, 54, 1));
    file.extend(words(&[0x32, 24, 2, 0x11_0000, 0x11_0000, 0]));
    file.extend(words(&[0x8000_0028, 24, 0x2000, 0, 0, 0]));
    file.extend(words(&[0x8000_0034, 16, 0x4000, 48]));
    file.resize(0x4000, 0);
    // No chain of pointers in either segment, and nothing taken of a library.
    file.extend(words(&[0, 28, 40, 40, 0, 1, 0, 2, 0, 0, 0, 0]));
    file.extend(b"\0_main");
    file.truncate(0x4000 + 54);
    file
}

fn app() -> Files {
    let files: [(&str, &[u8]); 5] = [
        ("Info.plist", INFO.as_bytes()),
        ("app", &plain()),
        ("words/a.txt", b"one"),
        ("nl.lproj/b.txt", b"twee"),
        ("Base.lproj/b.txt", b"two"),
    ];
    files
        .map(|(name, bytes)| (name.to_owned(), bytes.to_vec()))
        .into()
}

fn signed() -> Files {
    let mut files = app();
    sign(&mut files, &nobody(), now()).unwrap();
    files
}

#[test]
fn what_is_signed_is_read_back() {
    let files = signed();
    let seal = seal::check(&files, "app").unwrap();
    let told = (
        seal.identifier.as_str(),
        seal.team.as_str(),
        seal.hash.len(),
    );
    assert_eq!(told, ("org.oxios.app", "NOBODY0000", 40));
    // The program is the one it was, but for its head and what is after it.
    let (before, after) = (plain(), &files["app"]);
    assert_eq!(before[0x200..], after[0x200..before.len()]);
    assert_eq!(oxios_macho::Program::read(after).unwrap().entry, 0x2000);
    // The same again gives the same, also over a signature that is there.
    let mut again = files.clone();
    sign(&mut again, &nobody(), now()).unwrap();
    assert_eq!(again, files);
}

#[test]
fn whatever_is_changed_is_found() {
    let files = signed();
    let limit = plain().len().next_multiple_of(16);
    for (name, bytes) in &files {
        // Of the program, each page and each part of the signature; of the others, the first byte.
        let places = match name.as_str() {
            "app" => vec![24, 0x2000, 0x4010, limit - 1, limit + 80],
            _ => vec![0],
        };
        for at in places {
            let mut other = files.clone();
            other.get_mut(name).unwrap()[at] ^= 1;
            assert!(seal::check(&other, "app").is_err(), "{name} at {at}");
        }
        let mut fewer = files.clone();
        fewer.remove(name);
        assert!(seal::check(&fewer, "app").is_err(), "without {name}");
        // Cut off anywhere it is refused, and never a panic.
        for end in (0..bytes.len()).step_by(61) {
            let mut other = files.clone();
            other.insert(name.clone(), bytes[..end].to_vec());
            assert!(seal::check(&other, "app").is_err(), "{name} cut at {end}");
        }
    }
    let mut more = files.clone();
    more.insert("words/b.txt".to_owned(), Vec::new());
    let why = seal::check(&more, "app").unwrap_err().to_string();
    assert!(why.contains("words/b.txt"), "{why}");
}

#[test]
fn a_languages_files_may_be_missing_and_no_others() {
    let files = signed();
    let list = oxios_plist::read(std::str::from_utf8(&files[resources::PLACE]).unwrap()).unwrap();
    let new = list.dict().unwrap()["files2"].dict().unwrap();
    let names: Vec<&str> = new.keys().map(String::as_str).collect();
    let all = [
        "Base.lproj/b.txt",
        "embedded.mobileprovision",
        "nl.lproj/b.txt",
        "words/a.txt",
    ];
    assert_eq!(names, all);
    let optional = |name: &str| new[name].dict().unwrap().contains_key("optional");
    assert_eq!(all.map(optional), [false, false, true, false]);
}

#[test]
fn the_signature_is_over_the_directory() {
    // The parts of RFC 5652, section 5, found by their order, and the signature checked with the certificate's own key.
    use x509_cert::der::asn1::AnyRef;
    fn parts(of: &[u8]) -> Vec<Vec<u8>> {
        let mut rest = AnyRef::from_der(of).unwrap().value();
        let mut all = Vec::new();
        while !rest.is_empty() {
            let (one, after) = AnyRef::from_der_partial(rest).unwrap();
            all.push(one.to_der().unwrap());
            rest = after;
        }
        all
    }
    let files = signed();
    let seal = seal::check(&files, "app").unwrap();
    let (signature, directory) = seal.signature();
    let data = parts(&parts(&parts(signature.unwrap())[1])[0]);
    let [_, _, _, certificates, signers] = data.as_slice() else {
        panic!("{} parts", data.len());
    };
    let certificates = parts(certificates);
    assert_eq!(certificates.len(), 3);
    let signer = parts(&parts(signers)[0]);
    let mut told = signer[3].clone();
    let digest = Sha256::digest(directory);
    assert!(told.windows(32).any(|part| part == digest.as_slice()));
    told[0] = 0x31;
    let leaf = nobody().leaf;
    assert!(certificates.contains(&leaf.to_der().unwrap()));
    let key = leaf
        .tbs_certificate()
        .subject_public_key_info()
        .to_der()
        .unwrap();
    let key = rsa::PublicKey::from_public_key_der(&key).unwrap();
    let signature = AnyRef::from_der(&signer[5]).unwrap().value();
    key.pkcs1v15_verify::<Sha256>(&told, signature).unwrap();
}

#[test]
fn what_cannot_be_signed_is_said() {
    let with = nobody();
    let said = |change: &dyn Fn(&mut Files)| {
        let mut files = app();
        change(&mut files);
        sign(&mut files, &with, now()).unwrap_err().to_string()
    };
    let info = |from: &str, to: &str| INFO.replace(from, to).into_bytes();
    let none = said(&|files| drop(files.remove("Info.plist")));
    assert!(none.contains("no app"), "{none}");
    let none = said(&|files| drop(files.remove("app")));
    assert!(none.contains("no app, its program"), "{none}");
    let other =
        said(&|files| drop(files.insert("Info.plist".into(), info("org.oxios.app", "org.other"))));
    assert!(other.contains("the profile is for org.oxios.*"), "{other}");
    let second = said(&|files| drop(files.insert("Frameworks/x".into(), plain())));
    assert!(
        second.contains("Frameworks/x: a second program"),
        "{second}"
    );
    let full = said(&|files| files.get_mut("app").unwrap()[32 + 208] = 1);
    assert!(full.contains("no room"), "{full}");
}

#[test]
fn a_folder_without_something_says_what() {
    let told = |identifier: &str, now| {
        keys::find(&made_up(), identifier, now)
            .err()
            .unwrap()
            .to_string()
    };
    let other = told("org.other.app", now());
    assert!(other.contains("no profile"), "{other}");
    let late = now() + Duration::from_secs(200 * 366 * 86_400);
    let late = told("org.oxios.app", late);
    assert!(late.contains("expired"), "{late}");

    let folder = std::env::temp_dir().join(format!("oxios-sign-{}", std::process::id()));
    keys::make(&folder, "a key").unwrap();
    let again = keys::make(&folder, "a key").unwrap_err().to_string();
    assert!(again.contains("already"), "{again}");
    let request = std::fs::read_to_string(folder.join("request.certSigningRequest")).unwrap();
    assert!(
        request.starts_with("-----BEGIN CERTIFICATE REQUEST-----"),
        "{request}"
    );
    let find = || {
        keys::find(&folder, "org.oxios.app", now())
            .err()
            .unwrap()
            .to_string()
    };
    let without = find();
    assert!(without.contains("no certificate"), "{without}");
    // Another's certificate is not this key's.
    std::fs::copy(made_up().join("leaf.cer"), folder.join("leaf.cer")).unwrap();
    assert!(find().contains("no certificate"));
    std::fs::copy(made_up().join("key.pem"), folder.join("key.pem")).unwrap();
    std::fs::copy(
        made_up().join("profile.mobileprovision"),
        folder.join("a.mobileprovision"),
    )
    .unwrap();
    let above = find();
    assert!(above.contains("Office for Developers"), "{above}");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_key_is_not_made_in_a_repository() {
    let why = keys::make(&made_up().join("more"), "a key")
        .unwrap_err()
        .to_string();
    assert!(why.contains("repository"), "{why}");
}
