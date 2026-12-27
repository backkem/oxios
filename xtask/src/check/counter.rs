//! `examples/counter`: an app with a Xilem view, through all that a person does to a phone.
//!
//! Its pictures are held against two records: the one that `oxi-view` keeps of its own test, for the same taps (`view.txt`), and the
//! example's own, which a test of the example holds on this PC (`cargo test --release -p counter`).

use std::thread;

use oxios_build::Made;
use oxios_ground::{Ground, Image, Picture, Ran, Start};

use crate::{root, text, words};

/// What was offered to be shared, once, after the panic.
const TOLD: &[&str] = &[
    "-- crashed\n",
    "-- offered to be shared: Counter stopped last time: a panic.\n",
    ": it was asked to fall at three\n",
];

pub fn run(ground: &Ground, counter: &Made) -> Result<(), String> {
    let example = root().join("examples/counter");
    let scripts = ["taps.txt", "day.txt"].map(|script| example.join(script));
    let [taps, day] = &scripts;
    let image = super::image(ground, counter, &[taps, day])?;
    let start = |script, args| start(ground, &image, script, args);
    let (taps, days) = thread::scope(|scope| {
        let taps = scope.spawn(|| start("/taps.txt", &[]));
        let days = [(); 2].map(|()| scope.spawn(|| start("/day.txt", &["fall"])));
        (taps.join(), days.map(|day| day.join()))
    });
    let ended = |ran: thread::Result<Result<Ran, String>>| {
        ran.map_err(|_| "a run panicked".to_owned()).flatten()
    };

    let taps = ended(taps)?;
    let record = text(&example.join("view.txt"))?;
    let sums: Vec<&str> = record
        .lines()
        .filter(|line| line.contains(" ms: rows "))
        .filter_map(|line| line.rsplit(", ").next())
        .collect();
    let seen: Vec<String> = taps.pictures.iter().map(sum).collect();
    let same = |(seen, sums): (&String, &&str)| sums.split(" or ").any(|sum| sum == seen);
    if !taps.errors.is_empty() || seen.len() != sums.len() || !seen.iter().zip(&sums).all(same) {
        return Err(format!(
            "the taps show {seen:?}, and the view alone {sums:?}: {}",
            said(&taps)
        ));
    }
    println!(
        "taps: {} pictures, those of the view alone; {taps}",
        seen.len()
    );

    let [one, other] = days.map(ended);
    let (one, other) = (one?, other?);
    let seen = seen_in(&one)?;
    let record = text(&example.join("record.txt"))?.replace("\r\n", "\n");
    if seen != record {
        return Err(format!(
            "the day shows\n{seen}and was to show\n{record}{}",
            said(&one)
        ));
    }
    let mut rest = one.output.as_str();
    for told in TOLD {
        let after = rest.split_once(told).map(|(_, after)| after);
        rest = after.ok_or_else(|| format!("nobody said `{}`: {}", told.trim_end(), said(&one)))?;
    }
    let held = "-- closed, and nothing of the window is held\n";
    if rest.contains(TOLD[1]) || !rest.ends_with(held) {
        return Err(format!("the day did not end well: {}", said(&one)));
    }
    if (&one.output, &one.pictures) != (&other.output, &other.pictures) {
        return Err("two days were not the same".to_owned());
    }
    println!(
        "day: {} pictures, those of the record; the crash told once and shared; a second day the same, {} and {} \
         instructions; {other}",
        one.pictures.len(),
        one.instructions,
        other.instructions
    );
    Ok(())
}

fn start(ground: &Ground, image: &Image, script: &str, args: &[&str]) -> Result<Ran, String> {
    let start = Start {
        program: "/app/counter",
        script: Some(script),
        args,
    };
    ground.run(image, start).map_err(words)
}

/// A line for each picture: its name, its size, how the clock over it is, and its sum.
fn seen_in(ran: &Ran) -> Result<String, String> {
    let clocks = ran
        .output
        .lines()
        .filter_map(|line| line.strip_prefix("-- the clock is "));
    let clocks: Vec<&str> = clocks.collect();
    if clocks.len() != ran.pictures.len() || ran.exit != 0 {
        return Err(format!("the day did not end well: {}", said(ran)));
    }
    let line = |(picture, clock): (&Picture, &str)| {
        let (width, height) = picture.size;
        format!(
            "{} {width}x{height} {clock} {}\n",
            picture.name,
            sum(picture)
        )
    };
    Ok(ran.pictures.iter().zip(clocks).map(line).collect())
}

/// All but the pictures, which are long.
fn said(ran: &Ran) -> String {
    format!("exit code {}\n{}{}", ran.exit, ran.output, ran.errors)
}

/// FNV-1a, 64 bits, of the pixels as four bytes, the last of them 255: as the records have it.
fn sum(picture: &Picture) -> String {
    let mut sum = 0xcbf2_9ce4_8422_2325_u64;
    for (count, [red, green, blue]) in &picture.runs {
        for _ in 0..*count {
            for byte in [*red, *green, *blue, 255] {
                sum = (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    format!("{sum:016x}")
}
