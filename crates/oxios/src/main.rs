//! `cargo oxios`: an iPhone app from its Cargo package, and a run of it on this machine.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

use oxios_build::{Checked, Package, Settings, check, ipa, manifest, sign};
use oxios_ground::{Ground, Start, folder};
use oxios_sign::keys;

const USAGE: &str = "\
usage: cargo oxios build [--manifest-path FILE] [-p PACKAGE] [--out FOLDER] [--with KEYS] [--debug] [-- CARGO'S OWN ...]
       cargo oxios check FOLDER
       cargo oxios key KEYS
       cargo oxios ipa FOLDER FILE
       cargo oxios run [--manifest-path FILE] [-p PACKAGE] [--debug] [--with KEYS] [--script FILE] [--linux DIR]
                       [-- ARGUMENTS ...]
       cargo oxios wasmshim DIR

build     builds the app and writes its folder, PACKAGE.app. With --with it is signed by the key, the
          certificates and the profile in the folder KEYS; an iPhone starts none that is not.
check     looks an app's folder over that `build` wrote, and, if it is signed, whether each byte is what was signed.
key       makes a private key in the folder KEYS, which it closes to everybody else, and the request for a certificate.
          What Apple gives for it is laid beside them: `docs/signing.md` has the steps.
ipa       writes the app as one file, FILE, and beside it NAME.plist, the manifest by which a phone installs it.
run       builds the app and runs it on the test ground, on this machine. An app with a window needs a script of what
          happens to it, as `examples/counter/day.txt`. What the script wants to see is written as PNG files. It ends
          with the app's own exit code. With --linux the app draws by Vulkan, by the files of an ARM64 Linux in DIR.
wasmshim  builds wasmshim from its checkout in DIR, which `run` needs once.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        ["build", rest @ ..] => match Asked::read(rest) {
            Some(asked) if asked.script.is_none() && asked.linux.is_none() => asked.build(),
            _ => Err(USAGE.to_owned()),
        },
        ["run", rest @ ..] => match Asked::read(rest) {
            Some(asked) if asked.out.is_none() => asked.run(),
            _ => Err(USAGE.to_owned()),
        },
        ["check", folder] => check(Path::new(folder))
            .map(|checked| {
                say(&checked);
                ExitCode::SUCCESS
            })
            .map_err(|e| e.to_string()),
        ["key", keys] => key(Path::new(keys)).map(|()| ExitCode::SUCCESS),
        ["ipa", folder, file] => {
            packed(Path::new(folder), Path::new(file)).map(|()| ExitCode::SUCCESS)
        }
        ["wasmshim", dir] => Ground::new(&target())
            .wasmshim(Path::new(dir))
            .map(|()| ExitCode::SUCCESS)
            .map_err(|e| e.to_string()),
        _ => Err(USAGE.to_owned()),
    };
    done.unwrap_or_else(|why| {
        eprintln!("{why}");
        ExitCode::FAILURE
    })
}

/// What `build` or `run` was asked for.
#[derive(Default)]
struct Asked<'a> {
    manifest: Option<&'a str>,
    package: Option<&'a str>,
    out: Option<&'a str>,
    script: Option<&'a str>,
    linux: Option<&'a str>,
    with: Option<&'a str>,
    debug: bool,
    /// What follows `--`: cargo's for `build`, the app's for `run`.
    rest: &'a [&'a str],
}

