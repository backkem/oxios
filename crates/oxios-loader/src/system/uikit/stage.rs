//! An app's run: started, touched, sent away and brought back as a script says, in the order in which Apple's
//! documentation has the calls.
//!
//! The first thread sleeps until something is due: the script's next line or the display's next frame. The display
//! shows 60 frames a second, by the same clock the program reads; an app that is late misses frames, as on a phone.

use std::collections::{BTreeMap, VecDeque};
use std::ffi::{OsStr, OsString, c_char, c_int};
use std::fmt::Write as _;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use super::halt;
use super::script::{Finger, Part, Script, Set, Step};
use super::{Configuration, Controller, Device, Point, Session, Touch, View, Window, root_view};
use crate::linux::{self, monotonic};
use crate::stop::stop;
use crate::system::foundation::{Text, Things, nothing, string_of};
use crate::system::graphics::Image;
use crate::system::layers::{self, Layer, Rect};
use crate::system::objects::{
    Held, Id, answer, body, class, instance, is_held, keeps_to, left, locked, pool, selector,
    selector_name,
};
use crate::system::{arguments, network, threads};

static SCRIPT: OnceLock<Script> = OnceLock::new();
/// Which part of the script this process is of.
static PART: OnceLock<usize> = OnceLock::new();
static DEVICE: Mutex<Option<Device>> = Mutex::new(None);
static SCENE: Mutex<Option<Id>> = Mutex::new(None);
/// What the person copied last.
static COPIED: Mutex<Option<String>> = Mutex::new(None);
static WINDOW: Mutex<Option<Id>> = Mutex::new(None);

/// Messages that another thread has the first one send: to whom, which, and with what.
static POSTED: Mutex<VecDeque<(Held, usize, Option<Held>)>> = Mutex::new(VecDeque::new());
static POST: Condvar = Condvar::new();
/// What the program has printed since the script last found something there, if the script looks for anything.
static SAID: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// `performSelectorOnMainThread:withObject:waitUntilDone:`, which any thread may send.
pub extern "C" fn on_main(object: Id, _selector: usize, action: usize, with: Id, waits: bool) {
    const CALL: &str = "performSelectorOnMainThread:withObject:waitUntilDone:";
    if waits {
        stop!("{CALL} has no answer yet for one who waits until it is done");
    }
    let with = (with != Id::NONE).then(|| Held::keep(with, CALL));
    locked(&POSTED).push_back((Held::keep(object, CALL), action, with));
    POST.notify_one();
}

/// The program prints `bytes`.
pub fn says(bytes: &[u8]) {
    if SCRIPT.get().is_some_and(Script::listens) {
        locked(&SAID).extend_from_slice(bytes);
    }
}

/// The run goes by the script in the file `path`, and by its part `part` if one is named. If none is and there are
/// several, this process runs each in one of its own, with the program and the arguments `args`, and never comes back.
pub fn follow(path: &OsStr, part: Option<&OsStr>, args: &[OsString]) {
    let file = Path::new(path);
    let script = std::fs::read_to_string(file).map_err(|why| why.to_string());
    let script = match script.and_then(|text| Script::read(&text)) {
        Ok(script) => script,
        Err(why) => stop!("{}: {why}", file.display()),
    };
    let count = script.parts().len();
    let at = match part {
        Some(part) => part.to_str().and_then(|part| part.parse().ok()),
        None if count > 1 => run_all(&script, path, args),
        None => Some(0),
    };
    match at {
        Some(at) if at < count => _ = (SCRIPT.set(script), PART.set(at)),
        _ => stop!("{} has {count} parts", file.display()),
    }
}

