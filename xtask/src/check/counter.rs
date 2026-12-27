//! `examples/counter`, by the script beside it: the number is there, it grows, and it is there again after the phone has ended
//! the app.

use oxios_build::Made;
use oxios_ground::{Ground, Picture, Ran, Start};

use crate::{root, words};

/// The pictures it is asked for.
const NAMES: [&str; 4] = ["begun", "one", "turned", "again"];

pub fn run(ground: &Ground, counter: &Made) -> Result<(), String> {
    let script = root().join("examples/counter/day.txt");
    let image = super::image(ground, counter, &[&script])?;
    let start = Start {
        program: "/app/counter",
        script: Some("/day.txt"),
        args: &[],
    };
    let ran = ground.run(&image, start).map_err(words)?;
    let names: Vec<&str> = ran.pictures.iter().map(|p| &*p.name).collect();
    if ran.exit != 0 || !ran.errors.is_empty() || names != NAMES {
        return Err(format!("the counter shows {names:?}: {}", said(&ran)));
    }
    let [begun, one, turned, again] = [0, 1, 2, 3].map(|at| &ran.pictures[at]);
    let ([zero, one, same], letters) = ([begun, one, again].map(number), colours(begun));
    if zero == one || one != same || turned.size != (2532, 1170) || letters < 20 {
        return Err(format!(
            "the counter's numbers are {zero}, {one} and {same}, and its first picture has {letters} colours: {}",
            said(&ran)
        ));
    }
    println!("counter: it counts, and has its count again after the phone ended it; {ran}");
    Ok(())
}

/// The upper half of a picture, where the number is; below it the button looks otherwise where a finger was.
fn number(picture: &Picture) -> String {
    let mut left = (picture.size.0 * picture.size.1 / 2) as usize;
    let mut half = picture.clone();
    for (count, _) in &mut half.runs {
        *count = left.min(*count);
        left -= *count;
    }
    sum(&half)
}

/// How many there are in it: letters have many, at their edges, and a ground and a button few.
fn colours(picture: &Picture) -> usize {
    let mut all: Vec<_> = picture.runs.iter().map(|(_, colour)| *colour).collect();
    all.sort_unstable();
    all.dedup();
    all.len()
}

/// All but the pictures, which are long.
pub fn said(ran: &Ran) -> String {
    format!("exit code {}\n{}{}", ran.exit, ran.output, ran.errors)
}

/// FNV-1a, 64 bits, of the pixels as four bytes, the last of them 255: as the records have it.
pub fn sum(picture: &Picture) -> String {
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
