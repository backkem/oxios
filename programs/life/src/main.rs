//! A counter with a look of its own, black by night and paper by day, which draws everything that a phone tells it.
//!
//! With the argument `fall` it panics at the third tap, to show what is told of that at the next start.

#![forbid(unsafe_code)]

mod counter;
#[cfg(test)]
mod tests;

use oxios_xilem::Build;

fn main() {
    oxios_xilem::run::<counter::Counter>(Build {
        name: "Counter",
        version: env!("CARGO_PKG_VERSION"),
        commit: "a program of the checks",
    })
}
