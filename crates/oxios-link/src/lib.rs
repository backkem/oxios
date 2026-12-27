//! What a program for the iPhone is linked against, in place of Apple's SDK.
//!
//! A linker must know what a library calls itself and which symbols it has, and nothing else. That is written down by hand
//! in this crate's `libraries`, a file for each: only what a program here has been found to take ([`Library::all`]). From it
//! a *stub* is made, a text that LLVM's linker reads in the library's place (`.tbd`, version 4): [`stubs`].
//!
//! A list looks like this. Lines that begin with `#` say where the group below them was read about.
//!
//! ```
//! let list = "\
//! ## The crate `libc`, 0.2.192.
//! library /usr/lib/libSystem.B.dylib
//! also c m
//! _malloc
//! ";
//! let library = oxios_link::Library::parse("System", list)?;
//! assert_eq!(library.install, "/usr/lib/libSystem.B.dylib");
//! assert_eq!(library.symbols, ["_malloc"]);
//! # Ok::<(), oxios_link::Error>(())
//! ```

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// The lists here, by the name a linker asks for.
const LISTS: [(&str, &str); 9] = [
    (
        "CoreFoundation",
        include_str!("../libraries/CoreFoundation.txt"),
    ),
    (
        "CoreGraphics",
        include_str!("../libraries/CoreGraphics.txt"),
    ),
    ("CoreText", include_str!("../libraries/CoreText.txt")),
    ("Foundation", include_str!("../libraries/Foundation.txt")),
    ("QuartzCore", include_str!("../libraries/QuartzCore.txt")),
    ("System", include_str!("../libraries/libSystem.txt")),
    ("UIKit", include_str!("../libraries/UIKit.txt")),
    ("iconv", include_str!("../libraries/libiconv.txt")),
    ("objc", include_str!("../libraries/libobjc.txt")),
];

/// Why a list is none, or its stub was not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl Error {
    fn at(path: &Path, why: impl fmt::Display) -> Error {
        Error(format!("{}: {why}", path.display()))
    }
}

/// A library and what may be taken from it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Library {
    /// What a linker is asked for, `System` for `-lSystem` or `UIKit` for `-framework UIKit`; and the other names it goes
    /// by.
    pub names: Vec<String>,
    /// The name it has on the phone.
    pub install: String,
    /// Its symbols, as the file format spells them: with a `_` before C's name.
    pub symbols: Vec<String>,
}

impl Library {
    /// The libraries of this crate's lists.
    ///
    /// # Errors
    /// A list is none; a test holds that each is.
    pub fn all() -> Result<Vec<Library>, Error> {
        let list = |(name, text): &(&str, &str)| {
            Library::parse(name, text).map_err(|e| Error(format!("{name}: {e}")))
        };
        LISTS.iter().map(list).collect()
    }

    /// Those, and what the lists in the directories `dirs` have besides, of the same libraries or of others.
    ///
    /// # Errors
    /// One of them is no list, or has what is in a list already.
    pub fn all_with(dirs: &[impl AsRef<Path>]) -> Result<Vec<Library>, Error> {
        let mut all = Library::all()?;
        for dir in dirs.iter().map(AsRef::as_ref) {
            for more in Library::of(dir)? {
                let Some(known) = all.iter_mut().find(|known| known.install == more.install) else {
                    all.push(more);
                    continue;
                };
                if let Some(twice) = more.symbols.iter().find(|s| known.symbols.contains(s)) {
                    return Err(Error::at(
                        dir,
                        format!("{twice} is on another list already"),
                    ));
                }
                known.symbols.extend(more.symbols);
            }
        }
        Ok(all)
    }

    /// The lists in the directory `dir`, `UIKit.txt` for a framework and `libobjc.txt` for any other library.
    ///
    /// # Errors
    /// One of them is no list.
    pub fn of(dir: &Path) -> Result<Vec<Library>, Error> {
        let entries = fs::read_dir(dir).map_err(|e| Error::at(dir, e))?;
        let mut files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        files.sort();
        let library = |file: &PathBuf| {
            let text = fs::read_to_string(file).map_err(|e| Error::at(file, e))?;
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            let name = name.strip_prefix("lib").unwrap_or(&name);
            Library::parse(name, &text).map_err(|e| Error::at(file, e))
        };
        files.iter().map(library).collect()
    }

