//! Sockets. The calls are POSIX's on both systems, and what differs is said in numbers: the families, the options and their
//! levels, the flags of a call; and in an address' first two bytes, where Apple's has its length and its family and Linux's
//! the family alone.

use std::ffi::{c_int, c_ulong, c_void};

use super::errors::{self, from};
use super::{Entry, answers, network, refusals};
use crate::linux;
use crate::stop::stop;

pub const ANSWERS: &[Entry] = answers! {
    "_socket" => socket,
    "_bind" => bind,
    "_listen" => listen,
    "_accept" => accept,
    "_connect" => connect,
    "_shutdown" => shutdown,
    "_getsockname" => own_address,
    "_getpeername" => their_address,
    "_getsockopt" => option,
    "_setsockopt" => set_option,
    "_recv" => receive,
    "_recvfrom" => receive_from,
    "_send" => send,
    "_sendto" => send_to,
    "_ioctl" => ioctl,
    "_poll" => poll,
};

/// What the libraries for sockets have besides, and no program here has called yet: names, and messages in parts.
pub const REFUSALS: &[Entry] = refusals! {
    "_freeaddrinfo"
    "_gai_strerror"
    "_getaddrinfo"
    "_recvmsg"
    "_sendmsg"
    "_socketpair"
};

/// The families, in Apple's number and in Linux's.
const FAMILIES: [(u8, u8); 2] = [(2, 2), (30, 10)];

/// The largest address there is.
const ROOM: usize = 128;

unsafe extern "C" fn socket(family: c_int, kind: c_int, protocol: c_int) -> c_int {
    let mut all = FAMILIES.iter();
    let Some((_, ours)) = all.find(|(apple, _)| c_int::from(*apple) == family) else {
        stop!("_socket has no answer yet for the family {family}");
    };
    // SOCK_STREAM and SOCK_DGRAM; the protocols are IANA's numbers.
    if !matches!(kind, 1 | 2) {
        stop!("_socket has no answer yet for the type {kind}");
    }
    // SAFETY: it takes any numbers.
    from(unsafe { linux::socket((*ours).into(), kind, protocol) }.into()) as c_int
}

/// The program's address as Linux has it.
///
/// # Safety
///
/// So many bytes are there.
unsafe fn address(at: *const c_void, size: u32) -> ([u16; ROOM / 2], u32) {
    let mut ours = [0u16; ROOM / 2];
    if at.is_null() || size as usize > ROOM || size < 2 {
        stop!("an address of {size} bytes has no answer yet");
    }
    // SAFETY: the caller's bytes, which fit.
    unsafe {
        std::ptr::copy_nonoverlapping(at.cast::<u8>(), ours.as_mut_ptr().cast(), size as usize)
    };
    // The length, which the system fills in itself, and the family.
    let [_, family] = ours[0].to_ne_bytes();
    let mut all = FAMILIES.iter();
    let Some((_, linux)) = all.find(|(apple, _)| *apple == family) else {
        stop!("an address of the family {family} has no answer yet");
    };
    ours[0] = u16::from(*linux);
    (ours, size)
}

/// Has Linux write an address by `call`, and gives it to the program in Apple's form, cut to its room as on both systems.
///
/// # Safety
///
/// `to` is null, or has the room that `size` says.
unsafe fn tell(
    to: *mut c_void,
    size: *mut u32,
    call: impl FnOnce(*mut c_void, *mut u32) -> i64,
) -> i64 {
    let mut ours = [0u16; ROOM / 2];
    let mut is = ROOM as u32;
    let done = from(call(ours.as_mut_ptr().cast(), &raw mut is));
    if done == -1 || to.is_null() {
        return done;
    }
    // A connected stream's reads say no address.
    if is >= 2 {
        let family = ours[0];
        let mut all = FAMILIES.iter();
        let Some((apple, _)) = all.find(|(_, linux)| u16::from(*linux) == family) else {
            stop!("an address of Linux's family {family} has no answer yet");
        };
        ours[0] = u16::from_ne_bytes([is as u8, *apple]);
    }
    // SAFETY: the caller's places.
    unsafe {
        let room = size.read().min(is);
        std::ptr::copy_nonoverlapping(ours.as_ptr().cast::<u8>(), to.cast(), room as usize);
        size.write(is);
    }
    done
}

