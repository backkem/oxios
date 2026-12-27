//! What is needed of UIKit: one scene with one window, whose view hears the fingers.
//!
//! What happens, and when, a script says ([`stage`]).

mod halt;
mod script;
mod stage;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use super::foundation::{PLAIN, Text, Things, nothing, string_of};
use super::layers::{Layer, Rect};
use super::objects::{
    Body, Held, Id, Kind, answer, body, class_name, init, keeps_to, locked, messages, pool,
    selector, selector_name,
};
use super::{Entry, answers};
use crate::stop::stop;

pub use stage::{follow, on_main, says};

pub const LIBRARY: &str = "/System/Library/Frameworks/UIKit.framework/UIKit";

pub const ANSWERS: &[Entry] = answers! { "_UIApplicationMain" => stage::main, };

/// The protocols a program may say its classes keep to.
pub const PROTOCOLS: &[&str] = &["UIApplicationDelegate", "UIWindowSceneDelegate"];

const OF_SCENE: &str = "v@:@";
const OF_TOUCHES: &str = "v@:@@";

/// What the system calls of a program's classes, and the types it calls it with.
pub const HEARD: &[(&str, &str)] = &[
    ("preferredStatusBarStyle", "q@:"),
    (
        "application:configurationForConnectingSceneSession:options:",
        "@@:@@@",
    ),
    ("scene:willConnectToSession:options:", "v@:@@@"),
    ("sceneWillEnterForeground:", OF_SCENE),
    ("sceneDidBecomeActive:", OF_SCENE),
    ("sceneWillResignActive:", OF_SCENE),
    ("sceneDidEnterBackground:", OF_SCENE),
    ("sceneDidDisconnect:", OF_SCENE),
    ("layoutSubviews", "v@:"),
    ("safeAreaInsetsDidChange", "v@:"),
    ("touchesBegan:withEvent:", OF_TOUCHES),
    ("touchesMoved:withEvent:", OF_TOUCHES),
    ("touchesEnded:withEvent:", OF_TOUCHES),
    ("touchesCancelled:withEvent:", OF_TOUCHES),
];

const UI: Kind = Kind {
    main: true,
    ..PLAIN
};

pub const KINDS: &[Kind] = &[
    Kind {
        name: "UIResponder",
        make: Some(nothing),
        own: messages! { "init" "@@:" => init, },
        ..UI
    },
    Kind {
        name: "UIApplication",
        parent: "UIResponder",
        ..UI
    },
    Kind {
        name: "UIScene",
        parent: "UIResponder",
        ..UI
    },
    Kind {
        name: "UIWindowScene",
        parent: "UIScene",
        ..UI
    },
    Kind {
        name: "UISceneSession",
        own: messages! { "role" "@@:" => role, },
        ..UI
    },
    Kind {
        name: "UISceneConnectionOptions",
        ..UI
    },
    Kind {
        name: "UISceneConfiguration",
        own: messages! { "setDelegateClass:" "v@:#" => set_delegate, },
        class: messages! { "configurationWithName:sessionRole:" "@@:@@" => configuration, },
        ..UI
    },
    Kind {
        name: "UITraitCollection",
        own: messages! {
            "displayScale" "d@:" => scale,
            "userInterfaceStyle" "q@:" => style,
        },
        ..UI
    },
    Kind {
        name: "UITraitUserInterfaceStyle",
        ..PLAIN
    },
    Kind {
        name: "UITraitPreferredContentSizeCategory",
        ..PLAIN
    },
    Kind {
        name: "UITraitChangeRegistration",
        ..PLAIN
    },
    Kind {
        name: "UIFontMetrics",
        own: messages! {
            "scaledValueForValue:compatibleWithTraitCollection:" "d@:d@" => scaled,
        },
        class: messages! { "defaultMetrics" "@@:" => metrics, },
        ..PLAIN
    },
    Kind {
        name: "UIPasteboard",
        own: messages! { "string" "@@:" => copied, },
        class: messages! { "generalPasteboard" "@@:" => clipboard, },
        ..PLAIN
    },
    Kind {
        name: "UIView",
        parent: "UIResponder",
        make: Some(View::made),
        own: messages! {
            "initWithFrame:" "@@:{CGRect={CGPoint=dd}{CGSize=dd}}" => init_view,
            "setMultipleTouchEnabled:" "v@:B" => many_touches,
            "layer" "@@:" => layer,
            "bounds" "{CGRect={CGPoint=dd}{CGSize=dd}}@:" => bounds,
            "safeAreaInsets" "{UIEdgeInsets=dddd}@:" => safe_area,
            "traitCollection" "@@:" => traits,
            "registerForTraitChanges:withAction:" "@@:@:" => hear,
        },
        ..UI
    },
    Kind {
        name: "UIWindow",
        parent: "UIView",
        make: Some(|| Arc::new(Window::default())),
        own: messages! {
            "initWithWindowScene:" "@@:@" => init_window,
            "setRootViewController:" "v@:@" => set_root,
            "makeKeyAndVisible" "v@:" => show_window,
        },
        ..UI
    },
    Kind {
        name: "UIViewController",
        parent: "UIResponder",
        make: Some(|| Arc::new(Controller::default())),
        own: messages! {
            "setView:" "v@:@" => set_view,
            "setNeedsStatusBarAppearanceUpdate" "v@:" => clock_changed,
            "presentViewController:animated:completion:" "v@:@B@?" => present,
        },
        ..UI
    },
    Kind {
        name: "UIActivityViewController",
        parent: "UIViewController",
        make: Some(|| Arc::new(Sharing::default())),
        own: messages! { "initWithActivityItems:applicationActivities:" "@@:@@" => init_sharing, },
        ..UI
    },
    Kind {
        name: "UIEvent",
        ..UI
    },
    Kind {
        name: "UITouch",
        own: messages! {
            "locationInView:" "{CGPoint=dd}@:@" => location,
            "timestamp" "d@:" => time,
        },
        ..UI
    },
];

