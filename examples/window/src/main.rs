//! A window of one colour. The colour moves with the frames' time, and is another while a finger is down; every
//! message that goes to the system or comes from it is printed.

#![forbid(unsafe_code)]

#[cfg(target_os = "ios")]
mod life;

fn main() {
    #[cfg(target_os = "ios")]
    life::run();
    #[cfg(not(target_os = "ios"))]
    eprintln!(
        "this one is for an iPhone: `cargo oxios run -p window --script examples/window/day.txt`"
    );
}