/// Runs the parts of the script one after the other. The files that the app keeps stay between them.
fn run_all(script: &Script, path: &OsStr, args: &[OsString]) -> ! {
    let parts = script.parts();
    for (at, part) in parts.iter().enumerate() {
        let mut process = Command::new("/proc/self/exe");
        process.arg("--script").arg(path).arg("--part");
        let status = match process.arg(at.to_string()).args(args).status() {
            Ok(status) => status,
            Err(why) => stop!("the loader cannot start itself: {why}"),
        };
        let crashed = matches!(part.steps.last(), Some((_, Step::Crashed)));
        let last = at + 1 == parts.len();
        match (status.code(), status.signal()) {
            (Some(0), _) if !last => (),
            // It wrote the line before the one that says so.
            (_, Some(_)) if crashed => println!("-- crashed"),
            (Some(code), _) => std::process::exit(code),
            // As a shell has it.
            (None, signal) => std::process::exit(128 + signal.unwrap_or_default()),
        }
    }
    std::process::exit(0)
}

fn part() -> Part<'static> {
    let (Some(script), Some(part)) = (SCRIPT.get(), PART.get()) else {
        stop!("a program with a window needs a script of what happens to it: --script FILE")
    };
    script.parts().swap_remove(*part)
}

/// The phone as it is now.
pub fn device() -> Device {
    *locked(&DEVICE).get_or_insert_with(|| part().device)
}

pub fn is_scene(id: Id) -> bool {
    *locked(&SCENE) == Some(id)
}

/// Whether `controller` is the root of the window on the screen.
pub fn is_seen(controller: Id) -> bool {
    let window = *locked(&WINDOW);
    window.is_some_and(|window| {
        let root = &body::<Window>(window, "the system").root;
        locked(root)
            .as_ref()
            .is_some_and(|root| root.id() == controller)
    })
}

/// `window` is on the screen now, for as long as the program holds it.
pub fn seen(window: Id) {
    if locked(&WINDOW).replace(window).is_some() {
        stop!("a second window has no answer yet");
    }
}

/// `UIApplicationMain`, which never comes back.
pub unsafe extern "C" fn main(
    _count: c_int,
    _texts: *mut *mut c_char,
    application: Id,
    delegate: Id,
) -> c_int {
    const CALL: &str = "_UIApplicationMain";
    if !threads::is_first() {
        stop!("{CALL} is called on another thread than the first");
    }
    if application != Id::NONE {
        stop!("{CALL} has no answer yet for an application class of the program's");
    }
    info(&["UIApplicationSceneManifest", "UILaunchScreen"]);
    let delegate = class(&body::<Text>(delegate, CALL).0);
    if !keeps_to(delegate, "UIApplicationDelegate") {
        stop!("{CALL} is given a delegate that does not keep to UIApplicationDelegate");
    }
    let mut stage = pool(|| Stage::launch(&instance(delegate)));
    stage.settle();
    for (line, step) in part().steps {
        println!("-- {line}");
        stage.step(step);
    }
    println!("-- the script's end");
    // SAFETY: it takes any number. An app that is not on the screen is ended so, without a word to it.
    unsafe { linux::_exit(0) }
}

/// Stops the run if `Info.plist`, beside the program, lacks one of `keys`: a phone would start the app and give it no
/// scene, or a screen as small as that of an old phone.
fn info(keys: &[&str]) {
    let path = arguments::program().with_file_name("Info.plist");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(why) => stop!("{}: {why}", path.display()),
    };
    for key in keys {
        if !text.contains(&format!("<key>{key}</key>")) {
            stop!("{} does not say {key}", path.display());
        }
    }
}

/// The app on its screen.
struct Stage {
    scene: Held,
    delegate: Held,
    event: Held,
    fingers: BTreeMap<u32, Held>,
    /// Whether it is on the screen.
    shown: bool,
    /// The phone as the app was last told of it.
    told: Device,
    /// The last frame of the display, counted from the clock's beginning.
    frame: u64,
}

/// The display shows so many frames in a second.
const RATE: u64 = 60;
const SECOND: u64 = 1_000_000_000;

/// When the display shows a frame, in nanoseconds.
fn time_of(frame: u64) -> u64 {
    (frame * SECOND).div_ceil(RATE)
}