    /// Reads the list `text` of the library that a linker is asked for by `name`.
    ///
    /// # Errors
    /// A line is none of a list's, a symbol is there twice, or it does not say what the library is called.
    pub fn parse(name: &str, text: &str) -> Result<Library, Error> {
        let mut all = Library {
            names: vec![name.to_owned()],
            install: String::new(),
            symbols: Vec::new(),
        };
        for line in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            match line.split(' ').collect::<Vec<_>>().as_slice() {
                ["library", install] => all.install = (*install).to_owned(),
                ["also", names @ ..] => all.names.extend(names.iter().map(|n| (*n).to_owned())),
                [symbol] if all.symbols.iter().any(|s| s == symbol) => {
                    return Err(Error(format!("{symbol} is there twice")));
                }
                [symbol] if symbol.starts_with('_') => all.symbols.push((*symbol).to_owned()),
                _ => return Err(Error(format!("`{line}` is no line of a list"))),
            }
        }
        if all.install.is_empty() {
            return Err(Error("it does not say `library`".to_owned()));
        }
        Ok(all)
    }

    /// Where a linker looks for its stub: a framework's beside where the framework is on the phone, any other library's
    /// by each of its names.
    fn files(&self) -> Vec<String> {
        if self.install.contains(".framework/") {
            return vec![format!("{}.tbd", self.install.trim_start_matches('/'))];
        }
        let names = self.names.iter();
        names.map(|name| format!("usr/lib/lib{name}.tbd")).collect()
    }

    fn stub(&self) -> String {
        format!(
            "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-ios ]\ninstall-name: '{}'\nexports:\n  - targets: [ arm64-ios ]\n    symbols: [ {} ]\n...\n",
            self.install,
            self.symbols.join(", ")
        )
    }
}

/// Writes the stubs below `dir` and gives the directory they are in: what a linker takes for the phone's own files.
///
/// Its name is of what is in it, so that a program is linked again when a list has changed.
///
/// # Errors
/// A file cannot be written.
pub fn stubs(libraries: &[Library], dir: &Path) -> Result<PathBuf, Error> {
    let all: Vec<String> = libraries.iter().map(Library::stub).collect();
    let dir = dir.join(format!("{:016x}", hash(&all.concat())));
    for (library, stub) in libraries.iter().zip(&all) {
        for file in library.files() {
            let file = dir.join(file);
            let made = fs::create_dir_all(file.parent().unwrap_or(&dir));
            made.and_then(|()| fs::write(&file, stub))
                .map_err(|e| Error::at(&file, e))?;
        }
    }
    Ok(dir)
}

/// FNV-1a, 64 bits.
fn hash(text: &str) -> u64 {
    let step = |hash: u64, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    text.bytes().fold(0xcbf2_9ce4_8422_2325, step)
}

#[cfg(test)]
mod tests {
    use super::Library;

    #[test]
    fn the_lists_here_are_lists() {
        let all = Library::all().unwrap();
        assert!(all.iter().any(|l| l.names.contains(&"c".to_owned())));
    }

    #[test]
    fn a_list_is_read() {
        let text = "# Words.\nlibrary /usr/lib/libX.dylib\nalso y\n\n_a\n__b\n";
        let library = Library::parse("X", text).unwrap();
        assert_eq!(library.names, ["X", "y"]);
        assert_eq!(library.symbols, ["_a", "__b"]);
        let stub = library.stub();
        assert!(stub.contains("install-name: '/usr/lib/libX.dylib'"));
        assert!(stub.contains("symbols: [ _a, __b ]"));
    }

    #[test]
    fn a_framework_lies_where_the_phone_has_it() {
        let text = "library /System/Library/Frameworks/X.framework/X\n_a\n";
        let library = Library::parse("X", text).unwrap();
        let file = "System/Library/Frameworks/X.framework/X.tbd";
        assert_eq!(library.files(), [file]);
    }

    #[test]
    fn what_is_no_list_is_refused() {
        for text in [
            "_a\n",
            "library /x\n_a\n_a\n",
            "library /x\nmalloc\n",
            "library /x\n_a _b\n",
        ] {
            assert!(Library::parse("X", text).is_err(), "{text}");
        }
    }
}