unsafe extern "C" fn bind(socket: c_int, at: *const c_void, size: u32) -> c_int {
    // SAFETY: the caller's address.
    let (at, size) = unsafe { address(at, size) };
    // SAFETY: ours.
    from(unsafe { linux::bind(socket, at.as_ptr().cast(), size) }.into()) as c_int
}

unsafe extern "C" fn connect(socket: c_int, to: *const c_void, size: u32) -> c_int {
    if !network::connects(socket) {
        return -1;
    }
    // SAFETY: the caller's address.
    let (to, size) = unsafe { address(to, size) };
    // SAFETY: ours.
    from(unsafe { linux::connect(socket, to.as_ptr().cast(), size) }.into()) as c_int
}

unsafe extern "C" fn listen(socket: c_int, waiting: c_int) -> c_int {
    // SAFETY: it takes any numbers.
    from(unsafe { linux::listen(socket, waiting) }.into()) as c_int
}

unsafe extern "C" fn shutdown(socket: c_int, how: c_int) -> c_int {
    // SAFETY: it takes any numbers; the three are the same.
    from(unsafe { linux::shutdown(socket, how) }.into()) as c_int
}

/// What it gives does not wait if the first does not: so it is on Apple's systems, and not on Linux.
unsafe extern "C" fn accept(socket: c_int, to: *mut c_void, size: *mut u32) -> c_int {
    const F_GETFL: c_int = 3;
    const O_NONBLOCK: c_int = 0x800;
    // SAFETY: the caller's descriptor is asked for its flags alone.
    let waits = unsafe { linux::fcntl(socket, F_GETFL) } & O_NONBLOCK;
    // SAFETY: the caller's places; ours for Linux.
    unsafe {
        tell(to, size, |at, size| {
            linux::accept4(socket, at, size, waits).into()
        }) as c_int
    }
}

unsafe extern "C" fn own_address(socket: c_int, to: *mut c_void, size: *mut u32) -> c_int {
    // SAFETY: as before.
    unsafe {
        tell(to, size, |at, size| {
            linux::getsockname(socket, at, size).into()
        }) as c_int
    }
}

unsafe extern "C" fn their_address(socket: c_int, to: *mut c_void, size: *mut u32) -> c_int {
    // SAFETY: as before.
    unsafe {
        tell(to, size, |at, size| {
            linux::getpeername(socket, at, size).into()
        }) as c_int
    }
}

/// What an option's value is.
#[derive(Clone, Copy, PartialEq)]
enum Value {
    /// The same bytes on both.
    Same,
    /// A `struct timeval`: two words, and the second of Apple's is a shorter one.
    Time,
    /// The number of an error.
    Error,
    /// That a write to who is gone raises no signal: here none ever does ([`send_to`]).
    NoSignal,
}

/// The options: Apple's level and number, and Linux's.
const OPTIONS: [([c_int; 2], [c_int; 2], Value); 21] = {
    use Value::{Error, NoSignal, Same, Time};
    const SOCKET: c_int = 0xffff;
    const IP: c_int = 0;
    const TCP: c_int = 6;
    const IPV6: c_int = 41;
    [
        // SO_REUSEADDR, SO_KEEPALIVE, SO_BROADCAST, SO_REUSEPORT
        ([SOCKET, 0x4], [1, 2], Same),
        ([SOCKET, 0x8], [1, 9], Same),
        ([SOCKET, 0x20], [1, 6], Same),
        ([SOCKET, 0x200], [1, 15], Same),
        // SO_SNDBUF, SO_RCVBUF
        ([SOCKET, 0x1001], [1, 7], Same),
        ([SOCKET, 0x1002], [1, 8], Same),
        // SO_SNDTIMEO, SO_RCVTIMEO
        ([SOCKET, 0x1005], [1, 21], Time),
        ([SOCKET, 0x1006], [1, 20], Time),
        // SO_ERROR, SO_TYPE, SO_NOSIGPIPE
        ([SOCKET, 0x1007], [1, 4], Error),
        ([SOCKET, 0x1008], [1, 3], Same),
        ([SOCKET, 0x1022], [0, 0], NoSignal),
        // IP_TTL, IP_MULTICAST_IF, IP_MULTICAST_TTL, IP_MULTICAST_LOOP, IP_ADD_MEMBERSHIP, IP_DROP_MEMBERSHIP
        ([IP, 4], [IP, 2], Same),
        ([IP, 9], [IP, 32], Same),
        ([IP, 10], [IP, 33], Same),
        ([IP, 11], [IP, 34], Same),
        ([IP, 12], [IP, 35], Same),
        ([IP, 13], [IP, 36], Same),
        // TCP_NODELAY, TCP_KEEPALIVE
        ([TCP, 1], [TCP, 1], Same),
        ([TCP, 0x10], [TCP, 4], Same),
        // IPV6_UNICAST_HOPS, IPV6_V6ONLY
        ([IPV6, 4], [IPV6, 16], Same),
        ([IPV6, 27], [IPV6, 26], Same),
    ]
};