fn seconds(frame: u64) -> f64 {
    frame as f64 / RATE as f64
}

/// The clock, in nanoseconds.
fn clock() -> u64 {
    let time = monotonic();
    time.seconds as u64 * SECOND + time.nanoseconds as u64
}

fn sleep_until(time: u64) {
    std::thread::sleep(Duration::from_nanos(time.saturating_sub(clock())));
}

/// Sleeps until `time`, or until there is something posted: whether there is.
fn doze_until(time: u64) -> bool {
    let left = Duration::from_nanos(time.saturating_sub(clock()));
    let posted = locked(&POSTED);
    let posted = POST.wait_timeout_while(posted, left, |posted| posted.is_empty());
    !posted.unwrap_or_else(PoisonError::into_inner).0.is_empty()
}

/// Sends a message with objects to one of the program's; if its class does not answer it, nothing happens.
macro_rules! tell {
    ($to:expr, $name:expr $(, $object:expr)*) => {{
        let to: Id = $to;
        if let Some(function) = answer(to, $name) {
            // SAFETY: `HEARD` has this message with these types, and a class of the program's that answers it was
            // seen to say the same.
            let function = unsafe {
                std::mem::transmute::<usize, unsafe extern "C" fn(Id, usize $(, tell!(@id $object))*)>(function)
            };
            // SAFETY: the objects are held.
            pool(|| unsafe { function(to, selector($name) $(, $object)*) });
        }
    }};
    (@id $object:expr) => { Id };
}

impl Stage {
    /// Asks the application's delegate what scene it wants, and connects one.
    fn launch(delegate: &Held) -> Stage {
        const ASK: &str = "application:configurationForConnectingSceneSession:options:";
        let Some(ask) = answer(delegate.id(), ASK) else {
            stop!("the application's delegate does not answer {ASK}, and no other way has one yet");
        };
        // SAFETY: as in `tell`; this one gives an object.
        let ask = unsafe {
            std::mem::transmute::<usize, unsafe extern "C" fn(Id, usize, Id, Id, Id) -> Id>(ask)
        };
        let application = Held::new("UIApplication", nothing());
        let role = string_of("UIWindowSceneSessionRoleApplication");
        let session = Held::new("UISceneSession", Arc::new(Session(role)));
        let options = Held::new("UISceneConnectionOptions", nothing());
        // SAFETY: the objects are held.
        let configuration = unsafe {
            ask(
                delegate.id(),
                selector(ASK),
                application.id(),
                session.id(),
                options.id(),
            )
        };
        let configuration = body::<Configuration>(configuration, ASK);
        let Some(class) = *locked(&configuration.delegate) else {
            stop!("the scene's configuration names no class for its delegate");
        };
        let scene = Held::new("UIWindowScene", nothing());
        *locked(&SCENE) = Some(scene.id());
        // The application and its delegate stay to the end.
        application.give();
        delegate.clone().give();
        let mut stage = Stage {
            scene,
            delegate: instance(class),
            event: Held::new("UIEvent", nothing()),
            fingers: BTreeMap::new(),
            shown: false,
            told: device(),
            frame: clock() * RATE / SECOND,
        };
        tell!(
            stage.delegate.id(),
            "scene:willConnectToSession:options:",
            stage.scene.id(),
            session.id(),
            options.id()
        );
        stage.back();
        stage
    }

    fn step(&mut self, step: &Step) {
        match step {
            Step::Set(set) => self.set(*set),
            Step::Wait(time) => self.wait(*time * 1_000_000),
            Step::Frames(count) => (0..*count).for_each(|_| self.frame()),
            Step::Touch(finger, what, at) => self.touch(*finger, *what, *at),
            Step::Picture(name) => self.picture(name),
            Step::Copies(text) => *locked(&COPIED) = Some(text.clone()),
            Step::Says(text) => self.hear(text),
            Step::Network(there) => network::there(*there),
            Step::Leave => self.leave(),
            Step::Halt(time) => self.halt(*time),
            Step::Back => self.back(),
            Step::End => self.end(),
            Step::Crashed => stop!("the script says that the app has ended itself, and it did not"),
            Step::Close => self.close(),
        }
        self.settle();
    }

