//! The folder of a person's keys: the key and its request, both made here, and what comes back for them from Apple.
//!
//! ```text
//! key.pem                        the private key, made here. It never leaves the folder
//! request.certSigningRequest     what Apple makes the certificate of
//! *.cer                          the certificate, and Apple's own above it
//! *.mobileprovision              a profile: which app, on which devices, by whose certificate
//! ```

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use getrandom::SysRng;
use oxios_plist::Value;
use rsa::PrivateKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use rsa::sha2::Sha256;
use x509_cert::Certificate;
use x509_cert::der::{DateTime, Decode, Encode, EncodePem, Tag};
use x509_cert::ext::pkix::name::DirectoryString;

use crate::cms;
use crate::der;
use crate::error::{Error, bad};

const KEY: &str = "key.pem";
const REQUEST: &str = "request.certSigningRequest";

/// Who signs, and what for.
pub struct Identity {
    pub(crate) key: PrivateKey,
    pub(crate) leaf: Certificate,
    /// The certificate and those above it, each as its file.
    pub(crate) chain: Vec<Vec<u8>>,
    /// What the certificate calls its owner.
    pub name: String,
    /// The team it was given to.
    pub team: String,
    /// For which app and which devices.
    pub profile: Profile,
}

/// A provisioning profile, by which a phone takes an app that is not from the App Store.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Profile {
    pub(crate) file: Vec<u8>,
    /// What it is called on Apple's site.
    pub name: String,
    /// Which app it is for; one that ends in `*` is for all that begin so.
    pub pattern: String,
    /// When it ends, `2027-12-26T10:00:00Z`: the app starts no more then.
    pub expires: String,
    /// The devices it is for.
    pub devices: Vec<String>,
    pub(crate) prefix: String,
    pub(crate) allowed: BTreeMap<String, Value>,
    certificates: Vec<Vec<u8>>,
}

impl Profile {
    /// Reads a `.mobileprovision`.
    ///
    /// # Errors
    /// It is none.
    pub fn read(file: &[u8]) -> Result<Profile, Error> {
        let text = cms::content(file)?;
        let all = oxios_plist::read(&String::from_utf8_lossy(&text));
        let all = all.map_err(|e| Error::new(e.to_string()))?;
        let get = |key: &str| {
            let value = all.dict().and_then(|all| all.get(key));
            value.ok_or_else(|| Error::new(format!("it does not say `{key}`")))
        };
        let list = |key| get(key).map(|value| value.list().unwrap_or_default().to_vec());
        let Some(allowed) = get("Entitlements")?.dict().cloned() else {
            return bad("its `Entitlements` are no `<dict>`");
        };
        let own = allowed.get("application-identifier").and_then(Value::text);
        let Some((prefix, pattern)) = own.and_then(|own| own.split_once('.')) else {
            return bad("it does not say which app it is for");
        };
        let Value::Date(expires) = get("ExpirationDate")? else {
            return bad("its `ExpirationDate` is no `<date>`");
        };
        let certificates = list("DeveloperCertificates")?.into_iter();
        let certificates = certificates.filter_map(|value| match value {
            Value::Data(bytes) => Some(bytes),
            _ => None,
        });
        // One for a shop's or a company's apps names no devices.
        let devices = list("ProvisionedDevices").unwrap_or_default();
        Ok(Profile {
            file: file.to_vec(),
            name: get("Name")?.text().unwrap_or_default().to_owned(),
            prefix: prefix.to_owned(),
            pattern: pattern.to_owned(),
            expires: expires.clone(),
            devices: devices
                .iter()
                .filter_map(|d| Some(d.text()?.to_owned()))
                .collect(),
            certificates: certificates.collect(),
            allowed,
        })
    }

    /// Whether it is for the app `identifier`.
    pub fn takes(&self, identifier: &str) -> bool {
        match self.pattern.strip_suffix('*') {
            Some(begin) => identifier.starts_with(begin),
            None => identifier == self.pattern,
        }
    }
}

