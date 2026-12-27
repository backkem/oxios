//! What went wrong, in words.

use std::fmt;
use std::path::Path;

/// Why an app was not built, or is not as it should be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub(crate) fn new(why: impl Into<String>) -> Error {
        Error(why.into())
    }

    /// For something that failed with a file.
    pub fn at(path: &Path, why: impl fmt::Display) -> Error {
        Error(format!("{}: {why}", path.display()))
    }

    pub(crate) fn with<E: fmt::Display>(path: &Path) -> impl Fn(E) -> Error {
        move |why| Error::at(path, why)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<oxios_link::Error> for Error {
    fn from(why: oxios_link::Error) -> Error {
        Error(why.to_string())
    }
}