    /// The end of a turn of the loop: views are laid out, and what was begun must be committed.
    /// An app that is away hears that the phone is another when it comes back.
    fn settle(&mut self) {
        if let Some(view) = self.view() {
            let this = body::<View>(view.id(), "the system");
            if self.shown {
                self.tell_changes(&view, &this);
            }
            let told = |flag: &AtomicBool| flag.swap(false, Ordering::AcqRel);
            if told(&this.covered) {
                tell!(view.id(), "safeAreaInsetsDidChange");
            }
            if told(&this.lay) {
                tell!(view.id(), "layoutSubviews");
            }
        }
        layers::all_committed();
        if self.shown {
            self.image();
        }
    }

    /// What the phone is now and was not before: the traits are called, and the view is laid out.
    fn tell_changes(&mut self, view: &Held, this: &View) {
        let now = device();
        let before = std::mem::replace(&mut self.told, now);
        let traits = [
            ("UITraitUserInterfaceStyle", before.dark != now.dark),
            (
                "UITraitPreferredContentSizeCategory",
                before.letters != now.letters,
            ),
        ];
        let hears = locked(&this.hears).clone();
        for (heard, action) in hears {
            if traits.contains(&(heard.as_str(), true)) {
                tell!(view.id(), action);
            }
        }
        if before.covered != now.covered {
            this.covered.store(true, Ordering::Release);
        }
        let size = |device: Device| (device.width, device.height);
        if size(before) != size(now) {
            *locked(&this.frame) = Rect {
                width: now.width,
                height: now.height,
                ..Rect::default()
            };
            this.lay.store(true, Ordering::Release);
        }
    }

    fn set(&mut self, set: Set) {
        let before = device();
        let now = before.with(set);
        if now.scale != before.scale {
            stop!("the script gives the phone another scale, which none has");
        }
        *locked(&DEVICE) = Some(now);
    }

    /// The view that is seen.
    fn view(&self) -> Option<Held> {
        let window = (*locked(&WINDOW))?;
        if !is_held(window) {
            stop!("the window was let go: a phone would show nothing any more");
        }
        root_view(window)
    }

    /// Lets time pass, the display ask for its frames, and other threads have the first one do something.
    fn wait(&mut self, time: u64) {
        let until = clock() + time;
        loop {
            self.posted();
            let next = (self.shown && layers::wanted()).then(|| self.next());
            let next = next.filter(|next| time_of(*next) <= until);
            let time = next.map_or(until, time_of);
            match (doze_until(time), next) {
                (true, _) => (),
                (false, Some(next)) => self.show(next),
                (false, None) => return,
            }
        }
    }

    /// Sends what other threads have had sent, each in a turn of its own.
    fn posted(&mut self) {
        loop {
            let next = locked(&POSTED).pop_front();
            let Some((to, action, with)) = next else {
                return;
            };
            let name = selector_name(action, "the system");
            if answer(to.id(), name).is_none() {
                stop!(
                    "{name} is to be sent on the main thread, to an object that does not answer it"
                );
            }
            tell!(to.id(), name, with.as_ref().map_or(Id::NONE, Held::id));
            self.settle();
        }
    }

    /// Lets time pass until the program has printed `text`.
    fn hear(&mut self, text: &str) {
        let until = clock() + 600 * SECOND;
        let mut looked = 0;
        loop {
            let mut said = locked(&SAID);
            let mut parts = said[looked..].windows(text.len());
            if let Some(at) = parts.position(|part| part == text.as_bytes()) {
                said.drain(..looked + at + text.len());
                return;
            }
            looked = said.len().saturating_sub(text.len());
            drop(said);
            if clock() > until {
                stop!("the app has not said `{text}` in ten minutes");
            }
            self.wait(SECOND / 100);
        }
    }

