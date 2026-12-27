//! What is called of UIKit, Core Animation, Core Graphics and Foundation, as Apple's documentation declares it.

use std::ffi::{c_char, c_int, c_void};

use oxios_objc::types::{NoBlock, Seconds};
use oxios_objc::{Class, Id, Message, Selector, Type};

/// `CGPoint`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// `CGRect`, with its `CGPoint` and its `CGSize`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub width: f64,
    pub height: f64,
}

/// `UIEdgeInsets`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

// SAFETY: two doubles.
unsafe impl Type for Point {
    fn spell(to: &mut String) {
        to.push_str("{CGPoint=dd}");
    }

    fn say(self, to: &mut String) {
        to.push_str(&format!("({}, {})", self.x, self.y));
    }
}

// SAFETY: four doubles.
unsafe impl Type for Rect {
    fn spell(to: &mut String) {
        to.push_str("{CGRect={CGPoint=dd}{CGSize=dd}}");
    }

    fn say(self, to: &mut String) {
        self.origin.say(to);
        to.push_str(&format!(" {}x{}", self.width, self.height));
    }
}

// SAFETY: four doubles.
unsafe impl Type for Insets {
    fn spell(to: &mut String) {
        to.push_str("{UIEdgeInsets=dddd}");
    }

    fn say(self, to: &mut String) {
        let Insets {
            top,
            left,
            bottom,
            right,
        } = self;
        to.push_str(&format!("({top}, {left}, {bottom}, {right})"));
    }
}

macro_rules! messages {
    ($($name:ident: $class:literal $message:literal $types:ty;)*) => {
        $(pub static $name: Message<$types> = Message::new($class, $message);)*
    };
}

