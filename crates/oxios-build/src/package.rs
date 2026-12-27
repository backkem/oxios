//! A program's package, and the way from it to an app's folder.

use std::fs;
use std::path::{Path, PathBuf};

use oxios_link::Library;
use serde_json::Value;

use crate::check::{Checked, check};
use crate::error::Error;
use crate::info::Info;
use crate::program::{Alias, Built, Settings, TARGET, cargo};

/// The Cargo package of an app, or of any other program for the iPhone, as cargo tells of it.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Package {
    /// The package's name.
    pub name: String,
    /// The name of its program.
    pub program: String,
    /// The directory it is in.
    pub dir: PathBuf,
    pub(crate) manifest_path: PathBuf,
    pub(crate) target: PathBuf,
    pub(crate) aliases: Vec<Alias>,
    info: PathBuf,
    resources: Option<PathBuf>,
    libraries: Option<PathBuf>,
}

/// An app's folder that was written and checked.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Made {
    /// The folder.
    pub folder: PathBuf,
    /// Its program, as it was built.
    pub built: Built,
    /// What the folder was found to hold.
    pub checked: Checked,
}

impl Package {
    /// The package that has the `Cargo.toml` at `manifest_path`, or, if that is a workspace's, the one of it named
    /// `package`. `more` is what cargo is to be told besides (`--offline`).
    ///
    /// # Errors
    /// Cargo does not find it, or it has no program.
    pub fn find(
        manifest_path: &Path,
        package: Option<&str>,
        more: &[&str],
    ) -> Result<Package, Error> {
        let mut cargo = cargo();
        cargo.args(["metadata", "--format-version", "1"]);
        cargo.args(["--filter-platform", TARGET]);
        cargo.arg("--manifest-path").arg(manifest_path).args(more);
        let said = cargo.output();
        let said = said.map_err(|e| Error::new(format!("cargo does not start: {e}")))?;
        if !said.status.success() {
            let why = String::from_utf8_lossy(&said.stderr);
            return Err(Error::new(why.trim().to_owned()));
        }
        let said: Value = serde_json::from_slice(&said.stdout)
            .map_err(|e| Error::new(format!("what cargo says of the package: {e}")))?;
        Package::of(&said, manifest_path, package).ok_or_else(|| {
            let which = package.map_or("a package".into(), |p| format!("the package {p}"));
            Error::at(manifest_path, format!("not of {which} with a program"))
        })
    }

    fn of(said: &Value, manifest_path: &Path, package: Option<&str>) -> Option<Package> {
        let path = |of: &Value, name: &str| Some(PathBuf::from(of.get(name)?.as_str()?));
        let packages = said.get("packages")?.as_array()?;
        let local = |p: &Value| p.get("source").is_none_or(Value::is_null);
        let wanted = fs::canonicalize(manifest_path).ok()?;
        let own = packages.iter().find(|p| match package {
            Some(name) => p.get("name").and_then(Value::as_str) == Some(name) && local(p),
            None => path(p, "manifest_path")
                .and_then(|p| fs::canonicalize(p).ok())
                .is_some_and(|p| p == wanted),
        })?;
        let manifest_path = path(own, "manifest_path")?;
        let dir = manifest_path.parent()?.to_owned();
        let targets = own.get("targets")?.as_array()?;
        let program = targets.iter().find(|t| {
            let kinds = t.get("kind").and_then(Value::as_array);
            kinds.is_some_and(|k| k.iter().any(|k| k == "bin"))
        })?;

        // Where it is built from: the workspace and what is outside it; the packages cargo fetched; the directory it is
        // built in. rustc takes the last that fits, so the widest are first.
        let target = path(said, "target_directory")?;
        let workspace = path(said, "workspace_root")?;
        let mut aliases = vec![(workspace.clone(), "/app".to_owned())];
        for package in packages.iter().filter(|p| local(p)) {
            let at = path(package, "manifest_path")?.parent()?.to_owned();
            if !at.starts_with(&workspace) {
                aliases.push((at, format!("/{}", package.get("name")?.as_str()?)));
            }
        }
        aliases.sort_by_key(|(path, _)| path.components().count());
        let home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
        let home = home.or_else(|| Some(std::env::home_dir()?.join(".cargo")))?;
        aliases.push((home, "/cargo".to_owned()));
        aliases.push((target.clone(), "/target".to_owned()));

        let says = |name: &str| own.pointer("/metadata/oxios")?.get(name)?.as_str();
        // One that is not named is taken if it is there; one that is named must be.
        let directory = |name: &str| match says(name) {
            Some(named) => Some(dir.join(named)),
            None => Some(dir.join(name)).filter(|dir| dir.is_dir()),
        };
        Some(Package {
            name: own.get("name")?.as_str()?.to_owned(),
            program: program.get("name")?.as_str()?.to_owned(),
            info: dir.join(says("info").unwrap_or("Info.plist")),
            resources: directory("resources"),
            libraries: directory("libraries"),
            dir,
            manifest_path,
            target,
            aliases,
        })
    }

