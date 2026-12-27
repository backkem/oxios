//! An iPhone app whose screen is a [Xilem](https://docs.rs/xilem_masonry) view.
//!
//! ```ignore
//! impl oxi_view::App for Counter { /* how it looks, and what is on the screen */ }
//! impl oxios_xilem::App for Counter { /* its name, how it begins, what it keeps */ }
//!
//! fn main() {
//!     oxios_xilem::run::<Counter>()
//! }
//! ```
//!
//! What a person expects of any app is done here, and the app need not know of it:
//!
//! - The phone turned, dark or light, its letters larger, its camera and its clock over the window: the view is told
//!   ([`oxi_view::Device`]) and drawn anew, at once, so that nobody sees the old picture stretched.
//! - The clock is light over a dark ground and dark over a light one, as the app's look says of it.
//! - What the app keeps ([`App::kept`]) is there when it comes back after the phone has ended it out of sight. After a
//!   crash it begins afresh: what it kept may be the reason.
//! - A panic is told at the next start, on a card with a way to share the whole of it. What ends an app otherwise, a
//!   fault in memory or the phone itself, is not known here: iOS has reports of its own for that.
//! - Nothing is drawn while nothing moves.
//!
//! The first finger is the view's, and others are not heard. There is no tick under a finger, no keyboard, and nothing for
//! those who have the screen read to them, yet; [`oxi_view::Device::still`] is always false.
//!
//! [`Host`] does all of this and knows nothing of iOS, so that an app's pictures can be held on any system; `run` puts it
//! into a window.

#![forbid(unsafe_code)]

mod host;
#[cfg(target_os = "ios")]
mod life;

use oxi_view::{Device, Fonts};
pub use oxidroid_ending::{Build, Last};

pub use host::Host;
#[cfg(target_os = "ios")]
pub use life::run;

/// There is news for the app, from whatever thread has it: `oxi_view::App::news` is called soon, on the app's own. An app
/// that is not begun yet finds what there is when it is. Elsewhere than on a phone nobody waits for it.
pub fn changed() {
    #[cfg(target_os = "ios")]
    oxios_uikit::news();
}

/// An app: beyond what is on its screen, what it is called, how it begins and what it keeps.
pub trait App: oxi_view::App {
    /// Which build it is: a crash is told by it.
    const BUILD: Build;

    /// What its words are drawn with: the phone's fonts, unless it brings its own. An app that leaves this as it is does not link
    /// yet: to look for them takes functions that are on no list of `oxios-link`.
    fn fonts() -> Fonts {
        Fonts::System
    }

    /// Begins it. `kept` is what [`App::kept`] gave when the phone ended it out of sight, or nothing. It may be from
    /// an earlier build.
    fn begin(kept: &[u8], device: &Device) -> Self;

    /// What it is to have again if the phone ends it. Asked for each time the person goes elsewhere.
    fn kept(&self) -> Vec<u8> {
        Vec::new()
    }
}
