//! A program for the iPhone: cargo, told how to link one with nothing of Apple's here.

use std::fmt;
use std::fs;
use std::io::{BufRead as _, BufReader, IsTerminal as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use oxios_link::{Library, stubs};
use oxios_macho::Program;
use serde_json::Value;

use crate::error::Error;
use crate::package::Package;

/// What a program is built for: a 64-bit ARM phone.
pub(crate) const TARGET: &str = "aarch64-apple-ios";

/// A directory that a build names by another name, so that no program tells where it was built.
pub(crate) type Alias = (PathBuf, String);

/// How to build a program.
#[derive(Clone, Debug)]
pub struct Settings {
    /// Cargo's profile: `release`, unless something else is asked for.
    pub profile: String,
    /// More for cargo: `--features`, `--locked`.
    pub cargo: Vec<String>,
    /// The oldest iOS it is for. An app's is what its `Info.plist` says.
    pub oldest: String,
    /// What it may take of Apple's libraries, in place of [`Package::libraries`].
    pub libraries: Option<Vec<Library>>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            profile: "release".to_owned(),
            cargo: Vec::new(),
            oldest: "17.0".to_owned(),
            libraries: None,
        }
    }
}

/// A program that was built.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Built {
    /// The file.
    pub file: PathBuf,
    /// What it says of itself.
    pub program: Program,
    /// The seconds it took.
    pub took: f64,
}

impl fmt::Display for Built {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "built in {:.2} s", self.took)
    }
}

impl Package {
    /// Builds its program, and nothing around it.
    ///
    /// # Errors
    /// Cargo or the linker says no, the file is none that `oxios-macho` can read, or it names a directory of this machine.
    pub fn build(&self, settings: &Settings) -> Result<Built, Error> {
        let since = Instant::now();
        installed()?;
        for name in ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"] {
            if std::env::var_os(name).is_some_and(|v| !v.is_empty()) {
                let why = format!(
                    "{name} is set, and would take the place of what is told here: unset it"
                );
                return Err(Error::new(why));
            }
        }
        let libraries = match &settings.libraries {
            Some(libraries) => libraries.clone(),
            None => self.libraries()?,
        };
        let stubs = stubs(&libraries, &self.target.join("oxios").join("stubs"))?;
        let file = self.cargo(settings, &stubs)?;
        let bytes = fs::read(&file).map_err(Error::with(&file))?;
        let program = Program::read(&bytes).map_err(Error::with(&file))?;
        let homes = std::env::home_dir().map(|home| (home, String::new()));
        let mut aliases = self.aliases.clone();
        aliases.extend(homes);
        if let Some(path) = told(&bytes, &aliases) {
            let why = format!("names a directory of this machine, {}", path.display());
            return Err(Error::at(&file, why));
        }
        Ok(Built {
            file,
            program,
            took: since.elapsed().as_secs_f64(),
        })
    }

    /// Runs cargo; the program's file.
    fn cargo(&self, settings: &Settings, stubs: &Path) -> Result<PathBuf, Error> {
        let aliases = self.aliases.iter();
        let flags =
            aliases.map(|(path, to)| format!("--remap-path-prefix={}={to}", path.display()));
        // JSON's strings and lists are TOML's too.
        let flags = Value::from(flags.collect::<Vec<_>>());
        // What rustc says comes through here, to be passed on and read.
        let form = match std::io::stderr().is_terminal() {
            true => "json-diagnostic-rendered-ansi",
            false => "json",
        };
        let mut cargo = cargo();
        cargo
            .args(["rustc", "--target", TARGET, "--message-format", form])
            .args(["--bin", &self.program, "--profile", &settings.profile])
            .arg("--manifest-path")
            .arg(&self.manifest_path)
            .args(["--config", &format!("target.{TARGET}.linker=\"rust-lld\"")])
            .args(["--config", &format!("target.{TARGET}.rustflags={flags}")])
            .args(&settings.cargo);
        // Rust's own linker, told to be Apple's. rustc looks for an SDK and takes the stubs' directory for it; it is named a
        // second time so that cargo links again when a list has changed.
        cargo
            .env("SDKROOT", stubs)
            .env("IPHONEOS_DEPLOYMENT_TARGET", &settings.oldest)
            .args(["--", "-Clinker-flavor=ld64.lld"])
            // Every name it lacks, and not the first twenty.
            .arg("-Clink-arg=--error-limit=0")
            // No word for a debugger of the files it was linked from: they are named by their whole paths, and though rustc
            // takes them out again, the program's number would still be of them.
            .arg("-Clink-arg=-S")
            .arg(format!("-Lnative={}", stubs.join("usr/lib").display()));

        let cannot = |e| Error::new(format!("cargo does not start: {e}"));
        let mut cargo = cargo.stdout(Stdio::piped()).spawn().map_err(cannot)?;
        let (mut wrong, mut built) = (String::new(), None);
        let said = cargo.stdout.take().map(BufReader::new);
        for line in said.into_iter().flat_map(BufReader::lines) {
            let Ok(said) = serde_json::from_str::<Value>(&line.map_err(cannot)?) else {
                continue;
            };
            if let Some(words) = said.pointer("/message/rendered").and_then(Value::as_str) {
                wrong.push_str(words);
            }
            let name = said.pointer("/target/name").and_then(Value::as_str);
            if let Some(file) = said.get("executable").and_then(Value::as_str)
                && name == Some(&self.program)
            {
                built = Some(PathBuf::from(file));
            }
        }
        if !cargo.wait().map_err(cannot)?.success() {
            let unknown = unknown(&wrong);
            if unknown.is_empty() {
                eprint!("{wrong}");
                return Err(Error::new(
                    "the program was not built; cargo says why above",
                ));
            }
            return Err(Error::new(format!(
                "on no list of what an iPhone's libraries have, so the program was not linked: {}",
                unknown.join(", ")
            )));
        }
        eprint!("{wrong}");
        built.ok_or_else(|| Error::new(format!("cargo built no {}", self.program)))
    }
}