/// `UIEdgeInsets`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

/// `CGPoint`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The phone's screen: its size in points, the pixels of a point, and what is covered of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Device {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub covered: Insets,
    /// The person has it dark.
    pub dark: bool,
    /// How large the person has letters of 17 points.
    pub letters: f64,
}

/// A `UISceneSession`, with its role.
pub struct Session(pub Held);

/// A `UISceneConfiguration`.
struct Configuration {
    delegate: Mutex<Option<Id>>,
}

/// A view.
struct View {
    layer: Held,
    frame: Mutex<Rect>,
    /// Several fingers at a time.
    many: AtomicBool,
    /// What is to be called, and at a change of which trait.
    hears: Mutex<Vec<(String, &'static str)>>,
    /// It is the root of a window that is seen, and has not heard of its size, or of what is covered of it.
    lay: AtomicBool,
    covered: AtomicBool,
    /// It is in such a window.
    seen: AtomicBool,
}

/// A window. Nothing is asked of it that a view answers.
#[derive(Default)]
struct Window {
    root: Mutex<Option<Held>>,
}

/// A `UIViewController`.
#[derive(Default)]
struct Controller {
    view: Mutex<Option<Held>>,
    /// How it last said the clock is to be: a `UIStatusBarStyle`.
    clock: Mutex<i64>,
}

/// A `UIActivityViewController`: the sheet that offers something to be shared.
#[derive(Default)]
struct Sharing {
    items: Mutex<Option<Held>>,
}

/// A finger.
pub struct Touch {
    pub at: Mutex<Point>,
    pub time: Mutex<f64>,
}

impl View {
    fn made() -> Body {
        let layer = Layer {
            of_view: true,
            ..Layer::default()
        };
        Arc::new(View {
            layer: Held::new("CALayer", Arc::new(layer)),
            frame: Mutex::default(),
            many: AtomicBool::new(false),
            hears: Mutex::default(),
            lay: AtomicBool::new(false),
            covered: AtomicBool::new(false),
            seen: AtomicBool::new(false),
        })
    }
}

extern "C" fn role(session: Id, _selector: usize) -> Id {
    body::<Session>(session, "role").0.id()
}

extern "C" fn configuration(_class: Id, _selector: usize, name: Id, role: Id) -> Id {
    const CALL: &str = "configurationWithName:sessionRole:";
    body::<Text>(name, CALL);
    body::<Text>(role, CALL);
    let configuration = Configuration {
        delegate: Mutex::new(None),
    };
    Held::new("UISceneConfiguration", Arc::new(configuration)).lend()
}

extern "C" fn set_delegate(configuration: Id, _selector: usize, class: Id) {
    const CALL: &str = "setDelegateClass:";
    let configuration = body::<Configuration>(configuration, CALL);
    if !keeps_to(class, "UIWindowSceneDelegate") {
        stop!("{CALL} is given a class that does not keep to UIWindowSceneDelegate");
    }
    *locked(&configuration.delegate) = Some(class);
}

extern "C" fn scale(_traits: Id, _selector: usize) -> f64 {
    stage::device().scale
}

/// `UIUserInterfaceStyle`: light, or dark.
extern "C" fn style(_traits: Id, _selector: usize) -> i64 {
    if stage::device().dark { 2 } else { 1 }
}

extern "C" fn metrics(_class: Id, _selector: usize) -> Id {
    static METRICS: LazyLock<Held> = LazyLock::new(|| Held::new("UIFontMetrics", nothing()));
    METRICS.id()
}

/// All sizes grow alike here. On a phone they need not.
extern "C" fn scaled(_metrics: Id, _selector: usize, size: f64, traits: Id) -> f64 {
    body::<super::foundation::Nothing>(
        traits,
        "scaledValueForValue:compatibleWithTraitCollection:",
    );
    size * stage::device().letters / 17.0
}

/// A view that hears of traits is called when one of them has become another.
extern "C" fn hear(view: Id, _selector: usize, traits: Id, action: usize) -> Id {
    const CALL: &str = "registerForTraitChanges:withAction:";
    let this = body::<View>(view, CALL);
    let action = selector_name(action, CALL);
    if answer(view, action).is_none() {
        stop!("{CALL} is given a method {action}, which the view does not have");
    }
    for heard in &body::<Things>(traits, CALL).0 {
        let heard = class_name(heard.id(), CALL);
        if !heard.starts_with("UITrait") {
            stop!("{CALL} is given {heard}, which is no trait");
        }
        locked(&this.hears).push((heard, action));
    }
    Held::new("UITraitChangeRegistration", nothing()).lend()
}

extern "C" fn init_view(view: Id, _selector: usize, frame: Rect) -> Id {
    *locked(&body::<View>(view, "initWithFrame:").frame) = frame;
    view
}

extern "C" fn many_touches(view: Id, _selector: usize, many: bool) {
    let view = body::<View>(view, "setMultipleTouchEnabled:");
    view.many.store(many, Ordering::Release);
}

extern "C" fn layer(view: Id, _selector: usize) -> Id {
    body::<View>(view, "layer").layer.id()
}

extern "C" fn bounds(view: Id, _selector: usize) -> Rect {
    let frame = *locked(&body::<View>(view, "bounds").frame);
    Rect {
        x: 0.0,
        y: 0.0,
        ..frame
    }
}

/// Nothing until the view is seen.
extern "C" fn safe_area(view: Id, _selector: usize) -> Insets {
    if body::<View>(view, "safeAreaInsets")
        .seen
        .load(Ordering::Acquire)
    {
        stage::device().covered
    } else {
        Insets::default()
    }
}

extern "C" fn traits(view: Id, _selector: usize) -> Id {
    body::<View>(view, "traitCollection");
    Held::new("UITraitCollection", nothing()).lend()
}

extern "C" fn init_window(window: Id, _selector: usize, scene: Id) -> Id {
    body::<Window>(window, "initWithWindowScene:");
    if !stage::is_scene(scene) {
        stop!("initWithWindowScene: is given another object than the scene");
    }
    window
}

extern "C" fn set_root(window: Id, _selector: usize, controller: Id) {
    const CALL: &str = "setRootViewController:";
    let window = body::<Window>(window, CALL);
    let root = body::<Controller>(controller, CALL);
    let Some(view) = locked(&root.view).clone() else {
        stop!("{CALL} has no answer yet for a controller without a view");
    };
    let device = stage::device();
    let view = body::<View>(view.id(), CALL);
    *locked(&view.frame) = Rect {
        x: 0.0,
        y: 0.0,
        width: device.width,
        height: device.height,
    };
    let before = locked(&window.root).replace(Held::keep(controller, CALL));
    if before.is_some() {
        stop!("{CALL} has no answer yet for a second one");
    }
}

/// The view hears of its size and of its edges at the end of the turn.
extern "C" fn show_window(window: Id, _selector: usize) {
    const CALL: &str = "makeKeyAndVisible";
    let Some(view) = root_view(window) else {
        stop!("{CALL} is sent to a window without a view: nothing would be seen");
    };
    let view = body::<View>(view.id(), CALL);
    for flag in [&view.seen, &view.lay, &view.covered] {
        flag.store(true, Ordering::Release);
    }
    stage::seen(window);
    if let Some(root) = locked(&body::<Window>(window, CALL).root).clone() {
        ask_clock(root.id());
    }
}

fn root_view(window: Id) -> Option<Held> {
    let window = body::<Window>(window, "the system");
    let root = locked(&window.root).clone()?;
    let controller = body::<Controller>(root.id(), "the system");
    locked(&controller.view).clone()
}

extern "C" fn set_view(controller: Id, _selector: usize, view: Id) {
    const CALL: &str = "setView:";
    let controller = body::<Controller>(controller, CALL);
    body::<View>(view, CALL);
    let before = locked(&controller.view).replace(Held::keep(view, CALL));
    drop(before);
}

/// Asks the controller how the clock is to be, as is done when it is first seen and when it says that it changed.
fn ask_clock(controller: Id) {
    let Some(asked) = answer(controller, "preferredStatusBarStyle") else {
        return;
    };
    // SAFETY: `HEARD` has it with these types, and a class of the program's was seen to say the same.
    let asked =
        unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(Id, usize) -> i64>(asked) };
    // SAFETY: the controller is held.
    let style = pool(|| unsafe { asked(controller, selector("preferredStatusBarStyle")) });
    if ![0, 1, 3].contains(&style) {
        stop!("preferredStatusBarStyle gives {style}, which is no style");
    }
    *locked(&body::<Controller>(controller, "the system").clock) = style;
}

