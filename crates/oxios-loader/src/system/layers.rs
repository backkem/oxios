//! What is needed of Core Animation: layers with an image each, transactions, and the display's link.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::foundation::{PLAIN, is_common_modes};
use super::objects::{Body, Held, Id, Kind, answer, body, init, locked, messages, selector_name};
use super::{Entry, answers};
use crate::linux::monotonic;
use crate::stop::stop;

pub const LIBRARY: &str = "/System/Library/Frameworks/QuartzCore.framework/QuartzCore";

pub const ANSWERS: &[Entry] = answers! { "_CACurrentMediaTime" => now, };

pub const KINDS: &[Kind] = &[
    Kind {
        name: "CALayer",
        main: true,
        make: Some(|| Arc::new(Layer::default())),
        own: messages! {
            "init" "@@:" => init,
            "addSublayer:" "v@:@" => add_layer,
            "setFrame:" "v@:{CGRect={CGPoint=dd}{CGSize=dd}}" => set_frame,
            "setContents:" "v@:@" => set_contents,
        },
        ..PLAIN
    },
    Kind {
        name: "CATransaction",
        main: true,
        class: messages! {
            "begin" "v@:" => begin,
            "setDisableActions:" "v@:B" => disable,
            "commit" "v@:" => commit,
        },
        ..PLAIN
    },
    Kind {
        name: "CADisplayLink",
        own: messages! {
            "addToRunLoop:forMode:" "v@:@@" => add_link,
            "setPaused:" "v@:B" => pause_link,
            "targetTimestamp" "d@:" => next,
            "invalidate" "v@:" => end_link,
        },
        class: messages! { "displayLinkWithTarget:selector:" "@@:@:" => link, },
        ..PLAIN
    },
];

/// `CGRect`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A layer: where it lies in the one it is in, its image, and what lies in it from the back to the front.
#[derive(Default)]
pub struct Layer {
    pub frame: Mutex<Rect>,
    pub contents: Mutex<Option<Held>>,
    pub inner: Mutex<Vec<Held>>,
    /// Whether it is a view's own, whose contents and place are the view's matter.
    pub of_view: bool,
}

/// The seconds since the start, by the clock that stands while a phone sleeps.
pub extern "C" fn now() -> f64 {
    let time = monotonic();
    time.seconds as f64 + time.nanoseconds as f64 / 1e9
}

extern "C" fn add_layer(layer: Id, _selector: usize, inner: Id) {
    const CALL: &str = "addSublayer:";
    if body::<Layer>(inner, CALL).of_view {
        stop!("{CALL} is given the layer of a view, which stays with its view");
    }
    locked(&body::<Layer>(layer, CALL).inner).push(Held::keep(inner, CALL));
}

/// The layer whose property is set. One of its own changes by and by, over a quarter of a second, unless the
/// transaction says otherwise: hardly meant for a picture that is drawn anew for each frame.
fn changed(layer: Id, call: &str) -> Arc<Layer> {
    let this = body::<Layer>(layer, call);
    if this.of_view {
        stop!("{call} is sent to the layer of a view, which the view may undo");
    }
    let quiet = OPEN.with_borrow(|open| open.last().copied().unwrap_or(false));
    if !quiet {
        stop!("{call} is sent outside of a transaction without actions: the change would fade in");
    }
    this
}

extern "C" fn set_frame(layer: Id, _selector: usize, frame: Rect) {
    *locked(&changed(layer, "setFrame:").frame) = frame;
}

extern "C" fn set_contents(layer: Id, _selector: usize, contents: Id) {
    const CALL: &str = "setContents:";
    let this = changed(layer, CALL);
    body::<super::graphics::Image>(contents, CALL);
    let before = locked(&this.contents).replace(Held::keep(contents, CALL));
    drop(before);
}

