//! Talks to itself through sockets, waits for them in a loop of events, and reads a directory. What it says is the same in
//! every run, and is written down in `xtask/src/check/network.rs`.

#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod queue;

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

const HERE: (Ipv4Addr, u16) = (Ipv4Addr::LOCALHOST, 0);
/// Nobody listens there.
const NOBODY: (Ipv4Addr, u16) = (Ipv4Addr::LOCALHOST, 9);

fn main() -> io::Result<()> {
    datagrams()?;
    group()?;
    streams()?;
    #[cfg(target_os = "ios")]
    events()?;
    directory()
}

fn datagrams() -> io::Result<()> {
    let one = UdpSocket::bind(HERE)?;
    let other = UdpSocket::bind(HERE)?;
    one.send_to(b"hello", other.local_addr()?)?;
    let mut room = [0; 16];
    let (size, from) = other.recv_from(&mut room)?;
    let known = from == one.local_addr()?;
    println!(
        "datagram: {:?}, from who sent it: {known}",
        text(&room[..size])
    );

    other.set_read_timeout(Some(Duration::from_millis(30)))?;
    let time = other.read_timeout()?;
    let since = Instant::now();
    let none = other.recv_from(&mut room).map_err(|e| e.kind());
    let long = since.elapsed() >= Duration::from_millis(30);
    println!("datagram: after {time:?} without one {none:?}, and as long: {long}");

    other.set_nonblocking(true)?;
    let none = other.recv_from(&mut room).map_err(|e| e.kind());
    println!("datagram: without waiting {none:?}");

    let copy = one.try_clone()?;
    copy.connect(other.local_addr()?)?;
    copy.send(b"again")?;
    let (size, _) = other.peek_from(&mut room)?;
    let (again, _) = other.recv_from(&mut room)?;
    println!("datagram: looked at {size} bytes, and took {again}");

    let six = UdpSocket::bind("[::1]:0")?;
    six.send_to(b"six", six.local_addr()?)?;
    let (size, from) = six.recv_from(&mut room)?;
    println!("datagram: {:?} from {}", text(&room[..size]), from.ip());
    Ok(())
}

/// What a socket is told of a group; whether its datagrams arrive is the network's to say, and there is none here.
fn group() -> io::Result<()> {
    let group = Ipv4Addr::new(239, 1, 2, 3);
    let socket = UdpSocket::bind(HERE)?;
    socket.set_multicast_ttl_v4(1)?;
    socket.set_multicast_loop_v4(true)?;
    socket.set_broadcast(true)?;
    socket.join_multicast_v4(&group, &Ipv4Addr::LOCALHOST)?;
    socket.leave_multicast_v4(&group, &Ipv4Addr::LOCALHOST)?;
    println!(
        "group: joined and left; {} further",
        socket.multicast_ttl_v4()?
    );
    Ok(())
}

fn streams() -> io::Result<()> {
    let listener = TcpListener::bind(HERE)?;
    let at = listener.local_addr()?;
    let taken = TcpListener::bind(at).map_err(|e| (e.kind(), e.raw_os_error()));
    println!("stream: its place is taken: {:?}", taken.err());
    let answers = thread::spawn(move || -> io::Result<()> {
        let (mut stream, from) = listener.accept()?;
        let known = stream.peer_addr()? == from;
        let mut all = String::new();
        stream.read_to_string(&mut all)?;
        write!(stream, "{all} heard, from {known}")
    });
    let mut stream = TcpStream::connect(at)?;
    stream.set_nodelay(true)?;
    stream.write_all(&b"a line. ".repeat(4))?;
    stream.shutdown(Shutdown::Write)?;
    let mut all = String::new();
    stream.read_to_string(&mut all)?;
    answers.join().map_err(|_| ErrorKind::Other)??;
    println!("stream: {all}; nodelay {}", stream.nodelay()?);

    let none = TcpStream::connect(NOBODY).map_err(|e| (e.kind(), e.to_string()));
    println!("stream: to nobody {:?}", none.err());
    let second = Duration::from_secs(1);
    let none = TcpStream::connect_timeout(&NOBODY.into(), second).map_err(|e| e.kind());
    println!("stream: to nobody, for a second at most, {:?}", none.err());
    Ok(())
}

