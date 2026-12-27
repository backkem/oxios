//! A run, by wasmshim, which runs ARM64 Linux programs in a WebAssembly component.

use std::fmt;
use std::process::Command;
use std::time::Instant;

use crate::Ground;
use crate::error::Error;
use crate::image::{Image, LOADER};
use crate::picture::Picture;

/// How a program is started. The names are those of the image, with a `/` before them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Start<'a> {
    /// The program's file.
    pub program: &'a str,
    /// The script of what happens to its window.
    pub script: Option<&'a str>,
    /// Its arguments.
    pub args: &'a [&'a str],
}

/// What came of a run.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Ran {
    /// The program's exit code; [`STOPPED`](crate::STOPPED) if the loader stopped it.
    pub exit: i32,
    /// What it wrote.
    pub output: String,
    /// What it, or the loader, wrote as errors.
    pub errors: String,
    /// What the script had written down of its screen.
    pub pictures: Vec<Picture>,
    /// How many instructions the loader and the program were, in all.
    pub instructions: u64,
    /// The most memory it was seen to hold, in MiB, by ten looks a second: the loader and the program, without what of their
    /// files is only read.
    pub memory: u64,
    /// The runner's own account: the seconds to load and make the node, and those of the run.
    load: f64,
    run: f64,
    /// The seconds in all.
    took: f64,
}

/// How long it took, and what memory.
impl fmt::Display for Ran {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Ran {
            load,
            run,
            took,
            memory,
            ..
        } = self;
        write!(
            f,
            "{memory} MiB; load {load:.2} s, run {run:.2} s, in all {took:.2} s"
        )
    }
}

impl Ground {
    /// Runs a program of an image by the loader, as `start` says. Each run is a process of its own.
    ///
    /// # Errors
    /// There was no run: wasmshim is not built, or does not take the image.
    pub fn run(&self, image: &Image, start: Start) -> Result<Ran, Error> {
        let mut command = self.command(image, start)?;
        let since = Instant::now();
        let out = command.output();
        let out = out.map_err(|e| Error::new(format!("wasmshim-run: {e}")))?;
        let took = since.elapsed().as_secs_f64();
        let exit = out.status.code();
        let exit = exit.ok_or_else(|| Error::new("wasmshim-run was stopped"))?;
        Ran::read(exit, &out.stdout, &out.stderr, took)
    }

    /// What [`Ground::run`] starts, for who has something to do meanwhile. [`Ran::read`] reads what it writes.
    ///
    /// # Errors
    /// wasmshim is not built.
    pub fn command(&self, image: &Image, start: Start) -> Result<Command, Error> {
        let (runner, node) = match &self.runner {
            Some((runner, node)) => (runner.clone(), node.clone()),
            None => {
                let runner = format!("wasmshim-run{}", std::env::consts::EXE_SUFFIX);
                let node = "wasm32-wasip2/release/wasmshim_linux_node.wasm";
                (
                    self.shim().join("release").join(runner),
                    self.shim().join(node),
                )
            }
        };
        for file in [&runner, &node] {
            if !file.is_file() {
                let why = "is not built: `cargo oxios wasmshim DIR`";
                return Err(Error::at(file, why));
            }
        }
        let mut command = Command::new(runner);
        command
            .arg("--image")
            .arg(&image.file)
            .arg(node)
            // At the end, and ten times in each second of the run's own clock.
            .args(["--stats", "--stats-every", "100"])
            .arg(LOADER);
        if let Some(script) = start.script {
            command.args(["--script", script]);
        }
        command.arg(start.program).args(start.args);
        Ok(command)
    }
}

impl Ran {
    /// Takes apart what a run wrote, which ended with the code `exit` after so many seconds.
    ///
    /// # Errors
    /// There was no run, and `errors` say why.
    pub fn read(exit: i32, output: &[u8], errors: &[u8], took: f64) -> Result<Ran, Error> {
        let all = String::from_utf8_lossy(errors);
        // Its last line is the runner's: `wasmshim-run: load=…s (…) instantiate=…s run=…s virtual=…ns exit=…`.
        let Some((said, last)) = all.rsplit_once("wasmshim-run: load=") else {
            return Err(Error::new(format!("wasmshim-run: {all}")));
        };
        // And those before it the node's: `[linux] stats: retired=… …`.
        let (node, errors): (Vec<&str>, Vec<&str>) = said
            .split_inclusive('\n')
            .partition(|line| line.starts_with("[linux] "));
        let (pictures, errors): (Vec<&str>, Vec<&str>) = errors
            .into_iter()
            .partition(|line| line.starts_with("picture "));
        let pictures = pictures.into_iter().map(|line| {
            let none = || Error::new(format!("no picture is `{}`", line.trim_end()));
            Picture::read(line).ok_or_else(none)
        });
        let number = |line: &str, name: &str| -> Option<u64> {
            let (_, count) = line.split_once(name)?;
            count.split_whitespace().next()?.parse().ok()
        };
        let of = |what: &'static str| node.iter().filter_map(move |line| line.strip_prefix(what));
        let retired = of("[linux] stats: ").find_map(|line| number(line, "retired="));
        // Pages of 4 KiB.
        let memory = of("[linux] memory: ").filter_map(|line| number(line, " pages="));
        let memory = memory.max().unwrap_or(0) * 4 / 1024;
        let last = format!("load={last}");
        let seconds = |name: &str| {
            let mut words = last.split_whitespace();
            let value = words.find_map(|w| {
                w.strip_prefix(name)?
                    .strip_prefix('=')?
                    .strip_suffix('s')?
                    .parse::<f64>()
                    .ok()
            });
            value.ok_or_else(|| Error::new(format!("wasmshim-run says no {name}: {last}")))
        };
        Ok(Ran {
            exit,
            output: String::from_utf8_lossy(output).into_owned(),
            errors: errors.concat(),
            pictures: pictures.collect::<Result<_, _>>()?,
            load: seconds("load")? + seconds("instantiate")?,
            run: seconds("run")?,
            instructions: retired.ok_or_else(|| Error::new("the node counts no instructions"))?,
            memory,
            took,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Ran;

    #[test]
    fn what_the_runner_writes_is_told_apart() {
        let errors = b"of the program\npicture one 1 1 1*0a0b0c\n\
            [linux] memory: mapped=9 pages=512 (2 MiB)\n[linux] memory: mapped=9 pages=256 (1 MiB)\n\
            [linux] stats: retired=12 more\n\
            wasmshim-run: load=0.25s (cached) instantiate=0.25s run=1.5s virtual=9ns exit=7\n";
        let ran = Ran::read(7, b"said\n", errors, 2.0).unwrap();
        assert_eq!((ran.exit, ran.instructions), (7, 12));
        assert_eq!(
            (ran.output.as_str(), ran.errors.as_str()),
            ("said\n", "of the program\n")
        );
        assert_eq!(ran.pictures.len(), 1);
        assert_eq!(
            ran.to_string(),
            "2 MiB; load 0.50 s, run 1.50 s, in all 2.00 s"
        );
        assert!(Ran::read(1, b"", b"no such image", 0.0).is_err());
    }
}
