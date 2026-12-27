//! Mistakes that a host can make with UIKit, one a name. A phone may let one pass, or fail an hour later; the test
//! ground is to stop at each. They go around the safe crates, which make none of them.

use std::ffi::{c_char, c_void};

use oxios_objc::{Held, Id, Message, NewClass, Selector, class, pool, protocol};
use oxios_uikit::Screen;

/// Makes the mistake of that name.
pub fn make(name: &str, screen: &Screen) {
    match name {
        "class" => a_class(),
        "protocol" => a_protocol(),
        "message" => a_message(),
        "nothing" => a_message_to_nothing(),
        "early" => before_it_is_initialised(),
        "types" => types_of_a_message(),
        "method" => types_of_a_method(),
        "misspelt" => a_misspelt_method(),
        "thread" => another_thread(),
        "released" => after_the_release(),
        "freed" => pixels_freed(),
        "changed" => pixels_changed(),
        "fades" => a_picture_that_fades(),
        "own" => contents_of_a_views_layer(),
        "open" => a_transaction_left_open(),
        "fingers" => one_finger_at_a_time(screen),
        other => panic!("there is no mistake {other}"),
    }
}

/// A class the test ground does not know.
fn a_class() {
    class(c"UIStackView");
}

/// A protocol it does not know.
fn a_protocol() {
    protocol(c"UITableViewDelegate");
}

static NEW_VIEW: Message<fn() -> Id> = Message::new(c"UIView", c"new");

/// A message it does not know.
fn a_message() {
    static HIDE: Message<fn(bool)> = Message::new(c"UIView", c"setHidden:");
    // SAFETY: a new view.
    unsafe { HIDE.send(NEW_VIEW.send_class(), true) }
}

static LAYER: Message<fn() -> Id> = Message::new(c"UIView", c"layer");

/// A message to no object.
fn a_message_to_nothing() {
    // SAFETY: allowed; there is nothing in it.
    unsafe {
        LAYER.send(NEW_VIEW.send_class());
        LAYER.send(Id::NONE);
    }
}

/// A view used that has only got its memory.
fn before_it_is_initialised() {
    static ROOM: Message<fn() -> Id> = Message::new(c"UIView", c"alloc");
    // SAFETY: it is not: the view is not made yet.
    unsafe { LAYER.send(ROOM.send_class()) };
}

/// A message with a number where a yes or no goes: our own check finds it.
fn types_of_a_message() {
    static MANY: Message<fn(i64)> = Message::new(c"UIView", c"setMultipleTouchEnabled:");
    // SAFETY: a new view; the message is not sent.
    unsafe { MANY.send(NEW_VIEW.send_class(), 1) }
}

unsafe extern "C" fn nothing(_self: Id, _selector: Selector) {}

/// A method that takes less than the system passes.
fn types_of_a_method() {
    let touched = nothing as unsafe extern "C" fn(Id, Selector);
    // SAFETY: the class is never used.
    let class =
        unsafe { NewClass::new(c"Wrong", c"UIView").method(c"touchesBegan:withEvent:", touched) };
    class.register();
}

/// A method of a name the system never calls.
fn a_misspelt_method() {
    let touched = nothing as unsafe extern "C" fn(Id, Selector);
    // SAFETY: the class is never used.
    let class = unsafe { NewClass::new(c"Wrong", c"UIView").method(c"layoutSubview", touched) };
    class.register();
}

/// UIKit on a thread of ours.
fn another_thread() {
    let thread = std::thread::spawn(|| {
        // SAFETY: it is not: a view is made on the main thread only.
        pool(|| unsafe { NEW_VIEW.send_class() });
    });
    let _ = thread.join();
}

/// An object used after it was let go.
fn after_the_release() {
    // SAFETY: it is not: nobody holds the view any more.
    unsafe {
        let view = Held::given(NEW_VIEW.send_class()).expect("a view");
        let id = view.id();
        drop(view);
        LAYER.send(id);
    }
}

/// An image over `pixels`, without a word to be told when they are no longer needed.
fn image(pixels: &[u8; 16]) -> Id {
    // SAFETY: the image is as large as the pixels say; that they stay is not so.
    unsafe {
        let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        let none = std::ptr::null_mut();
        let provider = CGDataProviderCreateWithData(none, pixels.as_ptr().cast(), 16, None);
        let image = CGImageCreate(2, 2, 8, 32, 8, space, 5, provider, none.cast(), false, 0);
        CGDataProviderRelease(provider);
        image
    }
}

/// Pixels given back while an image still has them.
fn pixels_freed() {
    let pixels = Box::new([7u8; 16]);
    image(&pixels);
    drop(pixels);
}

/// Pixels written to while an image has them.
fn pixels_changed() {
    let mut pixels = Box::new([7u8; 16]);
    let image = image(&pixels);
    pixels[5] = std::hint::black_box(8);
    // SAFETY: the image is ours.
    unsafe { CGImageRelease(image) };
}

static CONTENTS: Message<fn(Id)> = Message::new(c"CALayer", c"setContents:");

/// A layer's contents set without a word against the fading.
fn a_picture_that_fades() {
    static NEW_LAYER: Message<fn() -> Id> = Message::new(c"CALayer", c"new");
    let pixels = Box::leak(Box::new([7u8; 16]));
    // SAFETY: a new layer and an image.
    unsafe { CONTENTS.send(NEW_LAYER.send_class(), image(pixels)) }
}

/// The contents of the layer that a view brings, which are the view's to set.
fn contents_of_a_views_layer() {
    let pixels = Box::leak(Box::new([7u8; 16]));
    // SAFETY: a layer and an image.
    unsafe { CONTENTS.send(LAYER.send(NEW_VIEW.send_class()), image(pixels)) }
}

/// A transaction begun and not committed.
fn a_transaction_left_open() {
    static BEGIN: Message<fn()> = Message::new(c"CATransaction", c"begin");
    // SAFETY: always allowed.
    unsafe { BEGIN.send_class() }
}

/// The view hears one finger only, and the script has two.
fn one_finger_at_a_time(screen: &Screen) {
    static MANY: Message<fn(bool)> = Message::new(c"UIView", c"setMultipleTouchEnabled:");
    // SAFETY: the window's view.
    unsafe { MANY.send(screen.view(), false) }
}

// As `oxios-uikit` declares them for itself.
#[allow(clashing_extern_declarations)]
unsafe extern "C" {
    static kCGColorSpaceSRGB: Id;
    fn CGColorSpaceCreateWithName(name: Id) -> Id;
    fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const c_void,
        size: usize,
        release: Option<unsafe extern "C" fn(*mut c_void, *const c_void, usize)>,
    ) -> Id;
    fn CGDataProviderRelease(provider: Id);
    fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: Id,
        bitmap: u32,
        provider: Id,
        decode: *const c_char,
        interpolate: bool,
        intent: i32,
    ) -> Id;
    fn CGImageRelease(image: Id);
}
