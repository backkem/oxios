//! What the window does.

use oxios_objc::record;
use oxios_uikit::{Did, Frame, Life, Picture, Screen, Touch, Window};

/// Hands over to UIKit.
pub fn run() -> ! {
    record::to(|line| println!("  {line}"));
    oxios_uikit::run(|| {
        Box::new(Colour {
            size: None,
            fingers: 0,
        })
    })
}

struct Colour {
    size: Option<(usize, usize)>,
    fingers: usize,
}

impl Life for Colour {
    fn window(&mut self, screen: &Screen, window: Window) {
        let Window {
            width,
            height,
            scale,
            covered,
            ..
        } = window;
        println!(
            "window: {width} by {height} points of {scale} pixels; covered {} {} {} {}",
            covered.top, covered.left, covered.bottom, covered.right
        );
        self.size = Some(window.pixels());
        screen.ask_frame();
    }

    fn frame(&mut self, screen: &Screen, frame: Frame) {
        let Some((width, height)) = self.size else {
            return;
        };
        // Two milliseconds are one step of blue: by the picture alone one sees what time it was made for.
        let moved = (frame.time.as_millis() / 2 % 256) as u8;
        let colour = if self.fingers == 0 {
            [0, 96, moved, 255]
        } else {
            [224, 96, moved, 255]
        };
        println!(
            "frame: at {} us, red {}, blue {moved}",
            frame.time.as_micros(),
            colour[0]
        );
        let picture = Picture::new(width, height, colour.repeat(width * height));
        screen.show(picture.expect("as many pixels"));
        screen.ask_frame();
    }

    fn touch(&mut self, _screen: &Screen, touch: Touch) {
        println!(
            "touch: finger {} {:?} at {}, {}",
            touch.finger, touch.what, touch.x, touch.y
        );
        match touch.what {
            Did::Down => self.fingers += 1,
            Did::Up | Did::Gone => self.fingers -= 1,
            Did::Move => (),
        }
    }

    fn shown(&mut self, _screen: &Screen, shown: bool) {
        println!("shown: {shown}");
    }

    fn active(&mut self, _screen: &Screen, active: bool) {
        println!("active: {active}");
    }

    fn closed(&mut self) {
        println!("closed");
    }
}
