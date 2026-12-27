//! `network`: sockets, a loop of events and directories, as the program finds them.

use oxios_build::Built;
use oxios_ground::Ground;

use super::{bare, start};

/// What it prints.
const SAID: &str = r#"datagram: "hello", from who sent it: true
datagram: after Some(30ms) without one Err(WouldBlock), and as long: true
datagram: without waiting Err(WouldBlock)
datagram: looked at 5 bytes, and took 5
datagram: "six" from ::1
group: joined and left; 1 further
stream: its place is taken: Some((AddrInUse, Some(48)))
stream: a line. a line. a line. a line.  heard, from true; nodelay true
stream: to nobody Some((ConnectionRefused, "Connection refused (os error 61)"))
stream: to nobody, for a second at most, Some(ConnectionRefused)
events: [] in 20 ms, and as long: true
events: somebody calls: [(1, "read", false)]
events: said once: []
events: can be written: [(3, "write", false)]
events: never asked for: Some(NotFound)
events: words came: [(2, "read", false)]
events: "words", and then Err(WouldBlock)
events: woken: [(4, "own", false)]
events: once: []
events: the other is gone: [(2, "read", true)]
events: the same number: true, [(1, "read", false)]
directory: at the start in /
directory: the file has 6 bytes
directory: [("a file", false, 6), ("within", true, 0)]
directory: Some(NotFound)
directory: not while it has something: Some(DirectoryNotEmpty)
directory: gone with all in it: true
directory: gone: true
"#;

pub fn run(ground: &Ground, built: &Built) -> Result<(), String> {
    let ran = start(ground, &bare(ground, "network", built)?, &[])?;
    if ran.output != SAID || ran.exit != 0 || !ran.errors.is_empty() {
        return Err(format!("network is not what it was to be: {ran:#?}"));
    }
    println!(
        "network: as it was to be, {} instructions",
        ran.instructions
    );
    Ok(())
}
