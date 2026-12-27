//! What becomes of a byte that is sent: in a datagram, and over a connection that was made long ago.

use std::io::{ErrorKind, Read as _, Result, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};

pub struct Sockets {
    datagrams: [UdpSocket; 2],
    made: TcpStream,
    accepted: TcpStream,
}

impl Sockets {
    pub fn new() -> Result<Sockets> {
        let here = (Ipv4Addr::LOCALHOST, 0);
        let datagrams = [UdpSocket::bind(here)?, UdpSocket::bind(here)?];
        let listener = TcpListener::bind(here)?;
        let made = TcpStream::connect(listener.local_addr()?)?;
        let (accepted, _) = listener.accept()?;
        for socket in &datagrams {
            socket.set_nonblocking(true)?;
        }
        for connection in [&made, &accepted] {
            connection.set_nonblocking(true)?;
        }
        Ok(Sockets {
            datagrams,
            made,
            accepted,
        })
    }

    /// Sends one each way, and says what came or why nothing did.
    pub fn tries(&mut self) -> String {
        let [one, other] = &self.datagrams;
        let sent = other.local_addr().and_then(|to| one.send_to(b"d", to));
        let datagram = sent.and_then(|_| other.recv(&mut [0]));
        let out = self.made.write(b"o");
        let out = out.and_then(|_| self.accepted.read(&mut [0]));
        let back = self.accepted.write(b"b");
        let back = back.and_then(|_| self.made.read(&mut [0; 9]));
        let [datagram, out, back] = [datagram, out, back].map(said);
        format!("a datagram {datagram}, out {out}, back {back}")
    }
}

fn said(got: Result<usize>) -> String {
    match got {
        Ok(size) => format!("{size}"),
        Err(why) if why.kind() == ErrorKind::WouldBlock => "nothing".to_owned(),
        Err(why) => format!("{:?}", why.kind()),
    }
}
