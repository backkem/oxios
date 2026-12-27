//! The thread and its window.

use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::sockets::Sockets;
use oxios_uikit::{Frame, Life, Picture, Screen, Window};

static COUNT: AtomicU32 = AtomicU32::new(0);

/// Hands over to UIKit.
pub fn run() -> ! {
    thread::spawn(|| {
        let mut last = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(100));
            let now = Instant::now();
            let tenths = (now - last).as_millis() / 100;
            last = now;
            let count = COUNT.fetch_add(1, Ordering::AcqRel) + 1;
            println!("counted: {count}, after {tenths} tenths of a second");
            oxios_uikit::news();
        }
    });
    oxios_uikit::run(|| Box::new(Told(Sockets::new().expect("sockets"))))
}

struct Told(Sockets);

impl Life for Told {
    fn window(&mut self, screen: &Screen, window: Window) {
        let (width, height) = window.pixels();
        let picture = Picture::new(width, height, vec![255; width * height * 4]);
        screen.show(picture.expect("as many pixels"));
    }

    fn frame(&mut self, _screen: &Screen, _frame: Frame) {}

    fn shown(&mut self, _screen: &Screen, shown: bool) {
        println!("shown: {shown}, and copied is {:?}", oxios_uikit::copied());
        println!("sent: {}", self.0.tries());
    }

    fn news(&mut self, _screen: &Screen) {
        println!("told: {}", COUNT.load(Ordering::Acquire));
    }
}
