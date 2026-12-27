//! The scripts of the test ground, played here: what an iPhone's program shows there is to be what is shown here.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;

use masonry::peniko::Blob;
use oxios_uikit::{Did, Edges, Picture, Touch, Window};
use oxios_xilem::{Fonts, Host, Last, Letters};

use crate::counter::Counter;
use script::{Finger, Part, Script, Step};

// The test ground's own reader of scripts, and what it names. The counter prints nothing to be waited for, and is never stopped.
#[expect(dead_code)]
#[path = "../../../crates/oxios-loader/src/system/uikit/script.rs"]
mod script;

#[derive(Clone, Copy)]
struct Device {
    width: f64,
    height: f64,
    scale: f64,
    covered: Insets,
    dark: bool,
    letters: f64,
}

#[derive(Clone, Copy)]
struct Insets {
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
}

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

/// What the display takes for a frame.
const FRAME: Duration = Duration::from_micros(16_667);

/// The app on a phone that is only a script.
struct Run {
    host: Host<Counter>,
    device: Device,
    /// Whether the app is on the screen, and whether it wants a frame.
    shown: bool,
    wanted: bool,
    now: Duration,
    picture: Picture,
    /// The fingers that are down, and where.
    down: Vec<(usize, Point)>,
    /// What was seen, a line for each picture, and what was offered to be shared.
    seen: String,
    shared: Vec<String>,
}

/// The one font that the test ground has, which the app finds there by itself.
fn font() -> Fonts {
    let roboto = include_bytes!("../../../crates/oxios-ground/fonts/Roboto-Regular.ttf");
    Fonts::Only(Blob::new(Arc::new(roboto)))
}

fn window(device: Device) -> Window {
    let covered = device.covered;
    Window {
        width: device.width,
        height: device.height,
        scale: device.scale,
        covered: Edges {
            top: covered.top,
            left: covered.left,
            bottom: covered.bottom,
            right: covered.right,
        },
        dark: device.dark,
        letters: device.letters,
    }
}

impl Run {
    fn new(device: Device, kept: Vec<u8>, last: Option<Last>) -> Run {
        let mut run = Run {
            host: Host::new(kept, last).with_fonts(font()),
            device,
            shown: true,
            wanted: false,
            now: Duration::ZERO,
            picture: Picture::new(1, 1, vec![0; 4]).unwrap(),
            down: Vec::new(),
            seen: String::new(),
            shared: Vec::new(),
        };
        run.lay();
        run
    }

    fn lay(&mut self) {
        let letters = self.device.letters;
        let letters = Letters::of(|size| (f64::from(size) * letters / 17.0) as f32);
        let picture = self.host.window(&window(self.device), letters, self.now);
        self.picture = picture.expect("a window");
    }

    fn wait(&mut self, time: Duration) {
        let until = self.now + time;
        while self.shown && self.now + FRAME < until && (self.wanted || self.host.moving()) {
            self.now += FRAME;
            self.wanted = false;
            if let Some(picture) = self.host.frame(self.now).expect("a frame") {
                self.picture = picture;
            }
        }
        self.now = until;
    }

    fn touch(&mut self, finger: usize, what: Did, at: Point) {
        self.down.retain(|(down, _)| *down != finger);
        if matches!(what, Did::Down | Did::Move) {
            self.down.push((finger, at));
        }
        let touch = Touch {
            finger,
            what,
            x: at.x,
            y: at.y,
            time: self.now,
        };
        self.wanted |= self.host.touch(touch, &window(self.device));
        self.shared.extend(self.host.share());
    }

    /// Whether the app did not end itself.
    fn step(&mut self, step: &Step) -> bool {
        match step {
            Step::Set(set) => {
                self.device = self.device.with(*set);
                if self.shown {
                    self.lay();
                }
            }
            Step::Wait(time) => self.wait(Duration::from_millis(*time)),
            Step::Frames(count) => self.wait(FRAME * (*count as u32 + 1)),
            Step::Touch(finger, what, at) => {
                let what = match what {
                    Finger::Down => Did::Down,
                    Finger::Move => Did::Move,
                    Finger::Up => Did::Up,
                };
                let touch = AssertUnwindSafe(|| self.touch(*finger as usize, what, *at));
                return catch_unwind(touch).is_ok();
            }
            Step::Picture(name) => {
                let clock = match self.host.light_clock() {
                    true => "light",
                    false => "dark",
                };
                let (width, height) = self.picture.size();
                let sum = sum(self.picture.clone());
                self.seen
                    .push_str(&format!("{name} {width}x{height} {clock} {sum}\n"));
            }
            Step::Leave => {
                for (finger, at) in std::mem::take(&mut self.down) {
                    self.touch(finger, Did::Gone, at);
                }
                self.shown = false;
            }
            Step::Back => {
                self.shown = true;
                self.lay();
            }
            Step::End | Step::Crashed | Step::Close => (),
            Step::Copies(_) | Step::Network(_) | Step::Says(_) | Step::Halt(_) => {
                panic!("the counter prints nothing, wants no text and is never stopped")
            }
        }
        true
    }
}

/// FNV-1a, 64 bits, of the pixels, each with 255 for the byte that is not looked at.
fn sum(picture: Picture) -> String {
    let (pixels, _) = picture.into_pixels().into_iter().fold(
        (0xcbf2_9ce4_8422_2325_u64, 0),
        |(sum, at): (u64, usize), byte| {
            let byte = if at % 4 == 3 { 255 } else { byte };
            let sum = (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            (sum, at + 1)
        },
    );
    format!("{pixels:016x}")
}

/// Plays a script, and gives what was seen and what was shared.
fn play(script: &str) -> (String, Vec<String>) {
    let script = Script::read(script).expect("a script");
    let (mut seen, mut shared) = (String::new(), Vec::new());
    let (mut kept, mut last) = (Vec::new(), None);
    for Part { device, steps } in script.parts() {
        let mut run = Run::new(device, std::mem::take(&mut kept), last.take());
        let whole = steps.iter().all(|(_, step)| run.step(step));
        let crashed = matches!(steps.last(), Some((_, Step::Crashed)));
        assert_ne!(
            whole, crashed,
            "the app ends itself where the script says so"
        );
        if crashed {
            // What `oxidroid-ending` makes of the panic.
            last = Some(Last {
                line: "Counter stopped last time: a panic.".to_owned(),
                text: "all of it".to_owned(),
            });
        } else {
            kept = run.host.kept();
        }
        seen.push_str(&run.seen);
        shared.extend(run.shared);
    }
    (seen, shared)
}

#[test]
fn a_day_is_as_it_was() {
    let (seen, shared) = play(include_str!("../day.txt"));
    assert_eq!(shared, ["all of it"]);
    let record = include_str!("../record.txt").replace("\r\n", "\n");
    assert!(seen == record, "seen:\n{seen}and it was to be:\n{record}");
}

/// The record's line for each picture ends with its sum, or with two: `oxi-view`'s own test says why.
#[test]
fn the_taps_are_those_of_the_view_alone() {
    let record = include_str!("../view.txt").lines();
    let sums: Vec<&str> = record
        .filter(|line| line.contains(" ms: rows "))
        .filter_map(|line| line.rsplit(", ").next())
        .collect();
    let (seen, _) = play(include_str!("../taps.txt"));
    assert_eq!(seen.lines().count(), sums.len());
    for (seen, sum) in seen.lines().zip(sums) {
        let (_, seen_sum) = seen.rsplit_once(' ').expect("a sum");
        assert!(
            sum.split(" or ").any(|sum| sum == seen_sum),
            "{seen}: {sum}"
        );
    }
}
