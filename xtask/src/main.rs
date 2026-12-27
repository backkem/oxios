//! The repository's own errands, `cargo xtask <errand>`:
//!
//! ```text
//! cargo xtask check [WORDS]    everything that is promised here, tried; and that nothing lies here that may not: `files`
//! cargo xtask files [WORDS]    no script, no file of an SDK's, no key, no path of a machine, none of the words in the file WORDS; the
//!                              licences are there, and LINEAGE.md names what is neither Rust, a manifest nor prose
//! cargo xtask imports PROGRAM  each function that a program here takes of the system, and of which library
//! cargo xtask package DIR [WORDS]       this folder as a repository of its own in DIR, looked over as by `files`, with one commit
//! cargo xtask next DIR MESSAGE [WORDS]  this folder's state, looked over, as the next commit of the checkout DIR, with the message in
//!                                       the file MESSAGE
//! ```
//!
//! What the test ground needs is built once by `cargo oxios wasmshim DIR`. Nothing is fetched.

mod check;
mod files;
mod package;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use oxios_build::{Package, Settings};

const USAGE: &str = "usage: cargo xtask check [WORDS] | files [WORDS] | imports PROGRAM | package DIR [WORDS] | next DIR MESSAGE [WORDS]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        ["check"] => check::run(None),
        ["check", words] => check::run(Some(Path::new(words))),
        ["files"] => files::check(&root(), None).map(|said| println!("{said}")),
        ["files", words] => {
            files::check(&root(), Some(Path::new(words))).map(|said| println!("{said}"))
        }
        ["imports", program] => imports(program),
        ["package", dir] => put(dir, None, None),
        ["package", dir, words] => put(dir, None, Some(words)),
        ["next", dir, message] => put(dir, Some(message), None),
        ["next", dir, message, words] => put(dir, Some(message), Some(words)),
        _ => Err(USAGE.to_owned()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("xtask: {why}");
            ExitCode::FAILURE
        }
    }
}

/// This folder as a repository of its own.
fn put(dir: &str, next: Option<&str>, words: Option<&str>) -> Result<(), String> {
    let said = package::run(Path::new(dir), next.map(Path::new), words.map(Path::new))?;
    println!("{said}");
    Ok(())
}

fn imports(name: &str) -> Result<(), String> {
    let built = package(name)?.build(&settings()).map_err(words)?;
    for import in &built.program.imports {
        println!("{} {}", import.library, import.name);
    }
    println!("{name}: {} imports", built.program.imports.len());
    Ok(())
}

/// A package of this workspace.
fn package(name: &str) -> Result<Package, String> {
    let more = ["--offline", "--locked"];
    Package::find(&root().join("Cargo.toml"), Some(name), &more).map_err(words)
}

/// How everything here is built, unless something else is asked for.
fn settings() -> Settings {
    Settings {
        cargo: ["--offline", "--locked", "--quiet"]
            .map(str::to_owned)
            .into(),
        ..Settings::default()
    }
}

/// The repository's root.
fn root() -> PathBuf {
    let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
    xtask.parent().unwrap_or(xtask).to_path_buf()
}

/// Where everything built goes.
fn target() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), PathBuf::from)
}

fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// An error of a crate's here, in its words.
fn words(why: impl std::error::Error) -> String {
    why.to_string()
}
