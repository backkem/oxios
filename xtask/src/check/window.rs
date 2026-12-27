//! What is promised of the program `window` and of UIKit's stand-in.

use std::thread;

use oxios_build::Made;
use oxios_ground::{Ground, Image, Picture, Ran, STOPPED, Start};

use crate::{root, words};

/// The script of the whole life of a window, and that of one that is touched and no more.
const DAY: &str = "examples/window/day.txt";
const TOUCH: &str = "programs/mistakes/touch.txt";

/// What `window` must have said after `day.txt`, in this order, whatever comes between.
const STORY: &[&str] = &[
    "  called @application:configurationForConnectingSceneSession:options:",
    "  called @scene:willConnectToSession:options:",
    "  called @sceneWillEnterForeground:",
    "shown: true",
    "active: true",
    "window: 390 by 844 points of 3 pixels; covered 47 0 34 0",
    "-- picture first",
    "touch: finger 0 Down at 100, 200",
    "touch: finger 1 Down at 300.5, 400",
    "touch: finger 0 Move at 110, 210",
    "-- picture touched",
    "touch: finger 0 Up at 110, 210",
    "-- leave",
    "  called @touchesCancelled:withEvent:",
    "touch: finger 1 Gone at 300.5, 400",
    "active: false",
    "shown: false",
    "-- wait 2000",
    "-- back",
    "shown: true",
    "active: true",
    "-- picture back",
    // The first number is free again.
    "touch: finger 0 Down at 5, 5",
    "-- close",
    "shown: false",
    "closed",
    "-- closed, and nothing of the window is held",
];

/// Each mistake `mistakes` can make, and what the run must stop with; the types of a message it finds itself.
const MISTAKES: &[(&str, i32, &str)] = &[
    ("class", STOPPED, "the class UIStackView has no answer yet"),
    (
        "protocol",
        STOPPED,
        "the protocol UITableViewDelegate has no answer yet",
    ),
    ("nothing", STOPPED, "layer is sent to nothing"),
    (
        "early",
        STOPPED,
        "layer is sent to a UIView before it was initialised",
    ),
    (
        "own",
        STOPPED,
        "setContents: is sent to the layer of a view",
    ),
    (
        "open",
        STOPPED,
        "a CATransaction was begun and not committed",
    ),
    (
        "fingers",
        STOPPED,
        "a second finger comes down, and the view takes one at a time",
    ),
    (
        "message",
        STOPPED,
        "the message setHidden: to UIView has no answer yet",
    ),
    (
        "types",
        134,
        "UIView setMultipleTouchEnabled: has the types v@:B and is declared here as v@:q",
    ),
    (
        "method",
        STOPPED,
        "the method touchesBegan:withEvent: of Wrong is of the types v@:, and is called with v@:@@",
    ),
    (
        "misspelt",
        STOPPED,
        "the method layoutSubview of Wrong is one the system does not call",
    ),
    (
        "thread",
        STOPPED,
        "new is sent to UIView on another thread than the first",
    ),
    (
        "released",
        STOPPED,
        "is given an object that was let go: it was of UIView",
    ),
    ("freed", STOPPED, "and an image still has its pixels there"),
    (
        "changed",
        STOPPED,
        "pixels were changed while an image had them",
    ),
    (
        "fades",
        STOPPED,
        "setContents: is sent outside of a transaction without actions",
    ),
    (
        "stretched",
        STOPPED,
        "a picture of 2x2 pixels in a place of [0, 0, 1170, 2532] on 1170x2532 would be stretched",
    ),
];

pub fn run(ground: &Ground, window: &Made, mistakes: &Made) -> Result<(), String> {
    let script = [DAY, TOUCH].map(|script| root().join(script));
    let [day_long, touched] = &script;
    let image = super::image(ground, window, &[day_long])?;
    let wrong = super::image(ground, mistakes, &[touched])?;
    let bare = [
        ("app/mistakes".to_owned(), mistakes.built.file.clone()),
        ("touch.txt".to_owned(), touched.clone()),
    ];
    let bare = ground.pack("no-info", &bare).map_err(words)?;
    // Each run is a process of its own, so they go side by side.
    thread::scope(|scope| {
        let days =
            [(); 2].map(|()| scope.spawn(|| start(ground, &image, "window", "/day.txt", &[])));
        let mistakes: Vec<_> = MISTAKES
            .iter()
            .map(|mistake| (mistake, scope.spawn(|| touch(ground, &wrong, &[mistake.0]))))
            .collect();
        let no_scene = scope.spawn(|| touch(ground, &bare, &[]));

        let days = days.map(|day| day.join().map_err(|_| "a run panicked".to_owned())?);
        let [one, other] = days;
        let (one, other) = (one?, other?);
        println!("window: {}", day(&one)?);
        if (&one.output, &one.pictures, one.instructions)
            != (&other.output, &other.pictures, other.instructions)
        {
            return Err("two runs of window were not the same".to_owned());
        }
        println!(
            "window: a second time the same record, pictures and {} instructions; {other}",
            other.instructions
        );
        for ((name, exit, words), run) in mistakes {
            stopped(name, run.join(), *exit, words)?;
        }
        let words = "/app/Info.plist: No such file or directory";
        stopped("no Info.plist", no_scene.join(), STOPPED, words)
    })
}

