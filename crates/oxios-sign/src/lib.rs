//! Signs an iPhone app on any PC, for the devices of its owner. `docs/signing.md` of this repository describes each part of what
//! is written, and where it was read.
//!
//! [`keys::make`] makes a key and the request by which Apple gives a certificate for it. With the certificate and a profile in
//! the same folder, [`keys::find`] gives the [`Identity`] that [`sign`]s an app. [`seal::check`] reads a signed app back, with
//! code of its own.
//!
//! Nothing here asks a network, and the key stays in its folder: it is never in an error or on a screen.

mod cms;
mod code;
mod der;
mod entitlements;
mod error;
pub mod keys;
mod program;
mod resources;
pub mod seal;

use std::collections::BTreeMap;
use std::time::SystemTime;

pub use error::Error;
use error::bad;
use keys::Identity;
use oxios_plist::Value;

/// Signs the app whose folder holds `files`, each by its name from there with `/`: puts the profile and the list of files in,
/// and the signature into the program. An app that is signed already is signed anew.
///
/// # Errors
/// The folder is no app, or not one that `with`'s profile is for; or it holds a second program, which would want a
/// signature of its own.
pub fn sign(
    files: &mut BTreeMap<String, Vec<u8>>,
    with: &Identity,
    now: SystemTime,
) -> Result<(), Error> {
    let Some(info) = files.get("Info.plist").cloned() else {
        return bad("it is no app: it has no Info.plist");
    };
    let (identifier, name) = told(&info)?;
    if !with.profile.takes(&identifier) {
        let pattern = &with.profile.pattern;
        let why = format!("the profile is for {pattern}, and the app is {identifier}");
        return bad(why);
    }
    let Some(file) = files.get(&name).cloned() else {
        return bad(format!("it has no {name}, its program"));
    };
    files.insert(
        "embedded.mobileprovision".to_owned(),
        with.profile.file.clone(),
    );
    let list = oxios_plist::write(&resources::list(files, &name)?).into_bytes();
    files.insert(resources::PLACE.to_owned(), list.clone());

    let allowed = entitlements::of(&with.profile, &identifier);
    let in_der = code::blob(code::ENTITLEMENTS_DER, &entitlements::in_der(&allowed)?);
    let debugged = allowed.dict().and_then(|all| all.get("get-task-allow"));
    let debugged = debugged == Some(&Value::Truth(true));
    let allowed = oxios_plist::write(&allowed);
    let allowed = code::blob(code::ENTITLEMENTS, allowed.as_bytes());
    let requirements = code::requirements(&identifier, with);
    let signature = |room: &program::Room| {
        let directory = code::directory(&code::Told {
            identifier: &identifier,
            team: &with.team,
            file: &room.file,
            text: room.text,
            debugged,
            special: [&info, &requirements, &list, &allowed, &in_der],
        })?;
        let signed = cms::sign(&directory, with, now)?;
        Ok::<_, Error>(code::embedded(&[
            (0, directory),
            (2, requirements.clone()),
            (5, allowed.clone()),
            (7, in_der.clone()),
            (0x1_0000, code::blob(code::WRAPPER, &signed)),
        ]))
    };
    // The program says how long its signature is, and the signature is of that: so once for the length.
    let size = signature(&program::room(&file, 0)?)?.len();
    let size = size.next_multiple_of(16);
    let room = program::room(&file, size as u32)?;
    let mut signature = signature(&room)?;
    signature.resize(size, 0);
    files.insert(name, [room.file, signature].concat());
    Ok(())
}

/// The app's own name and its program's, by its `Info.plist`.
fn told(info: &[u8]) -> Result<(String, String), Error> {
    let info =
        oxios_plist::read(&String::from_utf8_lossy(info)).map_err(Error::with("Info.plist"))?;
    let text = |key: &str| {
        let text = info.dict().and_then(|all| all.get(key)?.text());
        let text = text.filter(|text| !text.is_empty() && !text.contains('\0'));
        let text = text.map(str::to_owned);
        text.ok_or_else(|| Error::new(format!("Info.plist has no text for `{key}`")))
    };
    Ok((text("CFBundleIdentifier")?, text("CFBundleExecutable")?))
}

#[cfg(test)]
mod tests;