    /// What it may take of Apple's libraries: the lists of `oxios-link`, and its own if it has any.
    ///
    /// # Errors
    /// One of its own is no list.
    pub fn libraries(&self) -> Result<Vec<Library>, Error> {
        Ok(match &self.libraries {
            Some(dir) => Library::all_with(&[dir])?,
            None => Library::all()?,
        })
    }

    /// Where its app goes, if nothing else is asked for: in cargo's target directory.
    pub fn folder(&self) -> PathBuf {
        self.target.join("oxios").join(format!("{}.app", self.name))
    }

    /// Builds the app, writes its folder to `folder` and checks what came out. A folder that is there already is written
    /// over only if it is the same app's.
    ///
    /// # Errors
    /// Whatever is wrong with the app, in words.
    pub fn app(&self, settings: &Settings, folder: &Path) -> Result<Made, Error> {
        let text = fs::read_to_string(&self.info).map_err(Error::with(&self.info))?;
        let info = Info::read(&text).map_err(Error::with(&self.info))?;
        if info.executable != self.program {
            let why = format!(
                "`CFBundleExecutable` is `{}`, and the package's program is `{}`",
                info.executable, self.program
            );
            return Err(Error::at(&self.info, why));
        }
        let mut files = vec![("Info.plist".to_owned(), text.into_bytes())];
        if let Some(resources) = &self.resources {
            files.extend(files_below(resources)?);
        }
        let mut names: Vec<String> = files.iter().map(|(n, _)| n.to_lowercase()).collect();
        names.push(self.program.to_lowercase());
        names.sort();
        // A phone tells a capital from a small letter, and the machines an app is built on may not.
        if let Some(pair) = names.windows(2).find(|pair| pair[0] == pair[1]) {
            let why = format!("two files of the app are called {}", pair[0]);
            return Err(Error::new(why));
        }

        let built = self.build(&Settings {
            oldest: info.oldest.clone(),
            ..settings.clone()
        })?;
        let program = fs::read(&built.file).map_err(Error::with(&built.file))?;
        files.push((self.program.clone(), program));

        clear(folder, &info)?;
        for (name, bytes) in &files {
            let file = folder.join(name);
            let made = fs::create_dir_all(file.parent().unwrap_or(folder));
            made.and_then(|()| fs::write(&file, bytes))
                .map_err(Error::with(&file))?;
        }
        let checked = check(folder)?;
        Ok(Made {
            folder: folder.to_owned(),
            built,
            checked,
        })
    }
}

/// Takes the app `info` away from `folder`, so that nothing of the one before stays; or refuses if it is another's.
fn clear(folder: &Path, info: &Info) -> Result<(), Error> {
    if !folder.exists() {
        return Ok(());
    }
    let before = fs::read_to_string(folder.join("Info.plist")).ok();
    let before = before.and_then(|text| Info::read(&text).ok());
    if before.is_none_or(|before| before.identifier != info.identifier) {
        let why = format!("is there, and is not the app {}", info.identifier);
        return Err(Error::at(folder, why));
    }
    fs::remove_dir_all(folder).map_err(Error::with(folder))
}

/// The files below `dir` by their names from there, with `/`, in the order of these; without what a system hides.
pub(crate) fn files_below(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let mut all = Vec::new();
    for entry in fs::read_dir(dir).map_err(Error::with(dir))? {
        let entry = entry.map_err(Error::with(dir))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            let inner = files_below(&path)?.into_iter();
            all.extend(inner.map(|(inner, bytes)| (format!("{name}/{inner}"), bytes)));
        } else {
            all.push((name, fs::read(&path).map_err(Error::with(&path))?));
        }
    }
    all.sort();
    Ok(all)
}