#[cfg(target_os = "ios")]
fn events() -> io::Result<()> {
    use queue::{Queue, Which};
    use std::os::fd::AsRawFd;

    let queue = Queue::new()?;
    let listener = TcpListener::bind(HERE)?;
    let at: SocketAddr = listener.local_addr()?;
    listener.set_nonblocking(true)?;
    queue.add(listener.as_raw_fd(), Which::Read, 1)?;
    let soon = Some(Duration::from_millis(20));
    let since = Instant::now();
    let none = queue.wait(soon)?;
    let long = since.elapsed() >= Duration::from_millis(20);
    println!("events: {none:?} in 20 ms, and as long: {long}");

    let mut caller = TcpStream::connect(at)?;
    println!("events: somebody calls: {:?}", queue.wait(None)?);
    println!("events: said once: {:?}", queue.wait(soon)?);
    let (mut stream, _) = listener.accept()?;
    stream.set_nonblocking(true)?;
    queue.add(stream.as_raw_fd(), Which::Read, 2)?;
    queue.add(stream.as_raw_fd(), Which::Write, 3)?;
    println!("events: can be written: {:?}", queue.wait(soon)?);
    let gone = queue.remove(caller.as_raw_fd(), Which::Read);
    println!(
        "events: never asked for: {:?}",
        gone.err().map(|e| e.kind())
    );
    queue.remove(stream.as_raw_fd(), Which::Write)?;

    caller.write_all(b"words")?;
    println!("events: words came: {:?}", queue.wait(None)?);
    let mut room = [0; 16];
    let size = stream.read(&mut room)?;
    let none = stream.read(&mut room).map_err(|e| e.kind());
    println!("events: {:?}, and then {none:?}", text(&room[..size]));

    // Woken from another thread, by its own number, through a second descriptor of the queue.
    let bell = queue.copy()?;
    let rings = thread::spawn(move || {
        thread::sleep(Duration::from_millis(10));
        bell.ring(4)
    });
    println!("events: woken: {:?}", queue.wait(None)?);
    rings.join().map_err(|_| ErrorKind::Other)??;
    println!("events: once: {:?}", queue.wait(soon)?);

    drop(caller);
    println!("events: the other is gone: {:?}", queue.wait(None)?);
    let old = stream.as_raw_fd();
    drop(stream);
    // Its number is given to another, of which nobody has asked.
    let _first = TcpStream::connect(at)?;
    let another = TcpStream::connect(at)?;
    let same = another.as_raw_fd() == old;
    println!("events: the same number: {same}, {:?}", queue.wait(soon)?);
    Ok(())
}

fn directory() -> io::Result<()> {
    let old = std::env::current_dir()?;
    println!("directory: at the start in {}", old.display());
    let home = std::env::var_os("HOME").ok_or(ErrorKind::NotFound)?;
    let here = std::path::Path::new(&home).join("network");
    std::fs::create_dir_all(here.join("within"))?;
    std::fs::write(here.join("a file"), b"twelve bytes")?;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(here.join("a file"))?;
    file.set_len(6)?;
    file.sync_all()?;
    let itself = here.join("a file").symlink_metadata()?;
    println!("directory: the file has {} bytes", itself.len());
    let mut all = Vec::new();
    for entry in std::fs::read_dir(&here)? {
        let entry = entry?;
        let is = entry.file_type()?;
        let size = if is.is_file() {
            entry.metadata()?.len()
        } else {
            0
        };
        all.push((entry.file_name(), is.is_dir(), size));
    }
    all.sort();
    println!("directory: {all:?}");
    let none = std::fs::read_dir(here.join("nowhere")).map_err(|e| e.kind());
    println!("directory: {:?}", none.err());
    let full = std::fs::remove_dir(&here).map_err(|e| e.kind());
    println!("directory: not while it has something: {:?}", full.err());
    let deep = here.join("within/it");
    std::fs::create_dir_all(&deep)?;
    std::fs::write(deep.join("another"), b"")?;
    std::fs::remove_dir_all(here.join("within"))?;
    println!(
        "directory: gone with all in it: {}",
        !here.join("within").exists()
    );
    std::fs::remove_file(here.join("a file"))?;
    std::fs::remove_dir(&here)?;
    println!("directory: gone: {}", !here.exists());
    Ok(())
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap_or("?")
}