fn known(call: &str, level: c_int, name: c_int) -> ([c_int; 2], Value) {
    let mut all = OPTIONS.iter();
    match all.find(|(apple, _, _)| *apple == [level, name]) {
        Some((_, linux, value)) => (*linux, *value),
        None => stop!("{call} has no answer yet for the option {name:#x} of level {level:#x}"),
    }
}

/// `struct timeval`, Apple's and Linux's.
#[repr(C)]
#[derive(Clone, Copy)]
struct Short {
    seconds: i64,
    microseconds: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Long {
    seconds: i64,
    microseconds: i64,
}

unsafe extern "C" fn set_option(
    socket: c_int,
    level: c_int,
    name: c_int,
    value: *const c_void,
    size: u32,
) -> c_int {
    let ([level, name], is) = known("_setsockopt", level, name);
    let long;
    let (value, size) = match is {
        Value::Same => (value, size),
        Value::NoSignal => return 0,
        Value::Time if size as usize == size_of::<Short>() => {
            // SAFETY: the caller's value, of this size.
            let short = unsafe { value.cast::<Short>().read_unaligned() };
            long = Long {
                seconds: short.seconds,
                microseconds: short.microseconds.into(),
            };
            ((&raw const long).cast(), size_of::<Long>() as u32)
        }
        _ => stop!("_setsockopt has no answer yet for {size} bytes of the option {name}"),
    };
    // SAFETY: the caller's value, or ours.
    from(unsafe { linux::setsockopt(socket, level, name, value, size) }.into()) as c_int
}

unsafe extern "C" fn option(
    socket: c_int,
    level: c_int,
    name: c_int,
    value: *mut c_void,
    size: *mut u32,
) -> c_int {
    let ([level, name], is) = known("_getsockopt", level, name);
    if is == Value::NoSignal {
        stop!("_getsockopt has no answer yet for SO_NOSIGPIPE");
    }
    if is == Value::Time {
        let mut long = Long {
            seconds: 0,
            microseconds: 0,
        };
        let mut room = size_of::<Long>() as u32;
        // SAFETY: a place of ours.
        let done = unsafe {
            linux::getsockopt(socket, level, name, (&raw mut long).cast(), &raw mut room)
        };
        let done = from(done.into()) as c_int;
        // SAFETY: the caller's places.
        unsafe {
            if done == 0 && size.read() as usize >= size_of::<Short>() {
                value.cast::<Short>().write_unaligned(Short {
                    seconds: long.seconds,
                    microseconds: long.microseconds as i32,
                });
                size.write(size_of::<Short>() as u32);
            }
        }
        return done;
    }
    // SAFETY: the caller's places.
    unsafe {
        let done = from(linux::getsockopt(socket, level, name, value, size).into()) as c_int;
        if done == 0 && is == Value::Error {
            let error = value.cast::<c_int>();
            error.write_unaligned(errors::number(error.read_unaligned()));
        }
        done
    }
}

/// The flags of a call that sends or receives: MSG_PEEK, MSG_WAITALL, MSG_DONTWAIT, MSG_NOSIGNAL.
const FLAGS: [(c_int, c_int); 4] = [(0x2, 0x2), (0x40, 0x100), (0x80, 0x40), (0x8_0000, 0x4000)];

fn flags(call: &str, apple: c_int) -> c_int {
    let (mut left, mut ours) = (apple, 0);
    for (of, linux) in FLAGS {
        if apple & of != 0 {
            left &= !of;
            ours |= linux;
        }
    }
    if left != 0 {
        stop!("{call} has no answer yet for the flags {left:#x}");
    }
    ours
}

unsafe extern "C" fn receive(socket: c_int, to: *mut c_void, size: usize, with: c_int) -> isize {
    // SAFETY: the caller's memory; nobody asks who sent it.
    unsafe {
        receive_from(
            socket,
            to,
            size,
            with,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    }
}

unsafe extern "C" fn receive_from(
    socket: c_int,
    to: *mut c_void,
    size: usize,
    with: c_int,
    who: *mut c_void,
    room: *mut u32,
) -> isize {
    if !network::hears(socket) {
        return -1;
    }
    let with = flags("_recvfrom", with);
    // SAFETY: the caller's memory, and its place for an address.
    unsafe {
        tell(who, room, |who, room| {
            linux::recvfrom(socket, to, size, with, who, room) as i64
        }) as isize
    }
}

unsafe extern "C" fn send(socket: c_int, what: *const c_void, size: usize, with: c_int) -> isize {
    // SAFETY: the caller's memory, for who the socket is connected to.
    unsafe { send_to(socket, what, size, with, std::ptr::null(), 0) }
}

/// A program of Rust's asks for no signal where who should get it is gone, or has all such signals ignored; so none is ever
/// raised.
unsafe extern "C" fn send_to(
    socket: c_int,
    what: *const c_void,
    size: usize,
    with: c_int,
    whom: *const c_void,
    length: u32,
) -> isize {
    const MSG_NOSIGNAL: c_int = 0x4000;
    if !network::sends(socket) {
        return -1;
    }
    let with = flags("_sendto", with) | MSG_NOSIGNAL;
    // SAFETY: the caller's memory and address, if there is one.
    unsafe {
        let whom = (!whom.is_null()).then(|| address(whom, length));
        let (at, length) = whom.as_ref().map_or((std::ptr::null(), 0), |(at, size)| {
            (at.as_ptr().cast(), *size)
        });
        from(linux::sendto(socket, what, size, with, at, length) as i64) as isize
    }
}

/// `int ioctl(int, unsigned long, ...)`: the third argument is on the stack, where Linux has it in a register.
#[unsafe(naked)]
unsafe extern "C" fn ioctl() {
    std::arch::naked_asm!("ldr x2, [sp]", "b {ioctl}", ioctl = sym ioctl_with);
}

unsafe extern "C" fn ioctl_with(file: c_int, request: c_ulong, with: *mut c_void) -> c_int {
    let (request, with) = match request {
        // FIOCLEX, which takes nothing: what lies there is the program's own.
        0x2000_6601 => (0x5451, std::ptr::null_mut()),
        // FIONBIO, FIONREAD
        0x8004_667e => (0x5421, with),
        0x4004_667f => (0x541b, with),
        _ => stop!("_ioctl has no answer yet for the request {request:#x}"),
    };
    // SAFETY: the caller's descriptor, and its place for a number where one is asked for.
    from(unsafe { linux::ioctl(file, request, with) }.into()) as c_int
}

/// What is waited for: POLLIN, POLLPRI, POLLOUT and what the system says besides have the same numbers, and the list the same
/// form.
#[repr(C)]
struct Waits {
    file: c_int,
    asked: i16,
    is: i16,
}

unsafe extern "C" fn poll(all: *mut Waits, count: u32, milliseconds: c_int) -> c_int {
    for at in 0..count as usize {
        // SAFETY: the caller's list, of so many.
        let asked = unsafe { (*all.add(at)).asked };
        if asked & !0x7 != 0 {
            stop!("_poll has no answer yet for {asked:#x}");
        }
    }
    // SAFETY: the same list.
    from(unsafe { linux::poll(all.cast(), count.into(), milliseconds) }.into()) as c_int
}