messages! {
    TEXT: c"NSString" c"stringWithUTF8String:" fn(*const c_char) -> Id;
    BYTES: c"NSString" c"UTF8String" fn() -> *const c_char;
    ARRAY_OF: c"NSArray" c"arrayWithObject:" fn(Id) -> Id;
    ALL_OBJECTS: c"NSSet" c"allObjects" fn() -> Id;
    COUNT: c"NSArray" c"count" fn() -> u64;
    OBJECT_AT: c"NSArray" c"objectAtIndex:" fn(u64) -> Id;
    MAIN_LOOP: c"NSRunLoop" c"mainRunLoop" fn() -> Id;

    NEW_LAYER: c"CALayer" c"new" fn() -> Id;
    ADD_LAYER: c"CALayer" c"addSublayer:" fn(Id);
    SET_FRAME: c"CALayer" c"setFrame:" fn(Rect);
    SET_CONTENTS: c"CALayer" c"setContents:" fn(Id);

    BEGIN: c"CATransaction" c"begin" fn();
    NO_ACTIONS: c"CATransaction" c"setDisableActions:" fn(bool);
    COMMIT: c"CATransaction" c"commit" fn();

    LINK: c"CADisplayLink" c"displayLinkWithTarget:selector:" fn(Id, Selector) -> Id;
    LINK_ADD: c"CADisplayLink" c"addToRunLoop:forMode:" fn(Id, Id);
    LINK_PAUSE: c"CADisplayLink" c"setPaused:" fn(bool);
    LINK_TARGET: c"CADisplayLink" c"targetTimestamp" fn() -> Seconds;
    LINK_END: c"CADisplayLink" c"invalidate" fn();

    ON_MAIN: c"NSObject" c"performSelectorOnMainThread:withObject:waitUntilDone:" fn(Selector, Id, bool);
    NEW_TELLER: c"NSObject" c"new" fn() -> Id;

    SESSION_ROLE: c"UISceneSession" c"role" fn() -> Id;
    CONFIGURATION: c"UISceneConfiguration" c"configurationWithName:sessionRole:" fn(Id, Id) -> Id;
    SET_DELEGATE: c"UISceneConfiguration" c"setDelegateClass:" fn(Class);

    NEW_WINDOW: c"UIWindow" c"alloc" fn() -> Id;
    WINDOW_IN: c"UIWindow" c"initWithWindowScene:" fn(Id) -> Id;
    SET_ROOT: c"UIWindow" c"setRootViewController:" fn(Id);
    SHOW_WINDOW: c"UIWindow" c"makeKeyAndVisible" fn();

    NEW_CONTROLLER: c"UIViewController" c"new" fn() -> Id;
    SET_VIEW: c"UIViewController" c"setView:" fn(Id);
    CLOCK_CHANGED: c"UIViewController" c"setNeedsStatusBarAppearanceUpdate" fn();
    PRESENT: c"UIViewController" c"presentViewController:animated:completion:" fn(Id, bool, NoBlock);

    CLIPBOARD: c"UIPasteboard" c"generalPasteboard" fn() -> Id;
    COPIED: c"UIPasteboard" c"string" fn() -> Id;

    NEW_SHARING: c"UIActivityViewController" c"alloc" fn() -> Id;
    SHARING: c"UIActivityViewController" c"initWithActivityItems:applicationActivities:" fn(Id, Id) -> Id;

    INIT_VIEW: c"UIView" c"initWithFrame:" fn(Rect) -> Id;
    MANY_TOUCHES: c"UIView" c"setMultipleTouchEnabled:" fn(bool);
    LAYER: c"UIView" c"layer" fn() -> Id;
    BOUNDS: c"UIView" c"bounds" fn() -> Rect;
    SAFE_AREA: c"UIView" c"safeAreaInsets" fn() -> Insets;
    TRAITS: c"UIView" c"traitCollection" fn() -> Id;
    SCALE: c"UITraitCollection" c"displayScale" fn() -> f64;
    STYLE: c"UITraitCollection" c"userInterfaceStyle" fn() -> i64;
    HEAR: c"UIView" c"registerForTraitChanges:withAction:" fn(Id, Selector) -> Id;
    METRICS: c"UIFontMetrics" c"defaultMetrics" fn() -> Id;
    SCALED: c"UIFontMetrics" c"scaledValueForValue:compatibleWithTraitCollection:" fn(f64, Id) -> f64;

    TOUCH_AT: c"UITouch" c"locationInView:" fn(Id) -> Point;
    TOUCH_TIME: c"UITouch" c"timestamp" fn() -> Seconds;
}

/// `UIUserInterfaceStyleDark`.
pub const DARK: i64 = 2;
/// `UIStatusBarStyleDefault`, `UIStatusBarStyleLightContent`, `UIStatusBarStyleDarkContent`.
pub const CLOCK: (i64, i64, i64) = (0, 1, 3);

/// Called with what `CGDataProviderCreateWithData` was given, once the data is no longer needed.
pub type Release = unsafe extern "C" fn(*mut c_void, *const c_void, usize);

/// `kCGImageAlphaNoneSkipLast`: the fourth byte of a pixel means nothing.
pub const NONE_SKIP_LAST: u32 = 5;
/// `kCGRenderingIntentDefault`.
pub const INTENT_DEFAULT: i32 = 0;

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    pub fn UIApplicationMain(
        count: c_int,
        texts: *mut *mut c_char,
        application: Id,
        delegate: Id,
    ) -> c_int;
}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    pub static NSRunLoopCommonModes: Id;
    pub fn NSHomeDirectory() -> Id;
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    pub safe fn CACurrentMediaTime() -> f64;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    pub static kCGColorSpaceSRGB: Id;

    pub fn CGColorSpaceCreateWithName(name: Id) -> Id;
    pub fn CGColorSpaceRelease(space: Id);
    pub fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const c_void,
        size: usize,
        release: Option<Release>,
    ) -> Id;
    pub fn CGDataProviderRelease(provider: Id);
    pub fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: Id,
        bitmap: u32,
        provider: Id,
        decode: *const f64,
        interpolate: bool,
        intent: i32,
    ) -> Id;
    pub fn CGImageRelease(image: Id);
}