impl<'a> Asked<'a> {
    fn read(mut args: &'a [&'a str]) -> Option<Asked<'a>> {
        let mut asked = Asked::default();
        loop {
            let (what, value) = match args {
                [] => return Some(asked),
                ["--", rest @ ..] => {
                    asked.rest = rest;
                    return Some(asked);
                }
                ["--debug", rest @ ..] => {
                    asked.debug = true;
                    args = rest;
                    continue;
                }
                [what, value, rest @ ..] => {
                    args = rest;
                    (*what, *value)
                }
                [_] => return None,
            };
            *match what {
                "--manifest-path" => &mut asked.manifest,
                "-p" | "--package" => &mut asked.package,
                "--out" => &mut asked.out,
                "--script" => &mut asked.script,
                "--linux" => &mut asked.linux,
                "--with" => &mut asked.with,
                _ => return None,
            } = Some(value);
        }
    }

    /// The app's folder, written, and the name of its program.
    fn made(&self, cargo: &[&str]) -> Result<(PathBuf, Checked), String> {
        // What cargo is told of the network and the lock file holds for finding the package too.
        let told = cargo.iter().copied();
        let more = told.filter(|a| matches!(*a, "--offline" | "--locked" | "--frozen"));
        let manifest = Path::new(self.manifest.unwrap_or("Cargo.toml"));
        let package = Package::find(manifest, self.package, &more.collect::<Vec<_>>())
            .map_err(|e| e.to_string())?;
        let profile = if self.debug { "dev" } else { "release" };
        let settings = Settings {
            profile: profile.to_owned(),
            cargo: cargo.iter().map(|&a| a.to_owned()).collect(),
            ..Settings::default()
        };
        let folder = self.out.map_or_else(|| package.folder(), PathBuf::from);
        let made = package.app(&settings, &folder).map_err(|e| e.to_string())?;
        println!("{}", made.built);
        let Some(keys) = self.with else {
            return Ok((made.folder, made.checked));
        };
        let (with, checked) =
            sign(&made.folder, Path::new(keys), SystemTime::now()).map_err(|e| e.to_string())?;
        let profile = &with.profile;
        println!(
            "signed by {}, for {} devices until {}, by the profile {}",
            with.name,
            profile.devices.len(),
            profile.expires,
            profile.name
        );
        Ok((made.folder, checked))
    }

    fn build(&self) -> Result<ExitCode, String> {
        let (folder, checked) = self.made(self.rest)?;
        say(&checked);
        println!("{}", folder.display());
        Ok(ExitCode::SUCCESS)
    }

    fn run(&self) -> Result<ExitCode, String> {
        let (app, checked) = self.made(&[])?;
        let program = &checked.info.executable;
        let mut ground = Ground::new(&target());
        if let Some(linux) = self.linux {
            ground = ground.with_vulkan(Path::new(linux));
        }
        let mut files = folder(&app, "app").map_err(|e| e.to_string())?;
        files.extend(
            self.script
                .map(|script| ("script".to_owned(), script.into())),
        );
        let image = ground.pack(program, &files).map_err(|e| e.to_string())?;
        let start = Start {
            program: &format!("/app/{program}"),
            script: self.script.map(|_| "/script"),
            args: self.rest,
        };
        let ran = ground.run(&image, start).map_err(|e| e.to_string())?;
        print!("{}", ran.output);
        eprint!("{}", ran.errors);
        for picture in &ran.pictures {
            let dir = target().join("pictures").join(program);
            println!(
                "{}",
                picture.save(&dir).map_err(|e| e.to_string())?.display()
            );
        }
        println!(
            "exit code {}, {} instructions; {ran}",
            ran.exit, ran.instructions
        );
        // Linux's are a byte; so is what a shell here sees.
        Ok(ExitCode::from(ran.exit as u8))
    }
}

/// Where what this machine needs for a run is built: in this workspace.
fn target() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2);
    let here = root.unwrap_or(Path::new("")).join("target");
    std::env::var_os("CARGO_TARGET_DIR").map_or(here, PathBuf::from)
}

fn key(folder: &Path) -> Result<(), String> {
    keys::make(folder, "cargo oxios").map_err(|e| e.to_string())?;
    println!(
        "{}: a private key, which stays there, and request.certSigningRequest, of which Apple makes the certificate",
        folder.display()
    );
    Ok(())
}

/// Writes the app in `folder` as one file, and the manifest beside it.
fn packed(folder: &Path, file: &Path) -> Result<(), String> {
    let words = |e: oxios_build::Error| e.to_string();
    let checked = check(folder).map_err(words)?;
    if checked.seal.is_none() {
        println!("not signed: no iPhone takes it as it is");
    }
    for (file, bytes) in [
        (file.to_owned(), ipa(folder).map_err(words)?),
        (
            file.with_extension("plist"),
            manifest(&checked.info).into_bytes(),
        ),
    ] {
        std::fs::write(&file, &bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        println!("{:>10}  {}", bytes.len(), file.display());
    }
    Ok(())
}

/// Prints what an app's folder holds.
fn say(checked: &Checked) {
    for (name, size) in &checked.files {
        println!("{size:>10}  {name}");
    }
    let info = &checked.info;
    println!("{}, for iOS {} and later", info.identifier, info.oldest);
    for (library, count) in &checked.takes {
        println!("takes {count} of {library}");
    }
    if let Some(uuid) = &checked.uuid {
        println!("uuid {uuid}, which names it in a crash report");
    }
    match &checked.seal {
        Some(seal) => println!("signed by team {}, as {}", seal.team, seal.hash),
        None => println!("not signed"),
    }
}
