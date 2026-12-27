//! What was sent and what was received, a line each, for whoever wants it.

use std::sync::atomic::{AtomicPtr, Ordering};

/// Takes a line.
pub type Sink = fn(&str);

static SINK: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());

/// From now on every line goes to `sink`.
pub fn to(sink: Sink) {
    SINK.store(sink as *mut (), Ordering::Release);
}

/// Hands on the line that `line` makes; without a sink it is not made.
pub fn line(line: impl FnOnce() -> String) {
    let sink = SINK.load(Ordering::Acquire);
    if !sink.is_null() {
        // SAFETY: `to` stored it, and it stores nothing else.
        let sink = unsafe { std::mem::transmute::<*mut (), Sink>(sink) };
        sink(&line());
    }
}
