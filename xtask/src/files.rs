//! What may not be in this repository: a script of any language, a file as Apple's SDK has them, a key, and anything that is private
//! to whoever works on it. And what may not be missing: the licences, and a word in `LINEAGE.md` of every file that is
//! neither Rust, a manifest nor prose.
//!
//! Every file is looked at. A script is known by its ending, its name or its first line. Of what is private, paths of a
//! machine are known by their form. Names cannot be, and a list of them here would tell them, so they come from a
//! file outside, a word a line.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Endings and names of files that are run by something else than Rust.
const SCRIPTS: [&str; 26] = [
    ".awk", ".bash", ".bat", ".cmd", ".fish", ".gradle", ".groovy", ".java", ".js", ".kt", ".kts",
    ".lua", ".mjs", ".mk", ".nu", ".php", ".pl", ".ps1", ".psm1", ".py", ".rb", ".sh", ".ts",
    ".zsh", "justfile", "makefile",
];

/// The directories at a machine's root that hold what is somebody's.
const PLACES: [&str; 5] = ["home", "users", "mnt", "root", "wsl.localhost"];

/// What `LINEAGE.md` calls its table of the files that are neither Rust, a manifest nor prose.
const TABLE: &str = "## Every other file";

/// The endings of what an SDK is made of. Our own stubs are written where everything built goes.
const APPLES: [&str; 6] = [
    ".tbd",
    ".dylib",
    ".h",
    ".modulemap",
    ".swiftinterface",
    ".a",
];

/// The endings of a key, of a certificate, of what goes with them, and of an app made for certain phones.
const KEYS: [&str; 11] = [
    ".cer",
    ".certsigningrequest",
    ".crt",
    ".der",
    ".ipa",
    ".key",
    ".mobileprovision",
    ".p12",
    ".p8",
    ".pem",
    ".pfx",
];

/// Where such files may lie, which are the tests' and open nothing, and the team they name.
const MADE_UP: &str = "crates/oxios-sign/made-up/";
const NOBODY: &str = "NOBODY0000";

/// Looks at every file below `root`; `words`, if given, names the file of private ones.
pub fn check(root: &Path, words: Option<&Path>) -> Result<String, String> {
    let words = private(words)?;
    let mut files = Vec::new();
    list(root, &mut files)?;
    files.sort();
    let (mut found, mut names) = (Vec::new(), Vec::new());
    for path in &files {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.strip_prefix(root).unwrap_or(path);
        let name = name.to_string_lossy().replace('\\', "/");
        found.extend(wrong(&name, &bytes, &words));
        names.push(name);
    }
    found.extend(unnamed(&crate::text(&root.join("LINEAGE.md"))?, &names));
    for path in files.iter().filter(|path| path.ends_with("Cargo.toml")) {
        let there = |text: &str| path.with_file_name(text).is_file();
        if let Some(what) = unlicensed(&crate::text(path)?, there) {
            found.push(format!("{}: {what}", path.display()));
        }
    }
    match found.as_slice() {
        [] => Ok(format!(
            "{} files: no script, no file of an SDK, no key but the made-up one, no identifier of a phone or a team, no path of a machine, none of {} private words, every licence there, every other file in LINEAGE.md",
            files.len(),
            words.len()
        )),
        _ => Err(found.join("\n")),
    }
}

/// Looks at a commit's message as at a file.
pub fn message(text: &str, words: Option<&Path>) -> Result<(), String> {
    match wrong("the message", text.as_bytes(), &private(words)?).as_slice() {
        [] => Ok(()),
        found => Err(found.join("\n")),
    }
}

/// The words of the file of private ones.
fn private(words: Option<&Path>) -> Result<Vec<String>, String> {
    let words = words.map(crate::text).transpose()?.unwrap_or_default();
    let words = words.lines().map(|word| word.trim().to_lowercase());
    Ok(words
        .filter(|word| !word.is_empty() && !word.starts_with('#'))
        .collect())
}

/// What a manifest does not say of its licence, or which text of it is not `there` beside the workspace's.
fn unlicensed(manifest: &str, there: impl Fn(&str) -> bool) -> Option<String> {
    if !manifest.lines().any(|line| line.starts_with("license")) {
        return Some("no licence".to_owned());
    }
    let mut texts = ["LICENSE-MIT", "LICENSE-APACHE"].into_iter();
    let whole = manifest.contains("[workspace.package]");
    let missing = texts.find(|text| whole && !there(text));
    missing.map(|text| format!("no {text} beside it"))
}

