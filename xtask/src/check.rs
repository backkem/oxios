//! What is promised here, tried: each promise is a line said when it holds, and an error when it does not.

mod away;
mod counter;
mod life;
mod network;
mod window;

use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;

use oxios_build::{Built, Made, Settings, sign};
use oxios_ground::{Ground, Image, Ran, STOPPED, Start, folder};
use oxios_link::Library;
use oxios_macho::Program;

use crate::{files, package, root, settings, target, words};

/// What `first` prints. Its day is the first of wasmshim's clock, 2026-01-01.
const SAID: &str = "\
line: hello from a program for the iPhone
memory: 100000 numbers, their sum 5000050000
thread: its own value was 42
thread: joined, it was given 100000 numbers
thread: processors for them: true
processor: has SHA-512's instructions: true
thread: the first one's own value is 40
clock: day 20454, a sleep of 20 ms took as long: true
file: read \"A file beside the program.\"
file: wrote 12 bytes, mode 100640
file: a name too long is InvalidFilename, error Some(63)
file: in words, No such file or directory (os error 2)
wait: 10 ms gave Err(Timeout), and took as long: true
wait: then Ok(\"done\")
stack: 900 KB of it used
thread: its own value was 40
";
/// The exit code it ends with.
const EXIT: i32 = 7;
/// What it prints of panics that it catches: numbers that do not change if its registers do not.
const FELL: &str = "fall: caught three times, with [35, 62, 116, 224, 440, 617, 461, 149] \
[45.5625, 91.125, 182.25, 364.5, 729.0, 1027.6875, 764.4375, 237.9375]\n";
/// The exit code of a program that aborted.
const ABORTED: i32 = 134;

/// A symbol of the list that is taken off, and one put on that the loader does not know.
const OFF: &str = "_pthread_create";
const STRANGER: &str = "_getppid";

pub fn run(private: Option<&Path>) -> Result<(), String> {
    println!("files: {}", files::check(&root(), private)?);
    let ground = Ground::new(&target());

    let first = package("first")?;
    let plain = first.build(&settings()).map_err(words)?;
    let falls = Settings {
        profile: "unwinds".to_owned(),
        ..settings()
    };
    let falls = first.build(&falls).map_err(words)?;
    println!("first: {plain}; and to catch a panic, {falls}");
    let network = package("network")?.build(&settings()).map_err(words)?;
    println!("network: {network}");
    let names = ["window", "mistakes", "counter", "life", "away"];
    let [window, mistakes, counter, life, away] = names.map(app);
    let (window, mistakes, counter, life, away) = (window?, mistakes?, counter?, life?, away?);
    let programs = [
        &plain,
        &falls,
        &network,
        &window.built,
        &mistakes.built,
        &counter.built,
        &life.built,
        &away.built,
    ];
    println!(
        "imports: {}",
        imports(&programs.map(|built| &built.program))?
    );
    damaged(&plain)?;
    println!("damaged: the program's file, cut and changed, is read or refused and never a panic");

    of_first(&ground, &plain)?;
    let image = bare(&ground, "falls", &falls)?;
    let fell = start(&ground, &image, &["falls"])?;
    if fell.exit != 0 || fell.output != FELL || !fell.errors.is_empty() {
        return Err(format!("first did not catch its panics: {fell:#?}"));
    }
    println!("fall: a panic is caught, and every register is as it was");

    let mut fewer = Library::all().map_err(words)?;
    for library in &mut fewer {
        library.symbols.retain(|symbol| symbol != OFF);
    }
    let without = Settings {
        libraries: Some(fewer),
        ..settings()
    };
    println!("one taken off: the linker is to say no");
    match first.build(&without).map_err(words) {
        Err(why) if why.ends_with(&format!("not linked: {OFF}")) => {
            println!("one taken off: {why}")
        }
        Err(why) => return Err(format!("without {OFF} the build failed otherwise: {why}")),
        Ok(_) => return Err(format!("first was built without {OFF}")),
    }

    let mut more = Library::all().map_err(words)?;
    for library in &mut more {
        if library.install.ends_with("/libSystem.B.dylib") {
            library.symbols.push(STRANGER.to_owned());
        }
    }
    let mut with = Settings {
        libraries: Some(more),
        ..settings()
    };
    with.cargo
        .extend(["--features", "stranger"].map(str::to_owned));
    let strange = first.build(&with).map_err(words)?;
    let ran = start(&ground, &bare(&ground, "stranger", &strange)?, &[])?;
    let named = format!("no answer here for {STRANGER} of ");
    if ran.exit != STOPPED || !ran.output.is_empty() || !ran.errors.contains(&named) {
        return Err(format!("the loader did not stop at {STRANGER}: {ran:#?}"));
    }
    println!("one unknown: {}", ran.errors.trim_end());

    // What runs of the counter is what would go on a phone: its folder, signed.
    let keys = root().join("crates/oxios-sign/made-up");
    let (_, signed) = sign(&counter.folder, &keys, SystemTime::now()).map_err(words)?;
    let seal = signed.seal.ok_or("the counter was signed, and is not")?;
    println!("signed: the counter by {}, as {}", seal.team, seal.hash);

    network::run(&ground, &network)?;
    away::run(&ground, &away)?;
    window::run(&ground, &window, &mistakes)?;
    counter::run(&ground, &counter)?;
    life::run(&ground, &life)
}

/// Builds one of the apps, and says so.
fn app(name: &str) -> Result<Made, String> {
    let package = package(name)?;
    let made = package.app(&settings(), &package.folder()).map_err(words)?;
    println!(
        "{name}: {}, {} files in its folder",
        made.built,
        made.checked.files.len()
    );
    Ok(made)
}

/// Runs `first` twice, and once with more of its stack than there is.
fn of_first(ground: &Ground, built: &Built) -> Result<(), String> {
    let image = bare(ground, "first", built)?;
    let runs = [start(ground, &image, &[])?, start(ground, &image, &[])?];
    for ran in &runs {
        if ran.output != SAID || ran.exit != EXIT || !ran.errors.is_empty() {
            return Err(format!("first is not what it was to be: {ran:#?}"));
        }
    }
    let [one, other] = runs.map(|ran| ran.instructions);
    if one != other {
        return Err("two runs of first were not the same instructions".to_owned());
    }
    println!("first: twice as it was to be, exit code {EXIT}, {one} instructions");

    let deeper = start(ground, &image, &["deeper"])?;
    let over = deeper.errors.contains("has overflowed its stack");
    if deeper.exit != ABORTED || !over || !deeper.output.ends_with("stack: 900 KB of it used\n") {
        return Err(format!("1,100 KB fit on a stack of 1 MB: {deeper:#?}"));
    }
    println!("stack: the first thread carries 900 KB and not 1,100");
    Ok(())
}

/// The image `title` of `first`, which is no app: the program and the file it reads.
fn bare(ground: &Ground, title: &str, built: &Built) -> Result<Image, String> {
    let beside = root().join("programs/first/first.txt");
    let files = [("app/first", built.file.clone()), ("app/first.txt", beside)];
    let files = files.map(|(name, file)| (name.to_owned(), file));
    ground.pack(title, &files).map_err(words)
}

fn start(ground: &Ground, image: &Image, args: &[&str]) -> Result<Ran, String> {
    let start = Start {
        program: "/app/first",
        script: None,
        args,
    };
    ground.run(image, start).map_err(words)
}

/// The image of an app and of the scripts beside it, each of which it has as `/<its name>`.
fn image(ground: &Ground, made: &Made, scripts: &[&Path]) -> Result<Image, String> {
    let mut files = folder(&made.folder, "app").map_err(words)?;
    for script in scripts {
        let name = script.file_name().unwrap_or_default().to_string_lossy();
        files.push((name.into_owned(), script.to_path_buf()));
    }
    let title = &made.checked.info.executable;
    ground.pack(title, &files).map_err(words)
}

/// What all programs here take together is exactly what the lists have, so that no list grows by itself.
fn imports(programs: &[&Program]) -> Result<String, String> {
    let libraries = Library::all().map_err(words)?;
    let listed: BTreeSet<(&str, &str)> = libraries
        .iter()
        .flat_map(|library| library.symbols.iter().map(|s| (&*library.install, &**s)))
        .collect();
    let taken: BTreeSet<(&str, &str)> = programs
        .iter()
        .flat_map(|program| &program.imports)
        .map(|import| (&*import.library, &*import.name))
        .collect();
    if taken != listed {
        let unused: Vec<_> = listed.difference(&taken).collect();
        let new: Vec<_> = taken.difference(&listed).collect();
        return Err(format!(
            "on a list and not taken: {unused:?}; taken and on no list: {new:?}"
        ));
    }
    Ok(format!("{}, exactly those on the lists", taken.len()))
}

/// The reader does not panic, whatever the linker's file is turned into.
fn damaged(built: &Built) -> Result<(), String> {
    let whole = std::fs::read(&built.file).map_err(words)?;
    let heads = 0..whole.len().min(0x1000);
    for end in heads.clone().chain((0..whole.len()).step_by(4099)) {
        if Program::read(&whole[..end]).is_ok() {
            return Err(format!(
                "the first {end} bytes of first are read as a program"
            ));
        }
    }
    let mut file = whole.clone();
    for at in heads.chain((0..whole.len()).step_by(251)) {
        for byte in [0, 0x7f, 0xff] {
            file[at] = byte;
            let _ = Program::read(&file);
        }
        file[at] = whole[at];
    }
    Ok(())
}
