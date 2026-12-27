//! What UIKit calls: the application's delegate, its scene's, and the view.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::{CString, c_char, c_int, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use oxios_objc::{Id, NewClass, Selector, class, pool, protocol, record};

use crate::ffi;
use crate::screen::Screen;
use crate::{Did, Frame, Touch, Window};

/// What an app does when something happens to it. Every call comes on the main thread, one at a time, and the next
/// one waits until it is back: the phone ends an app whose main thread is kept for long.
pub trait Life {
    /// The window is there, or is another: anything that [`Window`] says of it. The first call, and not only while the app
    /// is on the screen. One that shows a picture at once is never seen with the old one in a window of another size.
    fn window(&mut self, screen: &Screen, window: Window);

    /// The frame that was asked for is due: the time for `screen.show`.
    fn frame(&mut self, screen: &Screen, frame: Frame);

    /// A finger did something.
    fn touch(&mut self, screen: &Screen, touch: Touch) {
        let _ = (screen, touch);
    }

    /// The app is on the screen now, or is away. Away it is stopped soon, and may be ended without a word.
    fn shown(&mut self, screen: &Screen, shown: bool) {
        let _ = (screen, shown);
    }

    /// Whether the app is what the person uses now. It may be seen and not be used, below a message of the phone's.
    fn active(&mut self, screen: &Screen, active: bool) {
        let _ = (screen, active);
    }

    /// Another thread has said that there is something new (`news`).
    fn news(&mut self, screen: &Screen) {
        let _ = screen;
    }

    /// The window is closed. There may be another one later, with a life of its own.
    fn closed(&mut self) {}
}

/// Makes a life for a window.
type Make = Box<dyn Fn() -> Box<dyn Life> + Send + Sync>;

/// Hands the process over to UIKit, and to the life that `make` makes for the window. For a program's `main`, and
/// never back.
pub fn run(make: impl Fn() -> Box<dyn Life> + Send + Sync + 'static) -> ! {
    assert!(MAKE.set(Box::new(make)).is_ok(), "an app runs once");
    pool(|| {
        let delegate = classes();
        let mut texts: Vec<*mut c_char> = std::env::args()
            .filter_map(|arg| Some(CString::new(arg).ok()?.into_raw()))
            .collect();
        let count = c_int::try_from(texts.len()).unwrap_or(0);
        texts.push(std::ptr::null_mut());
        // SAFETY: the arguments as `main` gets them, the plain application, and our delegate's name.
        unsafe {
            let delegate = ffi::TEXT.send_class(delegate.as_ptr());
            ffi::UIApplicationMain(count, texts.as_mut_ptr(), Id::NONE, delegate)
        }
    });
    unreachable!("UIKit came back from the application")
}

static MAKE: OnceLock<Make> = OnceLock::new();

/// Has [`Life::news`] called soon, from whatever thread: once, however often it is said before that. What is said before there
/// is a window nobody hears.
pub fn news() {
    if let Some(teller) = TELLER.get()
        && !SAID.swap(true, Ordering::AcqRel)
    {
        // SAFETY: our object, which is never let go, and a method of it that takes one object or none.
        unsafe {
            ffi::ON_MAIN.send(
                teller.0,
                oxios_objc::selector(c"oxiosNews:"),
                Id::NONE,
                false,
            )
        };
    }
}

/// An object whose method the system calls on the main thread. It has nothing in it.
struct Teller(Id);

// SAFETY: it is only sent what any object may be sent on any thread.
unsafe impl Send for Teller {}
// SAFETY: as above.
unsafe impl Sync for Teller {}

static TELLER: OnceLock<Teller> = OnceLock::new();
static SAID: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn told(_self: Id, selector: Selector, _nothing: Id) {
    called(selector);
    SAID.store(false, Ordering::Release);
    tell(Event::News);
}

/// The app and its window.
struct App {
    life: Box<dyn Life>,
    screen: Screen,
}

/// What happened.
enum Event {
    /// The window is made, and is to be seen.
    Made,
    /// The view was laid out.
    Laid,
    Shown(bool),
    Active(bool),
    /// A finger, and the time the system gives for it.
    Touch(Touch, f64),
    /// The display is ready for the frame that it shows at this time.
    Due(f64),
    News,
    Closed,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// What happened and was not told yet: UIKit may call in the middle of one of our own calls to it.
    static WAITING: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    /// What [`Screen::clock`] asked for last.
    pub(crate) static CLOCK: Cell<i64> = const { Cell::new(ffi::CLOCK.0) };
    static TELLING: Cell<bool> = const { Cell::new(false) };
    /// The touches that are going on; a finger's number is its place here.
    static FINGERS: RefCell<Vec<Option<*mut c_void>>> = const { RefCell::new(Vec::new()) };
}

