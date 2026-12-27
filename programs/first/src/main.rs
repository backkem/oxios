//! Does each thing the test ground must carry before anything else, and says so in lines that are the same in every run.
//!
//! What it must print is written down in `xtask/src/check.rs`.

use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[allow(unsafe_code)]
mod falls;

/// A value of each thread's own, which says when its thread ends.
struct Mine(Cell<u32>);

impl Drop for Mine {
    fn drop(&mut self) {
        println!("thread: its own value was {}", self.0.get());
    }
}

thread_local! {
    static MINE: Mine = const { Mine(Cell::new(40)) };
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("falls") {
        falls::run();
        return ExitCode::SUCCESS;
    }
    println!("line: hello from a program for the iPhone");

    let numbers: Vec<u64> = (1..=100_000).collect();
    println!(
        "memory: {} numbers, their sum {}",
        numbers.len(),
        numbers.iter().sum::<u64>()
    );

    // The thread waits for the numbers, so it is put to sleep and woken.
    let (send, receive) = mpsc::channel();
    let worker = thread::Builder::new()
        .name("worker".to_owned())
        .spawn(move || {
            MINE.with(|mine| mine.0.set(mine.0.get() + 2));
            receive.recv().map(|numbers: Vec<u64>| numbers.len())
        });
    let worker = worker.expect("a thread");
    thread::sleep(Duration::from_millis(5));
    send.send(numbers).expect("the thread waits");
    let len = worker
        .join()
        .expect("the thread ends")
        .expect("the numbers");
    println!("thread: joined, it was given {len} numbers");
    let processors = thread::available_parallelism().map(usize::from);
    println!("thread: processors for them: {}", processors.is_ok());
    println!(
        "processor: has SHA-512's instructions: {}",
        processor::has_sha512()
    );
    println!(
        "thread: the first one's own value is {}",
        MINE.with(|mine| mine.0.get())
    );

    let before = Instant::now();
    thread::sleep(Duration::from_millis(20));
    let slept = before.elapsed();
    let right = slept >= Duration::from_millis(20) && slept < Duration::from_secs(1);
    let today = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after 1970")
        .as_secs()
        / 86_400;
    println!("clock: day {today}, a sleep of 20 ms took as long: {right}");

    let mut text = String::new();
    let mut file = File::open("/app/first.txt").expect("/app/first.txt");
    file.read_to_string(&mut text).expect("its text");
    println!("file: read {:?}", text.trim_end());

    // The mode is an argument of a variadic call, which iOS takes from another place than Linux does.
    let mut options = OpenOptions::new();
    let options = options.write(true).create_new(true).mode(0o640);
    let mut file = options.open("/tmp/written.txt").expect("a new file");
    file.write_all(b"twelve bytes").expect("written");
    let about = file.metadata().expect("its metadata");
    println!("file: wrote {} bytes, mode {:o}", about.len(), about.mode());

    // An error whose number is another one on Linux.
    let long = File::open("n".repeat(300)).expect_err("no such name");
    println!(
        "file: a name too long is {:?}, error {:?}",
        long.kind(),
        long.raw_os_error()
    );

    println!(
        "file: in words, {}",
        File::open("/app/none").expect_err("no such file")
    );

    // A thread nobody waits for, and a wait that is over before anything comes.
    let (send, receive) = mpsc::channel();
    drop(thread::spawn(move || {
        thread::sleep(Duration::from_millis(30));
        send.send("done")
    }));
    let before = Instant::now();
    let early = receive.recv_timeout(Duration::from_millis(10));
    let waited = before.elapsed();
    let right = waited >= Duration::from_millis(10) && waited < Duration::from_millis(30);
    println!("wait: 10 ms gave {early:?}, and took as long: {right}");
    println!("wait: then {:?}", receive.recv());

    println!("stack: {} KB of it used", deep(900));
    if std::env::args().nth(1).as_deref() == Some("deeper") {
        println!("stack: {} KB of it used", deep(1100));
    }

    #[cfg(feature = "stranger")]
    println!("stranger: {}", stranger::getppid());

    ExitCode::from(7)
}

/// Uses so many KB of the stack, about 1 KB for each call.
#[inline(never)]
fn deep(kilobytes: u32) -> u32 {
    let block = [0u8; 960];
    std::hint::black_box(&block);
    let below = if kilobytes == 1 {
        0
    } else {
        deep(kilobytes - 1)
    };
    std::hint::black_box(&block);
    below + 1
}

/// A function that is on no list.
mod processor {
    #![allow(unsafe_code)]

    use std::ffi::{CStr, c_char, c_int, c_void};
    use std::ptr;

    unsafe extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            answer: *mut c_int,
            size: *mut usize,
            new: *const c_void,
            new_size: usize,
        ) -> c_int;
    }

    pub fn has_sha512() -> bool {
        const NAME: &CStr = c"hw.optional.armv8_2_sha512";
        let (mut answer, mut size) = (0, size_of::<c_int>());
        // SAFETY: a name, and places for a number and its size.
        let failed = unsafe { sysctlbyname(NAME.as_ptr(), &mut answer, &mut size, ptr::null(), 0) };
        failed == 0 && answer == 1
    }
}

#[cfg(feature = "stranger")]
mod stranger {
    #![allow(unsafe_code)]

    unsafe extern "C" {
        pub safe fn getppid() -> i32;
    }
}