thread_local! {
    /// The transactions begun on this thread, each with whether its changes happen at once.
    static OPEN: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn begin(_class: Id, _selector: usize) {
    OPEN.with_borrow_mut(|open| {
        let as_before = open.last().copied().unwrap_or(false);
        open.push(as_before);
    });
}

extern "C" fn disable(_class: Id, _selector: usize, disabled: bool) {
    OPEN.with_borrow_mut(|open| match open.last_mut() {
        Some(last) => *last = disabled,
        None => stop!("setDisableActions: has no answer yet outside of a transaction"),
    });
}

extern "C" fn commit(_class: Id, _selector: usize) {
    if OPEN.with_borrow_mut(Vec::pop).is_none() {
        stop!("commit is sent to CATransaction, and none was begun");
    }
}

/// Stops the run if a transaction is left open at the end of a turn.
pub fn all_committed() {
    if OPEN.with_borrow(|open| !open.is_empty()) {
        stop!("a CATransaction was begun and not committed");
    }
}

/// A display link.
struct Link {
    target: Mutex<Option<Held>>,
    selector: usize,
    paused: AtomicBool,
    /// When the frame before was shown and when the next one will be; nothing before the first call.
    times: Mutex<Option<(f64, f64)>>,
}

/// The links that the main loop holds.
static LINKS: Mutex<Vec<Held>> = Mutex::new(Vec::new());

extern "C" fn link(_class: Id, _selector: usize, target: Id, selector: usize) -> Id {
    const CALL: &str = "displayLinkWithTarget:selector:";
    let name = selector_name(selector, CALL);
    let target = Held::keep(target, CALL);
    if answer(target.id(), name).is_none() {
        stop!("{CALL} is given a target without a method {name}");
    }
    let link = Link {
        target: Mutex::new(Some(target)),
        selector,
        paused: AtomicBool::new(false),
        times: Mutex::new(None),
    };
    let body: Body = Arc::new(link);
    Held::new("CADisplayLink", body).lend()
}

extern "C" fn add_link(link: Id, _selector: usize, run_loop: Id, mode: Id) {
    const CALL: &str = "addToRunLoop:forMode:";
    body::<super::foundation::Nothing>(run_loop, CALL);
    if !is_common_modes(mode) {
        stop!("{CALL} has no answer yet for another mode than NSRunLoopCommonModes");
    }
    locked(&LINKS).push(Held::keep(link, CALL));
}

extern "C" fn pause_link(link: Id, _selector: usize, paused: bool) {
    let link = body::<Link>(link, "setPaused:");
    link.paused.store(paused, Ordering::Release);
}

extern "C" fn next(link: Id, _selector: usize) -> f64 {
    match *locked(&body::<Link>(link, "targetTimestamp").times) {
        Some((_, next)) => next,
        None => stop!("targetTimestamp is asked of a link before its first call"),
    }
}

extern "C" fn end_link(link: Id, _selector: usize) {
    let target = locked(&body::<Link>(link, "invalidate").target).take();
    let ended: Vec<Held> = locked(&LINKS)
        .extract_if(.., |held| held.id() == link)
        .collect();
    drop((target, ended));
}

/// Whether a link wants the display's next frame.
pub fn wanted() -> bool {
    running().next().is_some()
}

fn running() -> impl Iterator<Item = (Held, Arc<Link>)> {
    let links = locked(&LINKS).clone();
    links.into_iter().filter_map(|held| {
        let link = body::<Link>(held.id(), "the display");
        (!link.paused.load(Ordering::Acquire)).then_some((held, link))
    })
}

/// The display has shown a frame at `shown` and will show the next one at `next`: every link that runs is told.
pub fn tick(shown: f64, next: f64) {
    for (held, link) in running() {
        *locked(&link.times) = Some((shown, next));
        let Some(target) = locked(&link.target).clone() else {
            continue;
        };
        let name = selector_name(link.selector, "the display");
        if let Some(method) = answer(target.id(), name) {
            // SAFETY: a method for a link takes the link alone (`displayLinkWithTarget:selector:`), and its class
            // wrote its types down; nothing it gives is looked at.
            let method = unsafe {
                std::mem::transmute::<usize, unsafe extern "C" fn(Id, usize, Id)>(method)
            };
            // SAFETY: as before; the target is held.
            unsafe { method(target.id(), link.selector, held.id()) };
        }
    }
}