fn touch(ground: &Ground, image: &Image, args: &[&str]) -> Result<Ran, String> {
    start(ground, image, "mistakes", "/touch.txt", args)
}

fn start(
    ground: &Ground,
    image: &Image,
    program: &str,
    script: &str,
    args: &[&str],
) -> Result<Ran, String> {
    let start = Start {
        program: &format!("/app/{program}"),
        script: Some(script),
        args,
    };
    ground.run(image, start).map_err(words)
}

/// The run was stopped, and for that reason.
fn stopped(
    name: &str,
    ran: thread::Result<Result<Ran, String>>,
    exit: i32,
    words: &str,
) -> Result<(), String> {
    let ran = ran.map_err(|_| "a run panicked".to_owned())??;
    if ran.exit != exit || !ran.errors.contains(words) {
        return Err(format!("{name} was not stopped by `{words}`: {ran:#?}"));
    }
    println!("mistake: {name}: {words}");
    Ok(())
}

/// The record of a whole life is what it must be.
fn day(ran: &Ran) -> Result<String, String> {
    if ran.exit != 0 || !ran.errors.is_empty() {
        return Err(format!("window did not end well: {ran:#?}"));
    }
    let mut lines = ran.output.lines();
    for wanted in STORY {
        if !lines.any(|line| line == *wanted) {
            let all = &ran.output;
            return Err(format!(
                "window did not say `{wanted}` in its place:\n{all}"
            ));
        }
    }
    let frames = frames(&ran.output)?;
    pictures(&ran.output, &ran.pictures)?;
    Ok(format!(
        "as it was to be, {frames} frames, each later than the one before by whole frames of the display, two seconds \
         away a pause; pictures of one colour, that of the last frame; {ran}"
    ))
}

/// The frames' times are the display's, in order, none twice, and being away is no time.
fn frames(output: &str) -> Result<usize, String> {
    let mut times: Vec<f64> = Vec::new();
    let mut away = 0;
    for line in output.lines() {
        if line == "-- back" {
            away = times.len();
        }
        if let Some(line) = line.strip_prefix("frame: at ") {
            let time = line.split(' ').next().and_then(|time| time.parse().ok());
            times.push(time.ok_or_else(|| format!("`{line}` says no time"))?);
        }
    }
    if away < 5 || times.len() < away + 3 {
        return Err(format!(
            "too few frames, {away} of {} before leaving",
            times.len()
        ));
    }
    for (at, pair) in times.windows(2).enumerate() {
        let frames = (pair[1] - pair[0]) * 60.0 / 1e6;
        // The step over the pause is what was left of the time on either side of it, and no whole frame.
        let right = if at + 1 == away {
            frames > 0.0 && frames < 4.0
        } else {
            (frames - frames.round()).abs() < 0.01 && (1.0..=3.0).contains(&frames.round())
        };
        if !right {
            return Err(format!(
                "from the frame at {} us to that at {} us are {frames} frames of the display",
                pair[0], pair[1]
            ));
        }
    }
    Ok(times.len())
}

/// Each picture is of one colour: that of the last frame before it.
fn pictures(output: &str, pictures: &[Picture]) -> Result<(), String> {
    let mut pictures = pictures.iter();
    let mut last = [0u8; 3];
    for line in output.lines() {
        if let Some((_, colour)) = line.split_once(" us, red ") {
            let parts = colour.split_once(", blue ");
            let parts = parts.and_then(|(red, blue)| Some((red.parse().ok()?, blue.parse().ok()?)));
            let (red, blue) = parts.ok_or_else(|| format!("`{line}` says no colour"))?;
            last = [red, 96, blue];
        }
        let Some(name) = line.strip_prefix("-- picture ") else {
            continue;
        };
        let wanted = (name, (1170, 2532), vec![(1170 * 2532, last)]);
        let found = pictures.next();
        let found = found.map(|p| (p.name.as_str(), p.size, p.runs.clone()));
        if found.as_ref() != Some(&wanted) {
            return Err(format!("the picture is {found:?} and was to be {wanted:?}"));
        }
    }
    Ok(())
}
