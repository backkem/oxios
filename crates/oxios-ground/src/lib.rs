//! Runs a program built for the iPhone on this machine, with no iPhone: the test ground.
//!
//! The program is the very file that would go on a phone. `oxios-loader`, an ordinary ARM64 Linux program, answers what it
//! takes of Apple's system; wasmshim runs that in a WebAssembly component, unchanged. This crate builds the loader, packs
//! both with the app's files into an image ([`Ground::pack`]), starts it, and gives back what the program said and what
//! was on its screen ([`Ground::run`]).
//!
//! ```no_run
//! use std::path::Path;
//! use oxios_ground::{Ground, Start, folder};
//!
//! let ground = Ground::new(Path::new("target"));
//! ground.wasmshim(Path::new("../wasmshim"))?; // once: builds it from its checkout
//! let mut files = folder(Path::new("target/oxios/counter.app"), "app")?;
//! files.push(("day.txt".to_owned(), "examples/counter/day.txt".into()));
//! let image = ground.pack("counter", &files)?;
//! let start = Start { program: "/app/counter", script: Some("/day.txt"), args: &["fall"] };
//! let ran = ground.run(&image, start)?;
//! println!("{} pictures, exit code {}", ran.pictures.len(), ran.exit);
//! # Ok::<(), oxios_ground::Error>(())
//! ```
//!
//! A program with a window needs a script, which says what happens to it. Its form is in the loader's
//! `src/system/uikit/script.rs`.

mod error;
mod image;
mod loader;
mod picture;
mod run;

use std::path::{Path, PathBuf};

pub use error::Error;
pub use image::{Image, folder};
pub use picture::Picture;
pub use run::{Ran, Start};

/// The exit code of a run that the loader stopped.
pub const STOPPED: i32 = 126;

/// Where runs are made: what is built for them, and what goes into them besides the program.
#[derive(Clone, Debug)]
pub struct Ground {
    /// Everything built for it lies below.
    target: PathBuf,
    /// The root of a Linux whose library for Vulkan the program draws by.
    linux: Option<PathBuf>,
    /// A runner and a node in the place of wasmshim's own.
    runner: Option<(PathBuf, PathBuf)>,
}

impl Ground {
    /// One that keeps everything it builds below `target`, the directory of cargo's for this workspace.
    pub fn new(target: &Path) -> Ground {
        Ground {
            target: target.to_owned(),
            linux: None,
            runner: None,
        }
    }

    /// The same for programs that draw by Vulkan. `linux` is a directory with the files of an ARM64 Linux, as packages of
    /// Alpine's have them: `lib/ld-musl-aarch64.so.1`, `usr/lib/libgcc_s.so.1` and `usr/lib/chromium/libvk_swiftshader.so`,
    /// which draws without a GPU.
    pub fn with_vulkan(self, linux: &Path) -> Ground {
        Ground {
            linux: Some(linux.to_owned()),
            ..self
        }
    }

    /// The same by a runner of your own, which takes the arguments of `wasmshim-run` and writes what that writes; and by a
    /// node of your own, or another build of wasmshim's.
    pub fn with_runner(self, runner: &Path, node: &Path) -> Ground {
        Ground {
            runner: Some((runner.to_owned(), node.to_owned())),
            ..self
        }
    }
}
