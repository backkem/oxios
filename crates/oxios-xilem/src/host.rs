//! What goes between a phone's window and a Xilem view, on any system.

use std::time::Duration;

use oxi_view::raster::Way;
use oxi_view::{Device, Insets, Letters, Look, Touch, Ui, Wants};
use oxios_uikit::{Did, Picture, Window};

use crate::{App, Last};

/// Four cores draw, and only what has changed: every iPhone that iOS 17 is for has six.
const WAY: Way = Way {
    threads: 4,
    changed_only: true,
};

/// An app in its window: what happens to it goes in, and pictures come out.
///
/// The first thing that happens is [`Host::window`]. Before it there is no app, and nothing else does anything.
#[derive(Debug)]
pub struct Host<A: App> {
    ui: Option<Ui<A>>,
    /// What the app kept, and how it last ended, until it begins.
    kept: Vec<u8>,
    last: Option<Last>,
    /// All that is to be shared of how it ended.
    told: Option<String>,
    device: Option<Device>,
    /// The finger that the view hears.
    finger: Option<usize>,
    /// The latest time that the view was told. A touch may be of a time before that of the frame that was drawn last,
    /// which is the time when it is seen.
    now: Duration,
}

impl<A: App> Host<A> {
    /// The app that `kept` this, and `last` ended so, if there is something to tell.
    pub fn new(kept: Vec<u8>, last: Option<Last>) -> Host<A> {
        Host {
            ui: None,
            kept,
            last,
            told: None,
            device: None,
            finger: None,
            now: Duration::ZERO,
        }
    }

    /// The window is there, or is another one, `now`: what is to be seen in it.
    ///
    /// # Errors
    ///
    /// If the view cannot be drawn.
    pub fn window(
        &mut self,
        window: &Window,
        letters: Letters,
        now: Duration,
    ) -> Result<Picture, String> {
        let covered = window.covered;
        let device = Device {
            insets: Insets {
                left: covered.left,
                top: covered.top,
                right: covered.right,
                bottom: covered.bottom,
            },
            dark: window.dark,
            letters,
            still: false,
        };
        let (width, height) = window.pixels();
        let pixels = |size| u32::try_from(size).map_err(|_| "the window is too large");
        let size = (pixels(width)?, pixels(height)?);
        match &mut self.ui {
            None => {
                let app = A::begin(&std::mem::take(&mut self.kept), &device);
                let way = |_: &A, _| WAY;
                let mut ui = Ui::new(app, device, size, window.scale, A::fonts(), way)?;
                if let Some(last) = self.last.take() {
                    let _ = ui.tell_ended(last.line);
                    self.told = Some(last.text);
                }
                self.ui = Some(ui);
            }
            Some(ui) => {
                if ui.window() != size {
                    let _ = ui.resize(size.0, size.1)?;
                }
                if self.device != Some(device) {
                    let _ = ui.device(device);
                }
            }
        }
        self.device = Some(device);
        let laid = oxi_view::Size {
            width: size.0,
            height: size.1,
            scale: window.scale,
        };
        if let Some(ui) = &mut self.ui {
            let _ = ui.laid(Some(laid));
        }
        self.frame(now)?;
        self.picture().ok_or_else(|| "no picture".to_owned())
    }

    /// The frame that is seen at `time`: a picture, if anything is another than in the last one.
    ///
    /// # Errors
    ///
    /// If the view cannot be drawn.
    pub fn frame(&mut self, time: Duration) -> Result<Option<Picture>, String> {
        let now = self.later(time);
        let Some(ui) = &mut self.ui else {
            return Ok(None);
        };
        let _ = ui.timers(now);
        let rows = ui.draw(now)?;
        Ok(rows.and_then(|_| self.picture()))
    }

    /// A finger did something, in a window with `window`'s scale. Whether a frame is wanted.
    pub fn touch(&mut self, touch: oxios_uikit::Touch, window: &Window) -> bool {
        if touch.what == Did::Down && self.finger.is_none() {
            self.finger = Some(touch.finger);
        }
        if self.finger != Some(touch.finger) {
            return false;
        }
        let (x, y) = (touch.x * window.scale, touch.y * window.scale);
        let did = match touch.what {
            Did::Down => Touch::Down(x, y),
            Did::Move => Touch::Move(x, y),
            Did::Up => Touch::Up(x, y),
            Did::Gone => Touch::Cancel,
        };
        if matches!(touch.what, Did::Up | Did::Gone) {
            self.finger = None;
        }
        let now = self.later(touch.time);
        self.does(|ui| ui.touch(did, now))
    }

    /// The person uses the app now, or something above it. Whether a frame is wanted.
    pub fn active(&mut self, active: bool) -> bool {
        self.does(|ui| ui.focus(active))
    }

    /// There is news for the app. Whether a frame is wanted.
    pub fn news(&mut self) -> bool {
        self.does(Ui::news)
    }

    /// Whether something moves by itself, or waits for its time.
    pub fn moving(&self) -> bool {
        let now = self.now;
        self.ui
            .as_ref()
            .is_some_and(|ui| ui.moving() || ui.next_timer(now).is_some())
    }

    /// Whether what the phone writes over the window is to be light.
    pub fn light_clock(&self) -> bool {
        match (&self.ui, &self.device) {
            (Some(ui), Some(device)) => !A::Look::light(&ui.app().theme(device)),
            _ => false,
        }
    }

    /// A text that the person wants to share, once.
    pub fn share(&mut self) -> Option<String> {
        let wanted = self.ui.as_mut().is_some_and(Ui::take_share);
        self.told.clone().filter(|_| wanted)
    }

    /// What the app is to have again if the phone ends it now.
    pub fn kept(&self) -> Vec<u8> {
        self.ui.as_ref().map_or_else(Vec::new, |ui| ui.app().kept())
    }

    /// The view, for one who looks for something in it.
    pub fn ui(&self) -> Option<&Ui<A>> {
        self.ui.as_ref()
    }

    fn does(&mut self, what: impl FnOnce(&mut Ui<A>) -> Wants) -> bool {
        self.ui.as_mut().is_some_and(|ui| what(ui).frame)
    }

    fn later(&mut self, time: Duration) -> Duration {
        self.now = self.now.max(time);
        self.now
    }

    /// The pixels as they are.
    fn picture(&self) -> Option<Picture> {
        let ui = self.ui.as_ref()?;
        let (width, height) = ui.window();
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for row in 0..height {
            pixels.extend_from_slice(ui.pixels().row(row));
        }
        Picture::new(width as usize, height as usize, pixels).ok()
    }
}
