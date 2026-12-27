//! The loader and wasmshim, built.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Error, read, write};
use crate::{Ground, error};

/// What the loader is built for.
const TARGET: &str = "aarch64-unknown-linux-musl";
const LOADER: &str = "oxios-loader";

impl Ground {
    /// Builds wasmshim's runner and its node from the checkout `checkout`, which is not written to. Once, before the first
    /// run; and again after a change of it.
    ///
    /// # Errors
    /// It does not build; cargo has said why.
    pub fn wasmshim(&self, checkout: &Path) -> Result<(), Error> {
        let mut runner = Command::new("cargo");
        runner.args(["build", "--release", "--locked", "-p", "wasmshim-run"]);
        let mut node = Command::new("cargo");
        node.args(["xtask", "build"]);
        for mut cargo in [runner, node] {
            // The checkout has a toolchain of its own.
            unset(&mut cargo);
            cargo.env_remove("RUSTUP_TOOLCHAIN");
            let status = cargo
                .current_dir(checkout)
                .env("CARGO_TARGET_DIR", self.shim())
                .status();
            let status = status.map_err(|e| Error::new(format!("cargo: {e}")))?;
            if !status.success() {
                return Err(Error::new(format!("wasmshim's build: {status}")));
            }
        }
        Ok(())
    }

    /// Where its build goes.
    pub(crate) fn shim(&self) -> PathBuf {
        self.target.join("wasmshim")
    }

    /// Builds the loader and says where it is. With Vulkan it opens a library for the program: then it is linked with that
    /// Linux's own C library, and runs in its files alone.
    pub(crate) fn loader(&self) -> Result<PathBuf, Error> {
        let mut cargo = Command::new("cargo");
        unset(&mut cargo);
        cargo
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
            .env("CARGO_TARGET_DIR", &self.target)
            .env("CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER", "rust-lld")
            .args(["rustc", "--quiet", "--release", "--locked", "--offline"])
            .args(["--target", TARGET, "-p", LOADER]);
        if let Some(linux) = &self.linux {
            // The names a linker asks for; musl has in one file what others keep in several.
            let link = self.target.join("link/linux");
            let libc = read(&linux.join("lib/ld-musl-aarch64.so.1"))?;
            write(&link.join("libc.so"), &libc)?;
            // The unwinder is LLVM's in either loader, by the name that Rust has for it in one of this kind.
            write(&link.join("libgcc_s.a"), &read(&own("libunwind.a")?)?)?;
            write(&link.join("libdl.a"), b"!<arch>\n")?;
            cargo.args(["--features", "vulkan", "--"]).args([
                "-Ctarget-feature=-crt-static",
                "-Clink-self-contained=yes",
                "-Clink-arg=-dynamic-linker=/lib/ld-musl-aarch64.so.1",
            ]);
            cargo.arg(format!("-Lnative={}", link.display()));
        }
        let out = cargo.output();
        let out = out.map_err(|e| Error::new(format!("cargo: {e}")))?;
        let said = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() {
            return Err(Error::new(said));
        }
        eprint!("{said}");
        Ok(self.target.join(TARGET).join("release").join(LOADER))
    }
}

/// A file that Rust brings along for the loader's target.
fn own(name: &str) -> Result<PathBuf, Error> {
    let mut rustc = Command::new("rustc");
    unset(&mut rustc);
    rustc.args(["--print", "target-libdir", "--target", TARGET]);
    let out = rustc.output();
    let out = out.map_err(|e| error::Error::new(format!("rustc: {e}")))?;
    let dir = String::from_utf8_lossy(&out.stdout);
    Ok(Path::new(dir.trim()).join("self-contained").join(name))
}

/// This process is one of cargo's, whose toolchain and flags are not meant for another.
fn unset(command: &mut Command) {
    for name in [
        "CARGO",
        "RUSTC",
        "RUSTDOC",
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
    ] {
        command.env_remove(name);
    }
}
