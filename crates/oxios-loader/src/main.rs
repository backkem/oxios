//! Runs a program built for the iPhone on ARM64 Linux: `oxios-loader [--script FILE [--part N]] PROGRAM [ARGUMENTS]`.
//!
//! The program is the file that would go on a phone. Its instructions are run as they are; what it takes of Apple's
//! system it gets from here ([`system`]), written from what is publicly documented of it. The loader itself is an
//! ordinary program of Linux.
//!
//! A program with a window needs a script, which says what happens to it: when it is touched, sent away and brought
//! back ([`system::uikit`]). If the app ends in it and is started again, each start is a process of its own, which the loader
//! starts with the number of its part of the script.
//!
//! It is strict. An import without an answer stops the program before it starts, and an argument that no answer is
//! written for stops it at the call, each by its name and with the exit code 126 ([`stop`]).

#[cfg(not(all(target_arch = "aarch64", target_env = "musl")))]
compile_error!("the loader is for aarch64-unknown-linux-musl: `oxios-ground` builds it");

mod image;
mod linux;
mod stop;
mod system;

use std::ffi::{OsString, c_char, c_int};
use std::ptr;

use oxios_macho::Program;

use image::Image;
use stop::stop;

fn main() {
    let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.len() > 2 && args[0] == "--script" {
        let script = args.remove(1);
        args.remove(0);
        let part = (args.len() > 2 && args[0] == "--part").then(|| {
            args.remove(0);
            args.remove(0)
        });
        system::uikit::follow(&script, part.as_deref(), &args);
    }
    let Some(path) = args.first() else {
        stop!("usage: oxios-loader [--script FILE [--part N]] PROGRAM [ARGUMENTS]");
    };
    let (file, bytes) = match std::fs::File::open(path).and_then(|f| Ok((f, std::fs::read(path)?)))
    {
        Ok(read) => read,
        Err(why) => stop!("{}: {why}", path.display()),
    };
    let program = match Program::read(&bytes) {
        Ok(program) => program,
        Err(why) => stop!("{}: {why}", path.display()),
    };
    let imports = tie(&program);
    let image = Image::map(&program, &file, &imports);
    system::unwind::know(&program, |place| image.address(place));
    if let Some(own) = &program.thread_locals {
        system::thread_locals::prepare(image.address(own.initial.start), own);
    }
    let main = image.address(program.entry);
    // It ends on its own thread, which may have variables to give up.
    system::threads::first(move || system::exit(start(main, args)));
}

/// The address of each import, or an end that names all that have none.
fn tie(program: &Program) -> Vec<usize> {
    let ties = program
        .imports
        .iter()
        .map(|import| (import, system::answer(import)));
    let (tied, missing): (Vec<_>, Vec<_>) = ties.partition(|(_, answer)| answer.is_some());
    if !missing.is_empty() {
        let name = |(import, _): &(&oxios_macho::Import, _)| {
            format!("{} of {}", import.name, import.library)
        };
        let names: Vec<String> = missing.iter().map(name).collect();
        stop!("no answer here for {}", names.join(", "));
    }
    tied.into_iter().filter_map(|(_, answer)| answer).collect()
}

/// Calls the program's `main` as iOS does, and gives what it returns.
fn start(main: usize, args: Vec<OsString>) -> c_int {
    type Texts = *const *mut c_char;
    let (count, texts) = system::arguments::keep(args);
    // Apple's own fourth list: what the system tells its libraries. There is nothing in it.
    let apple = [ptr::null_mut()];
    // SAFETY: the reader has seen that instructions are there, and a program begins with C's `main`.
    let main = unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(c_int, Texts, Texts, Texts) -> c_int>(
            main,
        )
    };
    // SAFETY: each list ends with a null and lives until `main` is back; `environ` is Linux's own such list.
    unsafe { main(count, texts, linux::environ.cast(), apple.as_ptr()) }
}