/// Makes a key and the request for its certificate in `folder`, which is made too and which nobody but its user may read.
/// `name` is what the request calls the key; Apple's certificate has the account's name instead.
///
/// # Errors
/// There is a key already, or the folder lies in a repository, or it cannot be kept from others.
pub fn make(folder: &Path, name: &str) -> Result<(), Error> {
    let told = |why: &dyn Display| Error::with(folder.display())(why);
    let above = std::path::absolute(folder).map_err(|why| told(&why))?;
    if above.ancestors().any(|dir| dir.join(".git").exists()) {
        return Err(told(&"it lies in a repository, and a key must not"));
    }
    if folder.join(KEY).exists() {
        return Err(told(
            &"there is a key already, and a certificate goes with it",
        ));
    }
    let key = PrivateKey::new(&mut SysRng, 2048).map_err(Error::with("no key"))?;
    let request = request(&key, name)?;
    let text = key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(Error::with("no key"))?;
    fs::create_dir_all(folder).map_err(|why| told(&why))?;
    close(folder)?;
    fs::write(folder.join(KEY), text.as_bytes()).map_err(|why| told(&why))?;
    fs::write(folder.join(REQUEST), request).map_err(|why| told(&why))
}

/// Lets nobody but this user into `folder`, nor into what will lie there.
fn close(folder: &Path) -> Result<(), Error> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let only = fs::Permissions::from_mode(0o700);
        fs::set_permissions(folder, only).map_err(Error::with(folder.display()))
    }
    #[cfg(not(unix))]
    {
        use std::process::Command;
        // Windows' own tools. A name may be of several users, the number is of one.
        let run = |tool: &str, args: &[&str], folder: Option<&Path>| {
            let ran = Command::new(tool).args(folder).args(args).output();
            let ran = ran.map_err(Error::with(tool))?;
            match ran.status.success() {
                true => Ok(String::from_utf8_lossy(&ran.stdout).into_owned()),
                false => bad(format!("{tool}: {}", String::from_utf8_lossy(&ran.stderr))),
            }
        };
        let user = run("whoami", &["/user", "/fo", "csv", "/nh"], None)?;
        let Some(user) = user
            .trim()
            .rsplit(',')
            .next()
            .map(|user| user.trim_matches('"'))
        else {
            return bad("whoami does not say who this is");
        };
        let grant = format!("*{user}:(OI)(CI)F");
        let args = ["/inheritance:r", "/grant:r", &grant, "/q"];
        run("icacls", &args, Some(folder)).map(drop)
    }
}

/// The request for a certificate (PKCS #10, RFC 2986) for `key`, as text.
fn request(key: &PrivateKey, name: &str) -> Result<String, Error> {
    let told = |why: &dyn Display| Error::with("the request")(why);
    let public = key
        .to_public_key()
        .to_public_key_der()
        .map_err(|why| told(&why))?;
    let common = der::sequence(&[&der::oid("2.5.4.3"), &der::text(name)]);
    let what = der::sequence(&[
        &der::whole(0),
        &der::sequence(&[&der::one(Tag::Set, &common)]),
        public.as_bytes(),
        &der::context(0, &[]),
    ]);
    let signature = key.pkcs1v15_sign::<Sha256>(&what);
    let signature = signature.map_err(Error::with("the key does not sign"))?;
    let request = der::sequence(&[
        &what,
        &der::algorithm("1.2.840.113549.1.1.11"),
        &der::one(Tag::BitString, &[&[0], signature.as_slice()].concat()),
    ]);
    // Read back, so that what goes out is a request.
    let request = x509_cert::request::CertReq::from_der(&request);
    let request = request.and_then(|request| request.to_pem(LineEnding::LF));
    request.map_err(|why| told(&why))
}