/// Whether rustc has its own libraries for the iPhone.
fn installed() -> Result<(), Error> {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut rustc = Command::new(rustc);
    let said = rustc.args(["--print", "target-libdir", "--target", TARGET]);
    // Without an answer, cargo says what is wrong.
    let dir = said
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok());
    match dir.map(|dir| PathBuf::from(dir.trim())) {
        Some(dir) if !dir.as_os_str().is_empty() && !dir.is_dir() => Err(Error::new(format!(
            "Rust's libraries for the iPhone are not installed: `rustup target add {TARGET}`"
        ))),
        _ => Ok(()),
    }
}

/// The cargo that runs this, or the one on the path.
pub(crate) fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

/// The symbols that the linker says are in no library, each once.
fn unknown(words: &str) -> Vec<String> {
    let after = words.split("undefined symbol: ").skip(1);
    let names = after.filter_map(|rest| {
        rest.split(|c: char| c.is_whitespace() || c == '\u{1b}')
            .next()
    });
    let mut names: Vec<String> = names.map(str::to_owned).collect();
    names.sort();
    names.dedup();
    names
}

/// Which of `aliases` is still in `bytes`, by its path with either slash.
fn told<'a>(bytes: &[u8], aliases: &'a [Alias]) -> Option<&'a Path> {
    let mut paths = aliases.iter().map(|(path, _)| path.as_path());
    paths.find(|path| {
        let text = path.to_string_lossy();
        let forms = [text.replace('\\', "/"), text.replace('/', "\\")];
        forms.iter().any(|form| {
            let form = form.as_bytes();
            !form.is_empty() && bytes.windows(form.len()).any(|at| at == form)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{told, unknown};

    /// The linker's words as `rust-lld` 22 has them.
    #[test]
    fn a_function_on_no_list_is_named_once() {
        let words = "rust-lld: error: undefined symbol: _getppid\n>>> referenced by x\n\nrust-lld: error: undefined symbol: \
                     _abs\u{1b}[0m\n>>> referenced by y\nrust-lld: error: undefined symbol: _getppid\n";
        assert_eq!(unknown(words), ["_abs", "_getppid"]);
        assert!(unknown("error: mismatched types").is_empty());
    }

    #[test]
    fn a_path_is_found_with_either_slash() {
        let aliases = [("/some/where".into(), "/app".to_owned())];
        for text in ["../some/where/x..", "..\\some\\where\\x.."] {
            assert_eq!(told(text.as_bytes(), &aliases), Some(&*aliases[0].0));
        }
        assert_eq!(told(b"/app/x", &aliases), None);
    }
}