/// Tells the app, in the order in which things happened.
fn tell(event: Event) {
    WAITING.with_borrow_mut(|waiting| waiting.push_back(event));
    if TELLING.replace(true) {
        return;
    }
    while let Some(event) = WAITING.with_borrow_mut(VecDeque::pop_front) {
        APP.with_borrow_mut(|app| {
            let Some(App { life, screen }) = app else {
                return;
            };
            match event {
                Event::Made => screen.appear(),
                Event::Laid => {
                    if let Some(window) = screen.laid() {
                        life.window(screen, window);
                    }
                }
                Event::Shown(shown) => {
                    screen.comes(shown);
                    life.shown(screen, shown);
                }
                Event::Active(active) => life.active(screen, active),
                Event::Touch(touch, time) => {
                    let time = screen.clock.borrow().at(time);
                    life.touch(screen, Touch { time, ..touch });
                }
                Event::Due(target) => {
                    if let Some(time) = screen.due(target) {
                        life.frame(screen, Frame { time });
                    }
                    screen.run();
                }
                Event::News => life.news(screen),
                Event::Closed => {
                    screen.close();
                    life.closed();
                    *app = None;
                }
            }
        });
    }
    TELLING.set(false);
}

/// Makes our five classes, and gives the name of the application's delegate.
fn classes() -> &'static std::ffi::CStr {
    let delegate = c"OxiosApplication";
    // SAFETY: each method does what the documentation of its name says; all are called on the main thread.
    unsafe {
        NewClass::new(delegate, c"UIResponder")
            .keeps_to(protocol(c"UIApplicationDelegate"))
            .method(
                c"application:configurationForConnectingSceneSession:options:",
                configuration as unsafe extern "C" fn(Id, Selector, Id, Id, Id) -> Id,
            )
            .register();

        type OfScene = unsafe extern "C" fn(Id, Selector, Id);
        NewClass::new(c"OxiosScene", c"UIResponder")
            .keeps_to(protocol(c"UIWindowSceneDelegate"))
            .method(
                c"scene:willConnectToSession:options:",
                connect as unsafe extern "C" fn(Id, Selector, Id, Id, Id),
            )
            .method(c"sceneWillEnterForeground:", enter as OfScene)
            .method(c"sceneDidBecomeActive:", activate as OfScene)
            .method(c"sceneWillResignActive:", resign as OfScene)
            .method(c"sceneDidEnterBackground:", leave as OfScene)
            .method(c"sceneDidDisconnect:", disconnect as OfScene)
            .register();

        type OfTouches = unsafe extern "C" fn(Id, Selector, Id, Id);
        type Plain = unsafe extern "C" fn(Id, Selector);
        NewClass::new(c"OxiosView", c"UIView")
            .method(c"layoutSubviews", lay as Plain)
            .method(c"safeAreaInsetsDidChange", lay as Plain)
            .method(c"touchesBegan:withEvent:", began as OfTouches)
            .method(c"touchesMoved:withEvent:", moved as OfTouches)
            .method(c"touchesEnded:withEvent:", ended as OfTouches)
            .method(c"touchesCancelled:withEvent:", cancelled as OfTouches)
            .method(c"oxiosStep:", step as OfScene)
            .method(c"oxiosTraits", lay as Plain)
            .register();

        NewClass::new(c"OxiosTeller", c"NSObject")
            .method(c"oxiosNews:", told as OfScene)
            .register();
        // It stays for as long as the app.
        let _ = TELLER.set(Teller(ffi::NEW_TELLER.send(class(c"OxiosTeller").into())));

        NewClass::new(c"OxiosController", c"UIViewController")
            .method(
                c"preferredStatusBarStyle",
                clock as unsafe extern "C" fn(Id, Selector) -> i64,
            )
            .register();
    }
    delegate
}

/// Writes down that the system called.
fn called(selector: Selector) {
    record::line(|| {
        let mut line = "called ".to_owned();
        oxios_objc::Type::say(selector, &mut line);
        line
    });
}

unsafe extern "C" fn configuration(
    _self: Id,
    selector: Selector,
    _application: Id,
    session: Id,
    _options: Id,
) -> Id {
    called(selector);
    // SAFETY: the system's session; the configuration is one the system lets go of itself, as a method's result is.
    unsafe {
        let name = ffi::TEXT.send_class(c"window".as_ptr());
        let role = ffi::SESSION_ROLE.send(session);
        let configuration = ffi::CONFIGURATION.send_class(name, role);
        ffi::SET_DELEGATE.send(configuration, class(c"OxiosScene"));
        configuration
    }
}

