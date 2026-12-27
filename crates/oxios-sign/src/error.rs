//! What went wrong, in words.

use std::fmt;

/// Why an app was not signed, or its signature does not hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub(crate) fn new(why: impl Into<String>) -> Error {
        Error(why.into())
    }

    /// For something that failed with what is called `name`.
    pub(crate) fn with<E: fmt::Display>(name: impl fmt::Display) -> impl Fn(E) -> Error {
        move |why| Error(format!("{name}: {why}"))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// `Err` of a sentence.
pub(crate) fn bad<T>(why: impl Into<String>) -> Result<T, Error> {
    Err(Error::new(why))
}
