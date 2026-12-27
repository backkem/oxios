//! A thread that counts tenths of a second, says at each how long it took, and has the window hear of it.
//!
//! What it says is written down in `xtask/src/check/away.rs`.

#![forbid(unsafe_code)]

#[cfg(target_os = "ios")]
mod counts;
#[cfg(target_os = "ios")]
mod sockets;

fn main() {
    #[cfg(target_os = "ios")]
    counts::run();
}
