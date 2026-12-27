//! An iPhone app in Rust alone: its life as safe calls, its window's pixels, its touches and the display's frames.
//!
//! An app is a [`Life`]: what is to happen when its window is there, is touched, is due a picture, is sent away and
//! brought back. `run` is all there is to its `main`:
//!
//! ```ignore
//! fn main() {
//!     oxios_uikit::run(|| Box::new(Hello::default()))
//! }
//! ```
//!
//! The window is another one when the phone is turned, and when the person sets the phone dark or its letters larger: the
//! app is told of it ([`Window`]) and draws it anew.
//!
//! There is one window, as large as the screen, and in it one picture ([`Picture`]) and no view of Apple's. What
//! draws the picture, and with what, is the app's matter: nothing here knows it.
//!
//! A frame comes when it was asked for (`Screen::ask_frame`) and not otherwise. Its time is the display's, and
//! stands still while the app is away: what moves by it goes on where it was ([`clock`]).
//!
//! The app's `Info.plist` must have `UIApplicationSceneManifest`, or iOS gives it no scene and this no window.
//!
//! `run`, `news`, `directory` and `Screen` are there on iOS only. The rest is the same everywhere, for tests.

#![deny(unsafe_code)]

#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod app;
pub mod clock;
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod ffi;
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod home;
mod picture;
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod screen;

use std::time::Duration;

#[cfg(target_os = "ios")]
pub use app::{Life, news, run};
#[cfg(target_os = "ios")]
pub use home::directory;
pub use picture::{Picture, WrongSize};
#[cfg(target_os = "ios")]
pub use screen::{Screen, copied};

/// The window as it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// Its width in points.
    pub width: f64,
    /// Its height in points.
    pub height: f64,
    /// How many pixels a point is wide.
    pub scale: f64,
    /// How much of each edge the phone covers, with its camera, its clock or its rounded corners.
    pub covered: Edges,
    /// The person has the phone dark: for the night, or always.
    pub dark: bool,
    /// How large the person has letters that are drawn 17 points high, as a running text is. `Screen::letters` says it of
    /// others.
    pub letters: f64,
}

impl Window {
    /// The size in pixels, which a picture must have to be shown as it is.
    pub fn pixels(&self) -> (usize, usize) {
        let pixels = |points: f64| (points * self.scale).round() as usize;
        (pixels(self.width), pixels(self.height))
    }
}

/// A width at each edge, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    /// At the top.
    pub top: f64,
    /// At the left.
    pub left: f64,
    /// At the bottom.
    pub bottom: f64,
    /// At the right.
    pub right: f64,
}

/// What a finger did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Which finger: a small number, the same from its first touch to its last, and then free for another.
    pub finger: usize,
    /// What it did.
    pub what: Did,
    /// Where it is, in points from the window's left edge.
    pub x: f64,
    /// Where it is, in points from the window's top edge.
    pub y: f64,
    /// When, by the clock of the frames.
    pub time: Duration,
}

/// What a finger did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// It came down.
    Down,
    /// It moved.
    Move,
    /// It was lifted.
    Up,
    /// The phone took it away, for a gesture of its own or because the app was sent away. Nothing was meant by it.
    Gone,
}

/// A picture is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// When it will be on the display, counted from the window's beginning without the time the app was away. Later
    /// than that of every frame before.
    pub time: Duration,
}