/// Which of the files `names` the table of `lineage` is without, and which it names that are not there.
fn unnamed(lineage: &str, names: &[String]) -> Vec<String> {
    let table = lineage.lines().skip_while(|line| *line != TABLE).skip(1);
    let table = table.take_while(|line| !line.starts_with("## "));
    let told: BTreeSet<&str> = table
        .filter_map(|line| line.strip_prefix("| `")?.split('`').next())
        .collect();
    let there = names.iter().map(String::as_str);
    let there: BTreeSet<&str> = there.filter(|name| !known(name)).collect();
    let new = there.difference(&told);
    let new = new.map(|name| format!("{name}: LINEAGE.md does not say where it is from"));
    let gone = told.difference(&there);
    let gone = gone.map(|name| format!("LINEAGE.md: {name} is not here"));
    new.chain(gone).collect()
}

/// Whether a file is Rust, a manifest or prose.
fn known(name: &str) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name);
    file == "Cargo.toml" || file.ends_with(".rs") || file.ends_with(".md")
}

/// Every file below `dir` but what git and cargo keep there.
fn list(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let bad = |e| format!("{}: {e}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(bad)? {
        let entry = entry.map_err(bad)?;
        let name = entry.file_name();
        if name == ".git" || name == "target" {
            continue;
        }
        match entry.file_type().map_err(bad)?.is_dir() {
            true => list(&entry.path(), files)?,
            false => files.push(entry.path()),
        }
    }
    Ok(())
}

/// What is wrong with one file.
fn wrong(name: &str, bytes: &[u8], words: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    let lower = name.to_lowercase();
    let file = lower.rsplit('/').next().unwrap_or(&lower);
    // `#![` begins a Rust file.
    let run = bytes.starts_with(b"#!") && !bytes.starts_with(b"#![");
    if run
        || SCRIPTS.iter().any(|s| {
            if s.starts_with('.') {
                file.ends_with(s)
            } else {
                file == *s
            }
        })
    {
        found.push(format!("{name}: a script"));
    }
    let made_up = name.starts_with(MADE_UP);
    if !made_up && KEYS.iter().any(|end| file.ends_with(end)) {
        found.push(format!(
            "{name}: a key, a certificate, or what goes with them"
        ));
    }
    if APPLES.iter().any(|end| file.ends_with(end)) {
        found.push(format!("{name}: a file as an SDK has them"));
    }
    if let Some(word) = words.iter().find(|word| lower.contains(word.as_str())) {
        found.push(format!("{name}: its name has a private word, {word}"));
    }
    let text = String::from_utf8_lossy(bytes);
    for (at, line) in text.lines().enumerate() {
        let at = at + 1;
        if let Some(what) = of_somebody(line) {
            found.push(format!("{name}:{at}: {what}"));
        }
        let line = line.to_lowercase();
        if !made_up && line.contains(concat!("private key", "-----")) {
            found.push(format!("{name}:{at}: a private key"));
        }
        if let Some(word) = words.iter().find(|word| line.contains(word.as_str())) {
            found.push(format!("{name}:{at}: a private word, {word}"));
        }
        if PLACES
            .iter()
            .any(|place| line.contains(&format!("/{place}/")))
            || on_a_drive(&line)
        {
            found.push(format!("{name}:{at}: a path of a machine"));
        }
    }
    found
}

/// What a line has that Apple gives to one person: the identifier of a phone, eight digits and sixteen or forty at once, or
/// that of a team, ten letters and digits. A commit has forty too, and `rev` before it.
fn of_somebody(line: &str) -> Option<&'static str> {
    let hex = |part: &str, long| part.len() == long && part.bytes().all(|b| b.is_ascii_hexdigit());
    let mut words = line.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_'));
    let phone = words.clone().any(|word| {
        let new = word.split_once('-');
        let new = new.is_some_and(|(one, other)| hex(one, 8) && hex(other, 16));
        let old = hex(word, 40) && !line.contains("rev");
        (new || old) && word.bytes().any(|b| !matches!(b, b'0' | b'-'))
    });
    if phone {
        return Some("the identifier of a phone");
    }
    let team = words.any(|word| {
        let known = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit();
        let (letter, digit) = (|b: u8| b.is_ascii_uppercase(), |b: u8| b.is_ascii_digit());
        word.len() == 10
            && word.bytes().all(known)
            && word.bytes().any(letter)
            && word.bytes().any(digit)
            && word != NOBODY
    });
    team.then_some("the identifier of a team")
}

