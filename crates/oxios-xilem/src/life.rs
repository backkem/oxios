//! The app in its window on a phone.

use std::path::{Path, PathBuf};

use oxi_view::Letters;
use oxios_uikit::{Frame, Life, Screen, Touch, Window};

use crate::{App, Build, Host};

/// What an app that is away has kept, in its directory. The file is there only as long as the app is away: whatever ends
/// it on the screen has it begin afresh.
const KEPT: &str = "kept";

/// Runs the app. For a program's `main`, and never back. Which build it is is said where it tells of a crash.
pub fn run<A: App>(build: Build) -> ! {
    // Before anything else, so that a panic of its beginning is kept too.
    if let Some(dir) = directory() {
        oxidroid_ending::keep(&dir, build);
    }
    oxios_uikit::run(move || Box::new(Shell::<A>::new(build)))
}

/// Without one an app runs all the same, and keeps nothing.
fn directory() -> Option<PathBuf> {
    match oxios_uikit::directory() {
        Ok(dir) => Some(dir),
        Err(why) => {
            eprintln!("no directory for the app's files: {why}");
            None
        }
    }
}

struct Shell<A: App> {
    host: Host<A>,
    directory: Option<PathBuf>,
}

impl<A: App> Shell<A> {
    fn new(build: Build) -> Shell<A> {
        let directory = directory();
        let kept = directory.as_deref().map(take).unwrap_or_default();
        let last = directory
            .as_deref()
            .and_then(|dir| oxidroid_ending::tell(dir, build, &[], &[]));
        Shell {
            host: Host::new(kept, last),
            directory,
        }
    }

    /// After whatever may have changed the view.
    fn after(&mut self, screen: &Screen, wanted: bool) {
        screen.clock(self.host.light_clock());
        if let Some(text) = self.host.share() {
            screen.share(&text);
        }
        if wanted || self.host.moving() {
            screen.ask_frame();
        }
    }
}

/// What was kept, once.
fn take(dir: &Path) -> Vec<u8> {
    let file = dir.join(KEPT);
    let kept = std::fs::read(&file).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    kept
}

impl<A: App> Life for Shell<A> {
    fn window(&mut self, screen: &Screen, window: Window) {
        let letters = Letters::of(|size| screen.letters(f64::from(size)) as f32);
        match self.host.window(&window, letters, screen.now()) {
            Ok(picture) => screen.show(picture),
            Err(why) => panic!("the window cannot be drawn: {why}"),
        }
        self.after(screen, false);
    }

    fn frame(&mut self, screen: &Screen, frame: Frame) {
        match self.host.frame(frame.time) {
            Ok(Some(picture)) => screen.show(picture),
            Ok(None) => (),
            Err(why) => panic!("a frame cannot be drawn: {why}"),
        }
        self.after(screen, false);
    }

    fn touch(&mut self, screen: &Screen, touch: Touch) {
        if let Some(window) = screen.window() {
            let wanted = self.host.touch(touch, &window);
            self.after(screen, wanted);
        }
    }

    fn shown(&mut self, _screen: &Screen, shown: bool) {
        let Some(dir) = &self.directory else {
            return;
        };
        if shown {
            take(dir);
            return;
        }
        // Not written: it begins afresh, which is no harm.
        let kept = self.host.kept();
        if !kept.is_empty() {
            let _ = std::fs::write(dir.join(KEPT), kept);
        }
    }

    fn active(&mut self, screen: &Screen, active: bool) {
        let wanted = self.host.active(active);
        self.after(screen, wanted);
    }

    fn news(&mut self, screen: &Screen) {
        let wanted = self.host.news();
        self.after(screen, wanted);
    }
}