extern "C" fn clock_changed(controller: Id, _selector: usize) {
    body::<Controller>(controller, "setNeedsStatusBarAppearanceUpdate");
    ask_clock(controller);
}

extern "C" fn clipboard(_class: Id, _selector: usize) -> Id {
    static CLIPBOARD: LazyLock<Held> = LazyLock::new(|| Held::new("UIPasteboard", nothing()));
    CLIPBOARD.id()
}

extern "C" fn copied(_clipboard: Id, _selector: usize) -> Id {
    stage::copied().map_or(Id::NONE, |text| string_of(&text).lend())
}

extern "C" fn init_sharing(sheet: Id, _selector: usize, items: Id, activities: Id) -> Id {
    const CALL: &str = "initWithActivityItems:applicationActivities:";
    if activities != Id::NONE {
        stop!("{CALL} has no answer yet for activities of the program's");
    }
    body::<Things>(items, CALL);
    *locked(&body::<Sharing>(sheet, CALL).items) = Some(Held::keep(items, CALL));
    sheet
}

/// A sheet comes up, and the person sends it off or away at once: what it offers is said.
extern "C" fn present(controller: Id, _selector: usize, sheet: Id, _glides: bool, then: usize) {
    const CALL: &str = "presentViewController:animated:completion:";
    if then != 0 {
        stop!("{CALL} has no answer yet for something to be done then");
    }
    if !stage::is_seen(controller) {
        stop!("{CALL} is sent to a controller whose window is not on the screen");
    }
    let items = locked(&body::<Sharing>(sheet, CALL).items).clone();
    let Some(items) = items else {
        stop!("{CALL} is given a sheet with nothing in it");
    };
    for item in &body::<Things>(items.id(), CALL).0 {
        println!(
            "-- offered to be shared: {}",
            body::<Text>(item.id(), CALL).0
        );
    }
}

/// The one view there is fills the window, so a place is the same in both.
extern "C" fn location(touch: Id, _selector: usize, view: Id) -> Point {
    const CALL: &str = "locationInView:";
    if view != Id::NONE {
        body::<View>(view, CALL);
    }
    *locked(&body::<Touch>(touch, CALL).at)
}

extern "C" fn time(touch: Id, _selector: usize) -> f64 {
    *locked(&body::<Touch>(touch, "timestamp").time)
}