unsafe extern "C" fn connect(_self: Id, selector: Selector, scene: Id, _session: Id, _options: Id) {
    called(selector);
    let make = MAKE.get().expect("`run` set it");
    // SAFETY: the class is ours, a kind of UIView; the new object is initialised in `Screen::new`.
    let view = unsafe { NEW_VIEW.send(class(c"OxiosView").into()) };
    // SAFETY: the class is ours, a kind of UIViewController, and is made as any of these.
    let controller = unsafe { ffi::NEW_CONTROLLER.send(class(c"OxiosController").into()) };
    let [step, traits] = [c"oxiosStep:", c"oxiosTraits"].map(oxios_objc::selector);
    let screen = Screen::new(scene, controller, view, step, traits);
    let life = make();
    APP.with_borrow_mut(|app| *app = Some(App { life, screen }));
    tell(Event::Made);
}

static NEW_VIEW: oxios_objc::Message<fn() -> Id> = oxios_objc::Message::new(c"UIView", c"alloc");

unsafe extern "C" fn enter(_self: Id, selector: Selector, _scene: Id) {
    called(selector);
    tell(Event::Shown(true));
}

unsafe extern "C" fn activate(_self: Id, selector: Selector, _scene: Id) {
    called(selector);
    tell(Event::Active(true));
}

unsafe extern "C" fn resign(_self: Id, selector: Selector, _scene: Id) {
    called(selector);
    tell(Event::Active(false));
}

unsafe extern "C" fn leave(_self: Id, selector: Selector, _scene: Id) {
    called(selector);
    tell(Event::Shown(false));
}

unsafe extern "C" fn disconnect(_self: Id, selector: Selector, _scene: Id) {
    called(selector);
    tell(Event::Closed);
}

unsafe extern "C" fn lay(_self: Id, selector: Selector) {
    called(selector);
    tell(Event::Laid);
}

/// The colour of the clock and what else the phone writes over the window.
unsafe extern "C" fn clock(_self: Id, selector: Selector) -> i64 {
    called(selector);
    CLOCK.get()
}

unsafe extern "C" fn step(_self: Id, selector: Selector, link: Id) {
    called(selector);
    // SAFETY: the system calls it with the link.
    let target = unsafe { ffi::LINK_TARGET.send(link) };
    tell(Event::Due(target.0));
}

unsafe extern "C" fn began(view: Id, selector: Selector, touches: Id, _event: Id) {
    touched(view, selector, touches, Did::Down);
}

unsafe extern "C" fn moved(view: Id, selector: Selector, touches: Id, _event: Id) {
    touched(view, selector, touches, Did::Move);
}

unsafe extern "C" fn ended(view: Id, selector: Selector, touches: Id, _event: Id) {
    touched(view, selector, touches, Did::Up);
}

unsafe extern "C" fn cancelled(view: Id, selector: Selector, touches: Id, _event: Id) {
    touched(view, selector, touches, Did::Gone);
}

/// Fingers did something: each is read at once, for the touches are the system's.
fn touched(view: Id, selector: Selector, touches: Id, what: Did) {
    called(selector);
    // SAFETY: the system's set, and in it what it says.
    let mut touches: Vec<(Id, ffi::Point, f64)> = unsafe {
        let all = ffi::ALL_OBJECTS.send(touches);
        (0..ffi::COUNT.send(all))
            .map(|at| {
                let touch = ffi::OBJECT_AT.send(all, at);
                let time = ffi::TOUCH_TIME.send(touch);
                (touch, ffi::TOUCH_AT.send(touch, view), time.0)
            })
            .collect()
    };
    // A set has no order. Fingers that came down together are numbered from the left.
    touches.sort_by(|(_, a, one), (_, b, other)| one.total_cmp(other).then(a.x.total_cmp(&b.x)));
    for (touch, at, time) in touches {
        let Some(finger) = FINGERS.with_borrow_mut(|fingers| finger(fingers, touch, what)) else {
            continue;
        };
        let touch = Touch {
            finger,
            what,
            x: at.x,
            y: at.y,
            time: Duration::ZERO,
        };
        tell(Event::Touch(touch, time));
    }
}

/// The number of the finger that `touch` is. The system keeps one object for a touch until it ends.
fn finger(fingers: &mut Vec<Option<*mut c_void>>, touch: Id, what: Did) -> Option<usize> {
    let place = |fingers: &Vec<_>, of| fingers.iter().position(|finger| *finger == of);
    let at = match (what, place(fingers, Some(touch.0))) {
        (_, Some(at)) => at,
        (Did::Down, None) => place(fingers, None).unwrap_or_else(|| {
            fingers.push(None);
            fingers.len() - 1
        }),
        // One that began before the window was there.
        (_, None) => return None,
    };
    fingers[at] = matches!(what, Did::Down | Did::Move).then_some(touch.0);
    Some(at)
}
