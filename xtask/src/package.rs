//! This folder as a repository of its own: a first commit that holds it whole, and later the next one. It goes to a
//! directory, and nowhere else.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

const MESSAGE: &str = "\
Oxios: iPhone apps in pure Rust, a preview

No Mac, no Xcode, no Apple SDK: libraries for an app, the tool that builds, looks over and signs one, a
test ground that runs the same file on a PC, and two apps to begin from. Nothing of it has run on an
iPhone yet. LINEAGE.md says what it was made from.

Initial public commit.
";

/// Makes `dir`, which is not there yet or empty, that repository; or, with a file `next` that holds a message, puts this
/// folder's state as one more commit on what `dir` has checked out. The commit is by whom git says commits here are by,
/// and names whom those it holds name beside their authors.
pub fn run(dir: &Path, next: Option<&Path>, words: Option<&Path>) -> Result<String, String> {
    let root = crate::root();
    let changed = git(&root, &["status", "--porcelain", "--", "."])?;
    if !changed.is_empty() {
        return Err(format!("not everything here is committed:\n{changed}"));
    }
    let at = dir.display();
    let bad = |e| format!("{at}: {e}");
    let (message, since) = match next {
        None if dir.read_dir().is_ok_and(|mut held| held.next().is_some()) => {
            return Err(format!("{at}: there is something in it"));
        }
        None => (MESSAGE.to_owned(), "HEAD".to_owned()),
        Some(message) => {
            let found = published(&root, dir)?;
            if tree(&root, "HEAD:./")? == tree(dir, "HEAD^{tree}")? {
                return Err(format!("{at}: it has all of this already"));
            }
            let since = format!("{found}..HEAD");
            let message = crate::text(message)?;
            crate::files::message(&message, words)?;
            // Everything goes, so that a file no longer here is gone there; what follows brings the rest back.
            git(dir, &["rm", "-r", "--quiet", "."])?;
            (format!("{}\n", message.trim_end()), since)
        }
    };
    std::fs::create_dir_all(dir).map_err(bad)?;
    for name in git(&root, &["ls-files", "-z"])?.split_terminator('\0') {
        let to = dir.join(name);
        std::fs::create_dir_all(to.parent().unwrap_or(dir)).map_err(bad)?;
        std::fs::copy(root.join(name), &to).map_err(|e| format!("{name}: {e}"))?;
    }
    let scanned = crate::files::check(dir, words)?;

    let who = |what| git(&root, &["config", what]);
    if next.is_none() {
        git(dir, &["init", "--quiet", "--initial-branch=main"])?;
    }
    git(dir, &["config", "user.name", &who("user.name")?])?;
    git(dir, &["config", "user.email", &who("user.email")?])?;
    // Whatever this machine's git would leave out.
    git(dir, &["add", "--all", "--force"])?;
    let with = "--format=%(trailers:key=Co-Authored-By,unfold,separator=%x0A)";
    let with = git(&root, &["log", with, &since, "--", "."])?;
    let with: BTreeSet<&str> = with.lines().filter(|line| !line.is_empty()).collect();
    let with: Vec<&str> = with.into_iter().collect();
    let message = format!("{message}\n{}", with.join("\n"));
    git(dir, &["commit", "--quiet", "--message", &message])?;
    let (here, there) = (tree(&root, "HEAD:./")?, tree(dir, "HEAD^{tree}")?);
    if here != there {
        return Err(format!(
            "the commit holds {there}, and this folder is {here}"
        ));
    }
    let commit = git(dir, &["log", "-1", "--format=%H by %an <%ae>"])?;
    let count = git(dir, &["rev-list", "--count", "HEAD"])?;
    Ok(format!(
        "{scanned}\n{at}: commit {count}, {commit}, tree {there}"
    ))
}

/// The commit here whose state `dir` has checked out, unchanged. Without one, `dir` has something this folder never had,
/// and the next commit would undo it.
fn published(root: &Path, dir: &Path) -> Result<String, String> {
    let at = dir.display();
    let top = git(dir, &["rev-parse", "--show-prefix"])?;
    if !top.is_empty() || !git(dir, &["status", "--porcelain"])?.is_empty() {
        return Err(format!("{at}: not a checkout, whole and unchanged"));
    }
    let there = tree(dir, "HEAD^{tree}")?;
    let commits = git(root, &["log", "--format=%H", "--", "."])?;
    let same = |c: &&str| tree(root, &format!("{c}:./")).is_ok_and(|here| here == there);
    let found = commits.lines().find(same).map(str::to_owned);
    found.ok_or(format!(
        "{at}: it has something that was never here (tree {there}): bring that here first"
    ))
}

fn tree(dir: &Path, of: &str) -> Result<String, String> {
    git(dir, &["rev-parse", of])
}

/// What git says in `dir`.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let said = Command::new("git").arg("-C").arg(dir).args(args).output();
    let said = said.map_err(|e| format!("git does not start: {e}"))?;
    if said.status.success() {
        return Ok(String::from_utf8_lossy(&said.stdout).trim_end().to_owned());
    }
    let why = String::from_utf8_lossy(&said.stderr);
    Err(format!("git {}: {}", args.join(" "), why.trim()))
}
