//! An app's folder, signed where it lies.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use oxios_sign::keys::{self, Identity};

use crate::check::{Checked, check};
use crate::error::Error;
use crate::package::files_below;

/// Signs the app in `folder` by the folder of keys `with`, at `now`, and checks what came out. Gives who signed it and for
/// which devices, and what was found.
///
/// # Errors
/// The folder is no app, or `with` lacks something for it.
pub fn sign(folder: &Path, with: &Path, now: SystemTime) -> Result<(Identity, Checked), Error> {
    let info = check(folder)?.info;
    let words = |why: oxios_sign::Error| Error::new(why.to_string());
    let with = keys::find(with, &info.identifier, now).map_err(words)?;
    let before: BTreeMap<_, _> = files_below(folder)?.into_iter().collect();
    let mut files = before.clone();
    oxios_sign::sign(&mut files, &with, now).map_err(Error::with(folder))?;
    let new = |(name, bytes): &(&String, &Vec<u8>)| before.get(*name) != Some(*bytes);
    for (name, bytes) in files.iter().filter(new) {
        let file = folder.join(name);
        let made = fs::create_dir_all(file.parent().unwrap_or(folder));
        made.and_then(|()| fs::write(&file, bytes))
            .map_err(Error::with(&file))?;
    }
    Ok((with, check(folder)?))
}
