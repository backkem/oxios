//! What went wrong, in words.

use std::fmt;
use std::path::Path;

/// Why there was no run. What a program does wrong is no such error: it is in [`Ran`](crate::Ran).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub(crate) fn new(why: impl Into<String>) -> Error {
        Error(why.into())
    }

    pub(crate) fn at(path: &Path, why: impl fmt::Display) -> Error {
        Error(format!("{}: {why}", path.display()))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, Error> {
    std::fs::read(path).map_err(|e| Error::at(path, e))
}

/// Writes a file and the directories it is in.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let dir = path.parent().unwrap_or(path);
    let done = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(path, bytes));
    done.map_err(|e| Error::at(path, e))
}
