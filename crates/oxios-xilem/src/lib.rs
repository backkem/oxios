//! An iPhone app whose screen is a [Xilem](https://docs.rs/xilem_masonry) view.
//!
//! An app is a plain value that says what is on the screen ([`App`]), and [`app!`] is its `main`:
//!
//! ```
//! use oxios_xilem::{App, Device, Plain};
//! use xilem_masonry::WidgetView;
//! use xilem_masonry::view::text_button;
//!
//! struct Lamp { on: bool }
//!
//! impl App for Lamp {
//!     type Look = Plain;
//!
//!     fn begin(_: &[u8], _: &Device) -> Lamp {
//!         Lamp { on: false }
//!     }
//!
//!     fn view(&mut self) -> impl WidgetView<Lamp> + use<> {
//!         text_button(if self.on { "Off" } else { "On" }, |lamp: &mut Lamp| lamp.on = !lamp.on)
//!     }
//! }
//!
//! oxios_xilem::app!(Lamp);
//! ```
//!
//! What a person expects of any app is done here, and the app need not know of it:
//!
//! - The phone turned, dark or light, its letters larger, its camera and its clock over the window: the view is told
//!   ([`Device`]) and drawn anew, at once, so that nobody sees the old picture stretched.
//! - The clock is light over a dark ground and dark over a light one, as the app's [`Look`] says of it.
//! - What the app keeps ([`App::kept`]) is there when it comes back after the phone has ended it out of sight. After a
//!   crash it begins afresh: what it kept may be the reason.
//! - A panic is told at the next start, on a card with a way to share the whole of it. What ends an app otherwise, a
//!   fault in memory or the phone itself, is not known here: iOS has reports of its own for that.
//! - Nothing is drawn while nothing moves.
//!
//! The first finger is the view's, and others are not heard. There is no tick under a finger, no keyboard, and nothing for
//! those who have the screen read to them, yet; [`Device::still`] is always false.
//!
//! [`Host`] does all of this and knows nothing of iOS, so that an app's pictures can be held on any system; [`run`] puts it
//! into a window.

#![forbid(unsafe_code)]

mod host;
#[cfg(target_os = "ios")]
mod life;

use xilem_masonry::WidgetView;

pub use oxi_view::{Device, Fonts, Insets, LetGo, Letters, Look, Plain, Scroll, Size, Wheel};
pub use oxidroid_ending::{Build, Last};

pub use host::Host;
#[cfg(target_os = "ios")]
pub use life::run;

/// Runs the app. For a program's `main`, and never back. Which build it is is said where it tells of a crash.
///
/// Elsewhere than on a phone it says that it is for one.
#[cfg(not(target_os = "ios"))]
pub fn run<A: App>(build: Build) -> ! {
    // As a phone would come to use it, so that nothing of an app seems unused where it cannot run.
    let _: fn(Vec<u8>, Option<Last>) -> Host<A> = Host::new;
    eprintln!(
        "{0} is for an iPhone. To run it here: `cargo oxios run -p {0} --script <what happens to it>`",
        build.name
    );
    std::process::exit(1)
}

/// The `main` of an app. Its name and its version, where it tells of a crash, are its package's.
///
/// An app that has more to say there, or something to do before it runs, writes its `main` itself and calls [`run`].
#[macro_export]
macro_rules! app {
    ($app:ty) => {
        fn main() {
            $crate::run::<$app>($crate::Build {
                name: env!("CARGO_PKG_NAME"),
                version: env!("CARGO_PKG_VERSION"),
                commit: "a build by hand",
            })
        }
    };
}

/// There is news for the app, from whatever thread has it: [`App::news`] is called soon, on the app's own. An app
/// that is not begun yet finds what there is when it is. Elsewhere than on a phone nobody waits for it.
pub fn changed() {
    #[cfg(target_os = "ios")]
    oxios_uikit::news();
}

/// An app. It must say its look, how it begins and what is on the screen; the rest has the answer of an app of one
/// screen to which nothing happens by itself.
pub trait App: Sized + 'static {
    /// How it looks: [`Plain`], for one that has no look of its own.
    type Look: Look;

    /// Begins it. `kept` is what [`App::kept`] gave when the phone ended it out of sight, or nothing. It may be from
    /// an earlier build.
    fn begin(kept: &[u8], device: &Device) -> Self;

    /// What is on the screen, over the whole window: to leave [`Device::insets`] free is the app's.
    fn view(&mut self) -> impl WidgetView<Self> + use<Self>;

    /// What it is to have again if the phone ends it. Asked for each time the person goes elsewhere.
    fn kept(&self) -> Vec<u8> {
        Vec::new()
    }

    /// What its words are drawn with: the phone's fonts, unless it brings its own.
    fn fonts() -> Fonts {
        Fonts::System
    }

    /// The person has set the phone otherwise, or turned it. The app keeps of it what it draws with.
    fn device(&mut self, _device: &Device) {}

    /// What it is drawn with now. The card that tells of a crash is drawn with it too.
    fn theme(&self, device: &Device) -> <Self::Look as Look>::Theme {
        Self::Look::theme(device)
    }

    /// The window has come, or has another size.
    fn window(&mut self, _window: Option<Size>) {}

    /// A finger let go what it scrolled. For an app that looks into its fingers: the view is not made again.
    fn let_go(&mut self, _how: LetGo) {}

    /// Another thread has said that there is news ([`changed`]): the app takes what there is.
    fn news(&mut self) {}
}
