//! The end of a run that cannot go on truthfully.

use std::fmt::Arguments;
use std::io::Write;

/// The exit code that says that the loader, and not the program, ended the run.
const STOPPED: i32 = 126;

/// Ends the run with a sentence, formatted as `println!` does.
macro_rules! stop {
    ($($words:tt)*) => { $crate::stop::now(format_args!($($words)*)) };
}
pub(crate) use stop;

/// Ends the run at once: no thread of the program does anything more.
pub fn now(why: Arguments) -> ! {
    let _ = writeln!(std::io::stderr(), "oxios-loader: stopped: {why}");
    // SAFETY: it takes any number.
    unsafe { crate::linux::_exit(STOPPED) }
}
