//! A window that, at the first touch, makes the mistake its argument names (`mistakes`). `cargo xtask check` has the test
//! ground stop at each.

#[cfg(target_os = "ios")]
mod mistakes;

fn main() {
    #[cfg(target_os = "ios")]
    window::run();
}

#[cfg(target_os = "ios")]
mod window {
    use oxios_uikit::{Frame, Life, Picture, Screen, Touch, Window};

    use crate::mistakes;

    pub fn run() -> ! {
        oxios_uikit::run(|| {
            Box::new(Wrong {
                size: None,
                mistake: std::env::args().nth(1),
            })
        })
    }

    struct Wrong {
        size: Option<(usize, usize)>,
        mistake: Option<String>,
    }

    impl Life for Wrong {
        fn window(&mut self, screen: &Screen, window: Window) {
            self.size = Some(window.pixels());
            screen.ask_frame();
        }

        fn frame(&mut self, screen: &Screen, _: Frame) {
            if let Some((width, height)) = self.size {
                let picture = Picture::new(width, height, [0, 96, 0, 255].repeat(width * height));
                screen.show(picture.expect("as many pixels"));
                screen.ask_frame();
            }
        }

        fn touch(&mut self, screen: &Screen, _: Touch) {
            match self.mistake.take().as_deref() {
                // A picture that is not as large as the window.
                Some("stretched") => self.size = Some((2, 2)),
                Some(other) => mistakes::make(other, screen),
                None => {}
            }
        }
    }
}
