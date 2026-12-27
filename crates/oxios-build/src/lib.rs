//! Builds an iPhone app written in Rust: from its Cargo package to the app's folder, `NAME.app`, with nothing but Rust's
//! own tools. No Mac, no Xcode, no SDK.
//!
//! An app is a package with a program, and an `Info.plist` beside its `Cargo.toml`. What differs is said in the package's
//! `Cargo.toml`:
//!
//! ```toml
//! [package.metadata.oxios]
//! info = "Info.plist"
//! # A directory whose files lie in the app's folder, beside the program.
//! resources = "resources"
//! # Lists of what the program takes of Apple's libraries besides what `oxios-link` lists, in the same form.
//! libraries = "libraries"
//! ```
//!
//! [`Package::find`] reads that, [`Package::build`] builds the program, and [`Package::app`] all of it:
//!
//! 1. the stub libraries that the program is linked against (`oxios-link`): a function that is on no list does not link;
//! 2. the program, by cargo, linked by the linker Rust brings, with no path of this machine in it, for the oldest iOS that
//!    the app's `Info.plist` names;
//! 3. the folder: the program, `Info.plist` and the resources;
//! 4. [`check`], over what came out.
//!
//! **The app is not signed**, and an iPhone starts nothing that is not: `oxios-sign` signs one. [`ipa`] makes one file of it, and
//! [`manifest`] tells a phone of that.
//!
//! The same sources give the same folder, byte for byte, as far as rustc gives the same program.
//!
//! The command `cargo oxios` (the crate `oxios`) does this.

mod check;
mod error;
mod info;
mod ipa;
mod package;
mod program;
mod signed;

pub use check::{Checked, check};
pub use error::Error;
pub use info::Info;
pub use ipa::{ADDRESS, ipa, manifest};
pub use oxios_plist::Value;
pub use package::{Made, Package};
pub use program::{Built, Settings};
pub use signed::sign;
