//! A count, and a button that raises it: the smallest app with a Xilem view for its screen.
//!
//! With the argument `fall` it panics at the third tap, to show what is told of that at the next start.

#![forbid(unsafe_code)]

mod counter;
#[cfg(test)]
mod tests;

fn main() {
    #[cfg(target_os = "ios")]
    oxios_xilem::run::<counter::Counter>();
    #[cfg(not(target_os = "ios"))]
    eprintln!(
        "this one is for an iPhone: `cargo oxios run -p counter --script examples/counter/day.txt -- fall`"
    );
}