    /// The phone stops the app, and lets it go on later.
    fn halt(&self, time: u64) {
        if self.shown {
            stop!("the script has the phone stop an app that is on the screen");
        }
        halt::halt(time);
    }

    /// The display's next frame. Those that began while the program was busy are missed.
    fn next(&self) -> u64 {
        (self.frame + 1).max((clock() * RATE).div_ceil(SECOND))
    }

    fn show(&mut self, next: u64) {
        sleep_until(time_of(next));
        self.frame = next;
        pool(|| layers::tick(seconds(next), seconds(next + 1)));
        self.settle();
    }

    /// One frame more, whenever it is.
    fn frame(&mut self) {
        if !self.shown || !layers::wanted() {
            stop!("the script waits for a frame, and the app has asked for none");
        }
        self.show(self.next());
    }

    fn touch(&mut self, finger: u32, what: Finger, at: Point) {
        let view = match self.view() {
            Some(view) if self.shown => view,
            _ => stop!("the script touches a screen on which the app is not"),
        };
        if what == Finger::Down {
            let many = &body::<View>(view.id(), "the system").many;
            if !self.fingers.is_empty() && !many.load(Ordering::Acquire) {
                stop!("a second finger comes down, and the view takes one at a time");
            }
            let touch = Touch {
                at: Mutex::new(at),
                time: Mutex::new(0.0),
            };
            let touch = Held::new("UITouch", Arc::new(touch));
            if self.fingers.insert(finger, touch).is_some() {
                stop!("the script puts finger {finger} down twice");
            }
        }
        let Some(touch) = self.fingers.get(&finger).cloned() else {
            stop!("the script moves or lifts finger {finger}, which is not down");
        };
        let this = body::<Touch>(touch.id(), "the system");
        *locked(&this.at) = at;
        *locked(&this.time) = layers::now();
        self.tell_touches(&view, what.into(), vec![touch]);
        if what == Finger::Up {
            // The system lets go of the touch: whoever uses it later is stopped.
            self.fingers.remove(&finger);
        }
    }

    fn tell_touches(&self, view: &Held, what: Told, touches: Vec<Held>) {
        let set = Held::new("NSSet", Arc::new(Things(touches)));
        let (view, event) = (view.id(), self.event.id());
        match what {
            Told::Began => tell!(view, "touchesBegan:withEvent:", set.id(), event),
            Told::Moved => tell!(view, "touchesMoved:withEvent:", set.id(), event),
            Told::Ended => tell!(view, "touchesEnded:withEvent:", set.id(), event),
            Told::Cancelled => tell!(view, "touchesCancelled:withEvent:", set.id(), event),
        }
    }

    fn back(&mut self) {
        if self.shown {
            stop!("the script brings back an app that is there");
        }
        self.shown = true;
        self.frame = clock() * RATE / SECOND;
        let (delegate, scene) = (self.delegate.id(), self.scene.id());
        tell!(delegate, "sceneWillEnterForeground:", scene);
        tell!(delegate, "sceneDidBecomeActive:", scene);
    }

    /// Fingers that are down are taken away first: whatever makes an app inactive cancels its touches.
    fn leave(&mut self) {
        if !self.shown {
            stop!("the script sends away an app that is not there");
        }
        let fingers = std::mem::take(&mut self.fingers);
        if let (Some(view), false) = (self.view(), fingers.is_empty()) {
            self.tell_touches(&view, Told::Cancelled, fingers.into_values().collect());
        }
        let (delegate, scene) = (self.delegate.id(), self.scene.id());
        tell!(delegate, "sceneWillResignActive:", scene);
        tell!(delegate, "sceneDidEnterBackground:", scene);
        self.shown = false;
    }