/// Whether a line has a path on a drive of Windows's: a letter alone, a colon and one slash.
fn on_a_drive(line: &str) -> bool {
    let bytes = line.as_bytes();
    (0..bytes.len()).any(|at| {
        let before = at.checked_sub(1).and_then(|i| bytes.get(i));
        let (letter, colon) = (bytes.get(at), bytes.get(at + 1));
        let (slash, after) = (bytes.get(at + 2), bytes.get(at + 3));
        letter.is_some_and(u8::is_ascii_lowercase)
            && colon == Some(&b':')
            && matches!(slash, Some(b'/' | b'\\'))
            && after.is_some_and(u8::is_ascii_alphanumeric)
            && !before.is_some_and(u8::is_ascii_alphanumeric)
    })
}

#[cfg(test)]
mod tests {
    use super::{TABLE, check, unlicensed, unnamed, wrong};

    fn count(name: &str, text: &str) -> usize {
        wrong(name, text.as_bytes(), &["secretname".to_owned()]).len()
    }

    #[test]
    fn a_script_is_found_by_its_ending_its_name_and_its_first_line() {
        for name in [
            "a/b.sh",
            "a.PY",
            "tools/x.ps1",
            "Makefile",
            "a/build.gradle",
        ] {
            assert_eq!(count(name, ""), 1, "{name}");
        }
        assert_eq!(count("tool", "#!/bin/sh\n"), 1);
        assert_eq!(count("src/lib.rs", "#![no_std]\n"), 0);
        assert_eq!(count("src/make.rs", "fn main() {}\n"), 0);
    }

    #[test]
    fn a_file_of_an_sdk_is_found_by_its_ending() {
        for name in ["usr/lib/libobjc.tbd", "UIKit.h"] {
            assert_eq!(count(name, ""), 1, "{name}");
        }
    }

    // Put together here, for this file is looked at too.
    #[test]
    fn what_is_private_is_found() {
        assert_eq!(count("a.rs", "// as SecretName does\n"), 1);
        assert_eq!(count("secretname/a.rs", ""), 1);
        for (drive, rest) in [
            ("c:", "/work/x"),
            ("(D:", "\\work"),
            ("/ho", "me/me"),
            ("/Us", "ers/me"),
        ] {
            assert_eq!(
                count("a.md", &format!("see {drive}{rest}\n")),
                1,
                "{drive}{rest}"
            );
        }
        assert_eq!(count("a.md", "https://example.org and `a: /b`\n"), 0);
    }

    // Put together here too.
    #[test]
    fn what_apple_gives_to_one_person_is_found() {
        let (half, whole) = ("0008120", "5A3C0E1D2F4B6071");
        for text in [
            format!("0{half}-{whole}"),
            format!("{half}1{whole}{whole}"),
            format!("AB12{}.org.example.app", "CD34EF"),
            format!("-----BEGIN {} KEY-----", "PRIVATE"),
        ] {
            assert_eq!(count("a.md", &format!("it is {text}\n")), 1, "{text}");
        }
        for text in [
            format!("rev = \"{half}1{whole}{whole}\""),
            format!("{}-{}", "0".repeat(8), "0".repeat(16)),
            "NOBODY0000 MH_EXECUTE UIKIT 1234567890 ABCDEFGHIJ".to_owned(),
        ] {
            assert_eq!(count("a.md", &format!("{text}\n")), 0, "{text}");
        }
        assert_eq!(count("keys/me.P12", ""), 1);
        assert_eq!(count("crates/oxios-sign/made-up/key.pem", ""), 0);
    }

    #[test]
    fn a_licence_is_said_and_its_text_is_there() {
        let whole = "[workspace.package]\nlicense = \"MIT OR Apache-2.0\"\n";
        assert_eq!(unlicensed("license.workspace = true\n", |_| false), None);
        assert!(unlicensed("[package]\n", |_| true).is_some());
        assert_eq!(unlicensed(whole, |_| true), None);
        assert!(unlicensed(whole, |text| text != "LICENSE-APACHE").is_some());
    }

    #[test]
    fn a_file_of_another_kind_is_in_the_lineage() {
        let lineage =
            format!("`a.bin`\n{TABLE}\n\n| `d/x.txt` | cut |\n\n## Next\n| `a.bin` | |\n");
        let why = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
            unnamed(&lineage, &names).join("\n")
        };
        let all = ["a.rs", "b/Cargo.toml", "c/README.md", "d/x.txt"];
        assert_eq!(why(&all), "");
        assert!(why(&["d/x.txt", "a.bin"]).starts_with("a.bin: "));
        assert!(why(&["d/x.txt", "x.txt"]).starts_with("x.txt: "));
        assert_eq!(why(&all[..3]), "LINEAGE.md: d/x.txt is not here");
    }

    #[test]
    fn this_repository_passes() {
        check(&crate::root(), None).unwrap();
    }
}
