//! `away`: what other threads do reaches the window, and nothing of the app runs while the phone has stopped it.

use oxios_build::Made;
use oxios_ground::{Ground, Start};

use crate::{root, words};

/// What it prints, with the script's lines.
const SAID: &str = "\
shown: true, and copied is None
sent: a datagram 1, out 1, back 1
-- says told: 3
counted: 1, after 1 tenths of a second
told: 1
counted: 2, after 1 tenths of a second
told: 2
counted: 3, after 1 tenths of a second
told: 3
-- network gone
-- leave
shown: false, and copied is None
sent: a datagram NetworkUnreachable, out nothing, back nothing
-- wait 300
counted: 4, after 1 tenths of a second
told: 4
counted: 5, after 1 tenths of a second
told: 5
counted: 6, after 1 tenths of a second
told: 6
-- halt 30000
-- wait 100
counted: 7, after 301 tenths of a second
told: 7
-- copies one text & \"another\"
-- network there
-- back
shown: true, and copied is Some(\"one text & \\\"another\\\"\")
sent: a datagram 1, out 1, back 2
-- says told: 9
counted: 8, after 1 tenths of a second
told: 8
counted: 9, after 1 tenths of a second
told: 9
-- close
shown: false, and copied is Some(\"one text & \\\"another\\\"\")
sent: a datagram 1, out 1, back 1
-- closed, and nothing of the window is held
";

pub fn run(ground: &Ground, away: &Made) -> Result<(), String> {
    let script = root().join("programs/away/script.txt");
    let image = super::image(ground, away, &[&script])?;
    let start = Start {
        program: "/app/away",
        script: Some("/script.txt"),
        args: &[],
    };
    let ran = ground.run(&image, start).map_err(words)?;
    if ran.output != SAID || ran.exit != 0 || !ran.errors.is_empty() {
        return Err(format!("away is not what it was to be: {ran:#?}"));
    }
    println!("away: told by another thread, stopped for half a minute without a network, and back");
    Ok(())
}