    /// The app is ended without a word, as one that is away may be.
    fn end(&self) -> ! {
        if self.shown {
            stop!("the script has the phone end an app that is on the screen");
        }
        // SAFETY: it takes any number.
        unsafe { linux::_exit(0) }
    }

    /// The scene is taken from the app, which is ended. What it still holds of its window it forgot to let go.
    fn close(&mut self) -> ! {
        if self.shown {
            self.leave();
        }
        tell!(self.delegate.id(), "sceneDidDisconnect:", self.scene.id());
        let ours = [
            "UIApplication",
            "UIEvent",
            "UIFontMetrics",
            "UIPasteboard",
            "UIWindowScene",
        ];
        let theirs = |(class, _): &(String, usize)| {
            let of_window = ["UI", "CA", "CG"]
                .iter()
                .any(|start| class.starts_with(start));
            of_window && !ours.contains(&class.as_str())
        };
        let held: Vec<(String, usize)> = left().into_iter().filter(theirs).collect();
        if held.is_empty() {
            println!("-- closed, and nothing of the window is held");
        } else {
            println!("-- closed, and still held: {held:?}");
        }
        // SAFETY: it takes any number.
        unsafe { linux::_exit(0) }
    }

    /// The picture that fills the screen. One that would be stretched stops the run.
    fn image(&self) -> Option<Arc<Image>> {
        let view = self.view()?;
        let device = device();
        let pixels = |points: f64| (points * device.scale) as usize;
        let size = [pixels(device.width), pixels(device.height)];
        let of_view = body::<View>(view.id(), "the display").layer.id();
        let inner = locked(&body::<Layer>(of_view, "the display").inner).clone();
        let mut images = inner.iter().filter_map(|inner| {
            let layer = body::<Layer>(inner.id(), "the display");
            let frame = *locked(&layer.frame);
            let image = locked(&layer.contents).clone()?;
            let image = body::<Image>(image.id(), "the display");
            let place = [frame.x, frame.y, frame.width, frame.height].map(pixels);
            if place != [0, 0, image.width, image.height] || place[2..] != size {
                stop!(
                    "a picture of {}x{} pixels in a place of {place:?} on {}x{} would be stretched",
                    image.width,
                    image.height,
                    size[0],
                    size[1]
                );
            }
            Some(image)
        });
        images.next_back()
    }

    /// Says how the clock over the picture is, and writes what is on the screen to standard error, in one line for
    /// `oxios-ground`: a name, the size in pixels, and the colours with how many pixels in a row have each.
    fn picture(&self, name: &str) {
        if !self.shown {
            stop!("the script wants a picture, and the app is not on the screen");
        }
        let device = device();
        let style = (*locked(&WINDOW)).and_then(|window| {
            let root = locked(&body::<Window>(window, "the system").root).clone()?;
            Some(*locked(&body::<Controller>(root.id(), "the system").clock))
        });
        let light = match style {
            Some(1) => true,
            Some(3) => false,
            // Left to the phone.
            _ => device.dark,
        };
        println!("-- the clock is {}", if light { "light" } else { "dark" });
        let pixels = |points: f64| (points * device.scale) as usize;
        let (width, height) = (pixels(device.width), pixels(device.height));
        // Behind all is a window's black.
        let colours = match self.image() {
            Some(image) => image.colours(),
            None => vec![(width * height, 0)],
        };
        let mut line = format!("picture {name} {width} {height}");
        for (count, colour) in colours {
            let _ = write!(line, " {count}*{colour:06x}");
        }
        eprintln!("{line}");
    }
}

/// What a view hears of fingers.
#[derive(Clone, Copy)]
enum Told {
    Began,
    Moved,
    Ended,
    Cancelled,
}

impl From<Finger> for Told {
    fn from(finger: Finger) -> Told {
        match finger {
            Finger::Down => Told::Began,
            Finger::Move => Told::Moved,
            Finger::Up => Told::Ended,
        }
    }
}

/// What the person copied last.
pub fn copied() -> Option<String> {
    locked(&COPIED).clone()
}
