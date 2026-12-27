//! What happens to an app: a text, a line for each thing.
//!
//! ```text
//! # A comment. The first line says what phone it is: points, the pixels of one, and what is covered at the top, the
//! # left, the bottom and the right.
//! screen 390 844 3 covered 47 0 34 0
//! night                    the person has the phone dark; right after the first line: from the start
//! day                      and light again, as it is unless something else is said
//! letters 23               the person has letters of 17 points so large
//! wait 100                 so many milliseconds pass
//! copies a text            the person copies this, in the app or elsewhere
//! network gone             the phone has no network: what the app sends goes nowhere, and nothing comes
//! network there            and has one again
//! says booted node         time passes until the app has printed this since it was last waited for so; ten minutes at most
//! frames 5                 the display shows so many frames of the app, however long the app takes for them
//! touch 1 down 100 200     finger 1 comes down there, in points
//! touch 1 move 110 200
//! touch 1 up 110 200
//! picture before           what is on the screen, to a file of that name
//! screen 844 390 3 covered 0 47 21 47
//!                          the person turns the phone
//! leave                    the person goes to another app
//! halt 30000               the phone stops the app, which is away, for so many milliseconds: no thread of it runs
//! back
//! end                      the phone ends the app, which is away, to have its memory; then the person starts it again
//! crashed                  the app has ended itself by now; then the person starts it again
//! close                    the person closes the app, which ends the run; so does the script's end, without a word
//! ```
//!
//! After `end` and `crashed` it is another process: the lines between two of them are a part of the script.

use super::{Device, Insets, Point};

/// A script, read.
pub struct Script {
    /// The phone at the start.
    device: Device,
    steps: Vec<(String, Step)>,
}

/// What happens to one process of the app.
pub struct Part<'a> {
    /// The phone when it starts.
    pub device: Device,
    pub steps: &'a [(String, Step)],
}

pub enum Step {
    /// The phone is another now, in what the person can change of it.
    Set(Set),
    Wait(u64),
    Frames(u64),
    Touch(u32, Finger, Point),
    Picture(String),
    Copies(String),
    Says(String),
    Network(bool),
    Leave,
    Halt(u64),
    Back,
    End,
    Crashed,
    Close,
}

/// What a person does to a phone.
#[derive(Clone, Copy)]
pub enum Set {
    Screen(Device),
    Dark(bool),
    Letters(f64),
}

impl Device {
    /// The phone after `set`.
    pub fn with(self, set: Set) -> Device {
        match set {
            Set::Screen(screen) => Device {
                dark: self.dark,
                letters: self.letters,
                ..screen
            },
            Set::Dark(dark) => Device { dark, ..self },
            Set::Letters(letters) => Device { letters, ..self },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Finger {
    Down,
    Move,
    Up,
}

impl Script {
    /// Reads `text`, or says which line is none.
    pub fn read(text: &str) -> Result<Script, String> {
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        let first = lines.next().unwrap_or_default();
        let device = device(first).ok_or_else(|| format!("`{first}` says no screen"))?;
        let steps = lines.map(|line| match step(line) {
            Some(step) => Ok((line.to_owned(), step)),
            None => Err(format!("`{line}` is no line of a script")),
        });
        Ok(Script {
            device,
            steps: steps.collect::<Result<_, _>>()?,
        })
    }

    /// Whether anything is waited for that the app prints.
    pub fn listens(&self) -> bool {
        self.steps
            .iter()
            .any(|(_, step)| matches!(step, Step::Says(_)))
    }

    /// The parts, one after the other, each with the line that ends it.
    pub fn parts(&self) -> Vec<Part<'_>> {
        let ends = |(_, step): &(String, Step)| matches!(step, Step::End | Step::Crashed);
        let mut device = self.device;
        let parts = self.steps.split_inclusive(ends).map(|mut steps| {
            // What is set before anything else happens is so from the start.
            while let Some(((_, Step::Set(set)), rest)) = steps.split_first() {
                (device, steps) = (device.with(*set), rest);
            }
            let start = device;
            for (_, step) in steps {
                if let Step::Set(set) = step {
                    device = device.with(*set);
                }
            }
            Part {
                device: start,
                steps,
            }
        });
        let parts: Vec<Part> = parts.collect();
        if parts.is_empty() {
            return vec![Part { device, steps: &[] }];
        }
        parts
    }
}

fn device(line: &str) -> Option<Device> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let ["screen", width, height, scale, "covered", edges @ ..] = words.as_slice() else {
        return None;
    };
    let edges: Vec<f64> = edges
        .iter()
        .map(|edge| number(edge))
        .collect::<Option<_>>()?;
    let &[top, left, bottom, right] = edges.as_slice() else {
        return None;
    };
    Some(Device {
        width: number(width)?,
        height: number(height)?,
        scale: number(scale)?,
        covered: Insets {
            top,
            left,
            bottom,
            right,
        },
        dark: false,
        letters: 17.0,
    })
}

fn step(line: &str) -> Option<Step> {
    let words: Vec<&str> = line.split_whitespace().collect();
    Some(match words.as_slice() {
        ["screen", ..] => Step::Set(Set::Screen(device(line)?)),
        ["night"] => Step::Set(Set::Dark(true)),
        ["day"] => Step::Set(Set::Dark(false)),
        ["letters", size] => Step::Set(Set::Letters(number(size)?)),
        ["wait", time] => Step::Wait(time.parse().ok()?),
        ["frames", count] => Step::Frames(count.parse().ok()?),
        ["touch", finger, what, x, y] => {
            let what = match *what {
                "down" => Finger::Down,
                "move" => Finger::Move,
                "up" => Finger::Up,
                _ => return None,
            };
            let at = Point {
                x: number(x)?,
                y: number(y)?,
            };
            Step::Touch(finger.parse().ok()?, what, at)
        }
        ["picture", name] => Step::Picture((*name).to_owned()),
        ["copies", ..] => Step::Copies(line.strip_prefix("copies ")?.trim().to_owned()),
        ["says", ..] => Step::Says(line.strip_prefix("says ")?.trim().to_owned()),
        ["network", "gone"] => Step::Network(false),
        ["network", "there"] => Step::Network(true),
        ["leave"] => Step::Leave,
        ["halt", time] => Step::Halt(time.parse().ok()?),
        ["back"] => Step::Back,
        ["end"] => Step::End,
        ["crashed"] => Step::Crashed,
        ["close"] => Step::Close,
        _ => return None,
    })
}

/// A size or a place, never less than nothing.
fn number(word: &str) -> Option<f64> {
    let number = word.parse::<f64>().ok()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}
