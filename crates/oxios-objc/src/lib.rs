//! Objective-C from Rust, as little of it as calling Apple's frameworks takes: a [`Message`] with its types, a
//! [`NewClass`] whose methods are Rust functions, and an object that is [`Held`].
//!
//! No framework is known here. What a message takes and gives is written down where it is declared, from Apple's
//! documentation, and there is no compiler to compare it with a header. So the system is asked: before a message is
//! sent for the first time, its types are compared with those the object's own method has, and a difference ends the
//! program with both ([`types`]). A phone checks our reading in this way as well as the test ground does.
//!
//! Every message sent and every one received can be written down ([`record`]), in words that are the same on every
//! system: the same script must give the same record on a phone and on the test ground.
//!
//! Those in plain letters are there on iOS only; the rest is the same everywhere, for tests: `Message`, `NewClass`,
//! `Held`, `pool`.

#[cfg(target_os = "ios")]
mod class;
#[cfg(target_os = "ios")]
mod ffi;
#[cfg(target_os = "ios")]
mod message;
#[cfg(target_os = "ios")]
mod object;
pub mod record;
pub mod types;

#[cfg(target_os = "ios")]
pub use class::{Method, NewClass, protocol};
#[cfg(target_os = "ios")]
pub use message::{Message, Types, selector};
#[cfg(target_os = "ios")]
pub use object::{Held, class, pool};
pub use types::{Class, Id, Pointer, Selector, Type};