/// Finds in `folder` who signs the app `identifier`: the key, its certificate, those above it, and the profile that is for the
/// app and the certificate. Of several, the one that holds longest.
///
/// # Errors
/// What is missing, and where it comes from.
pub fn find(folder: &Path, identifier: &str, now: SystemTime) -> Result<Identity, Error> {
    let told = |why: &dyn Display| Error::with(folder.display())(why);
    let now = DateTime::from_system_time(now).map_err(|why| told(&why))?;
    let text =
        fs::read_to_string(folder.join(KEY)).map_err(Error::with(folder.join(KEY).display()))?;
    // What is wrong with a key is not told: it would tell of the key.
    let key = PrivateKey::from_pkcs8_pem(&text);
    let key =
        key.map_err(|_| Error::new(format!("{}: it is no key", folder.join(KEY).display())))?;
    let public = key
        .to_public_key()
        .to_public_key_der()
        .map_err(|why| told(&why))?;

    let (mut certificates, mut profiles) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(folder).map_err(|why| told(&why))? {
        let path = entry.map_err(|why| told(&why))?.path();
        let of = |why: &dyn Display| Error::with(path.display())(why);
        let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase());
        match ending.as_deref() {
            Some("cer") => {
                let file = fs::read(&path).map_err(|why| of(&why))?;
                let read = Certificate::from_der(&file).map_err(|why| of(&why))?;
                certificates.push((file, read));
            }
            Some("mobileprovision") => {
                let file = fs::read(&path).map_err(|why| of(&why))?;
                profiles.push(Profile::read(&file).map_err(|why| of(&why))?);
            }
            _ => {}
        }
    }

    let own = |of: &Certificate| {
        let of = of.tbs_certificate().subject_public_key_info().to_der();
        of.is_ok_and(|of| of == public.as_bytes())
    };
    let holds = |of: &Certificate| {
        let until = of.tbs_certificate().validity().not_after;
        until.to_date_time() > now
    };
    let mine: Vec<_> = certificates.iter().filter(|(_, c)| own(c)).collect();
    if mine.is_empty() {
        return Err(told(
            &"no certificate (`.cer`) for the key: Apple makes it of the request",
        ));
    }
    let mine: Vec<_> = mine.into_iter().filter(|(_, c)| holds(c)).collect();
    if mine.is_empty() {
        return Err(told(&"the certificate has expired"));
    }
    let known = |profile: &Profile| {
        let same = |file: &Vec<u8>| mine.iter().find(|(mine, _)| mine == file).copied();
        profile.certificates.iter().find_map(same)
    };
    let fits = profiles
        .into_iter()
        .filter(|profile| profile.takes(identifier));
    let fits = fits.filter_map(|profile| Some((known(&profile)?, profile)));
    let Some((leaf, profile)) = fits.max_by(|a, b| a.1.expires.cmp(&b.1.expires)) else {
        return Err(told(&format!(
            "no profile (`.mobileprovision`) is for {identifier} and the certificate"
        )));
    };
    if profile.expires <= now.to_string() {
        return Err(told(&format!("the profile ended at {}", profile.expires)));
    }

    // Upwards from the certificate, as far as the folder has them.
    let mut chain = vec![leaf];
    while let Some(last) = chain.last() {
        let issuer = last.1.tbs_certificate().issuer();
        let above = certificates.iter().find(|(file, c)| {
            c.tbs_certificate().subject() == issuer && !chain.iter().any(|(there, _)| there == file)
        });
        match above {
            Some(above) => chain.push(above),
            None => break,
        }
    }
    if chain.len() < 2 {
        return Err(told(&format!(
            "the certificate is from \"{}\", and no `.cer` is of that",
            leaf.1.tbs_certificate().issuer()
        )));
    }
    let subject = leaf.1.tbs_certificate().subject();
    let text = |text: x509_cert::der::Result<Option<DirectoryString>>| {
        let text = text.ok().flatten().map(|text| text.value().into_owned());
        text.ok_or_else(|| told(&"the certificate does not say whose it is"))
    };
    Ok(Identity {
        name: text(subject.common_name())?,
        team: text(subject.organization_unit())?,
        chain: chain.iter().map(|(file, _)| file.clone()).collect(),
        leaf: leaf.1.clone(),
        key,
        profile,
    })
}
