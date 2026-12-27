//! The window on the phone's screen: UIKit's window, a view that hears the fingers, and a layer with the picture.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString, c_void};
use std::time::Duration;

use oxios_objc::types::NoBlock;
use oxios_objc::{Held, Id, Selector, class, pool, record};

use crate::app::CLOCK;
use crate::clock::Clock;
use crate::ffi::{self, Insets, Rect};
use crate::{Edges, Picture, Window};

/// The app's window: what an app asks of it, on the main thread.
#[derive(Debug)]
pub struct Screen {
    window: Held,
    controller: Held,
    view: Held,
    layer: Held,
    link: Held,
    /// What the app was last told of its window.
    now: Cell<Option<Window>>,
    /// The size of the layer: that of the picture in it.
    placed: Cell<(f64, f64)>,
    pub(crate) clock: RefCell<Clock>,
    /// Whether a frame is wanted, whether the app is on the screen, and whether the display's link runs.
    wanted: Cell<bool>,
    shown: Cell<bool>,
    runs: Cell<bool>,
}

impl Screen {
    /// Asks for one frame: [`Life::frame`](crate::Life::frame) is called when the display is next ready for a
    /// picture. While the app is away it waits.
    pub fn ask_frame(&self) {
        self.wanted.set(true);
        self.run();
    }

    /// Shows `picture` in all of the window until there is another. One that is not as large as the window in pixels
    /// is stretched to it.
    pub fn show(&self, picture: Picture) {
        let image = image(picture);
        let size = self.now.get().map(|now| (now.width, now.height));
        // A layer fades from one picture to the next unless it is told not to. It has the window's size only with a picture
        // of it: until then the old one stays as it was.
        at_once(|| {
            if let Some((width, height)) = size
                && self.placed.replace((width, height)) != (width, height)
            {
                let frame = Rect {
                    width,
                    height,
                    ..Rect::default()
                };
                // SAFETY: our layer.
                unsafe { ffi::SET_FRAME.send(self.layer.id(), frame) };
            }
            // SAFETY: a layer, and an image, which a layer may be given though it is no object of Objective-C's.
            unsafe { ffi::SET_CONTENTS.send(self.layer.id(), image) }
        });
        // SAFETY: we made it; the layer holds it now.
        unsafe { ffi::CGImageRelease(image) };
    }

    /// How large the person has letters that are drawn `size` points high.
    pub fn letters(&self, size: f64) -> f64 {
        // SAFETY: the system's own measure, and the traits of our view.
        unsafe {
            ffi::SCALED.send(
                ffi::METRICS.send_class(),
                size,
                ffi::TRAITS.send(self.view.id()),
            )
        }
    }

    /// Says what colour the clock is to have, and what else the phone writes over the window: light, for a dark picture, or
    /// dark. Until it is said, the phone goes by whether the person has it dark.
    pub fn clock(&self, light: bool) {
        let (_, light_one, dark_one) = ffi::CLOCK;
        let style = if light { light_one } else { dark_one };
        if CLOCK.replace(style) != style {
            // SAFETY: our controller.
            unsafe { ffi::CLOCK_CHANGED.send(self.controller.id()) };
        }
    }

    /// Offers `text` to be shared: the phone shows a sheet with the ways it has for that. On an iPad this ends the app,
    /// unless its `Info.plist` says that it is for iPhones (`UIDeviceFamily`).
    pub fn share(&self, text: &str) {
        // A text of C's ends at a null.
        let text = CString::new(text.replace('\0', " ")).unwrap_or_default();
        pool(|| {
            // SAFETY: each object is made as its documentation says, and the controller that shows the sheet holds it.
            unsafe {
                let items = ffi::ARRAY_OF.send_class(ffi::TEXT.send_class(text.as_ptr()));
                let sheet = ffi::SHARING.send(ffi::NEW_SHARING.send_class(), items, Id::NONE);
                let sheet = Held::given(sheet).expect("a sheet");
                ffi::PRESENT.send(self.controller.id(), sheet.id(), true, NoBlock::NONE);
            }
        });
    }

    /// The view, for one who puts something of their own into it.
    pub fn view(&self) -> Id {
        self.view.id()
    }

    /// The window as it is, if it is laid out.
    pub fn window(&self) -> Option<Window> {
        self.now.get()
    }

    /// The app's time now, by the clock of the frames.
    pub fn now(&self) -> Duration {
        self.clock.borrow().at(ffi::CACurrentMediaTime())
    }

    /// Makes the window in `scene`, with `controller`, and a view that `view` gives and that hears `step` at each frame, and
    /// `traits` when the person has set the phone otherwise.
    pub(crate) fn new(
        scene: Id,
        controller: Id,
        view: Id,
        step: Selector,
        traits: Selector,
    ) -> Screen {
        // SAFETY: each object is made as its documentation says and is there while it is used. What a method whose
        // name begins with `alloc` or `new` gives is ours; what is handed to another is held by that as well.
        unsafe {
            let given = |object| Held::given(object).expect("the system gives an object");
            let window = given(ffi::WINDOW_IN.send(ffi::NEW_WINDOW.send_class(), scene));
            let view = given(ffi::INIT_VIEW.send(view, Rect::default()));
            ffi::MANY_TOUCHES.send(view.id(), true);
            let layer = given(ffi::NEW_LAYER.send_class());
            ffi::ADD_LAYER.send(ffi::LAYER.send(view.id()), layer.id());

            let link = Held::keep(ffi::LINK.send_class(view.id(), step)).expect("a display link");
            ffi::LINK_PAUSE.send(link.id(), true);
            let main = ffi::MAIN_LOOP.send_class();
            ffi::LINK_ADD.send(link.id(), main, ffi::NSRunLoopCommonModes);

            for heard in [
                c"UITraitUserInterfaceStyle",
                c"UITraitPreferredContentSizeCategory",
            ] {
                let heard = ffi::ARRAY_OF.send_class(class(heard).into());
                ffi::HEAR.send(view.id(), heard, traits);
            }

            let controller = given(controller);
            ffi::SET_VIEW.send(controller.id(), view.id());
            ffi::SET_ROOT.send(window.id(), controller.id());
            Screen {
                window,
                controller,
                view,
                layer,
                link,
                now: Cell::new(None),
                placed: Cell::new((0.0, 0.0)),
                clock: RefCell::new(Clock::new(ffi::CACurrentMediaTime())),
                wanted: Cell::new(false),
                shown: Cell::new(false),
                runs: Cell::new(false),
            }
        }
    }

    /// Brings the window up.
    pub(crate) fn appear(&self) {
        // SAFETY: a window.
        unsafe { ffi::SHOW_WINDOW.send(self.window.id()) }
    }

    /// Looks at the view: the window, if it is another than the app was told of.
    pub(crate) fn laid(&self) -> Option<Window> {
        let view = self.view.id();
        // SAFETY: a view, and the traits it has.
        let (bounds, covered, scale, style) = unsafe {
            let traits = ffi::TRAITS.send(view);
            (
                ffi::BOUNDS.send(view),
                ffi::SAFE_AREA.send(view),
                ffi::SCALE.send(traits),
                ffi::STYLE.send(traits),
            )
        };
        let Insets {
            top,
            left,
            bottom,
            right,
        } = covered;
        let window = Window {
            width: bounds.width,
            height: bounds.height,
            scale,
            covered: Edges {
                top,
                left,
                bottom,
                right,
            },
            dark: style == ffi::DARK,
            letters: self.letters(17.0),
        };
        // A view that is in no window yet has no size, and no scale.
        if bounds.width <= 0.0 || bounds.height <= 0.0 || scale <= 0.0 {
            return None;
        }
        (self.now.replace(Some(window)) != Some(window)).then_some(window)
    }

    /// The app comes to the screen, or leaves it.
    pub(crate) fn comes(&self, shown: bool) {
        self.shown.set(shown);
        let now = ffi::CACurrentMediaTime();
        if shown {
            self.clock.borrow_mut().back(now);
        } else {
            self.clock.borrow_mut().leave(now);
        }
        self.run();
    }

    /// The display is ready for the frame that it shows at `target`: its time, if the app wants one.
    pub(crate) fn due(&self, target: f64) -> Option<Duration> {
        let time = self.clock.borrow_mut().frame(target);
        time.filter(|_| self.wanted.replace(false))
    }

    /// Lets the display's link run while a frame is wanted, and no longer: it would keep the phone awake.
    pub(crate) fn run(&self) {
        let run = self.wanted.get() && self.shown.get();
        if self.runs.replace(run) != run {
            // SAFETY: our link.
            unsafe { ffi::LINK_PAUSE.send(self.link.id(), !run) };
        }
    }

    /// The window is gone: the link lets go of the view, and the view of all else.
    pub(crate) fn close(&self) {
        // SAFETY: our link.
        unsafe { ffi::LINK_END.send(self.link.id()) }
    }
}

/// Changes layers without the fading or gliding that Core Animation gives a change by itself.
fn at_once(change: impl FnOnce()) {
    // SAFETY: what is begun is committed.
    unsafe {
        ffi::BEGIN.send_class();
        ffi::NO_ACTIONS.send_class(true);
        change();
        ffi::COMMIT.send_class();
    }
}

/// An image over the picture's own bytes, ours to release.
fn image(picture: Picture) -> Id {
    /// Core Graphics needs the bytes no more. It may say so on any thread.
    unsafe extern "C" fn over(info: *mut c_void, _data: *const c_void, _size: usize) {
        // SAFETY: what is boxed below, given back once.
        drop(unsafe { Box::from_raw(info.cast::<Vec<u8>>()) });
    }
    let (width, height) = picture.size();
    record::line(|| format!("a picture of {width}x{height}"));
    let pixels = Box::new(picture.into_pixels());
    let (data, size) = (pixels.as_ptr(), pixels.len());
    let info = Box::into_raw(pixels);
    // SAFETY: the bytes stay as they are until `over`; the image holds the provider and the colour space.
    let image = unsafe {
        let space = ffi::CGColorSpaceCreateWithName(ffi::kCGColorSpaceSRGB);
        let provider =
            ffi::CGDataProviderCreateWithData(info.cast(), data.cast(), size, Some(over));
        let image = ffi::CGImageCreate(
            width,
            height,
            8,
            32,
            width * 4,
            space,
            ffi::NONE_SKIP_LAST,
            provider,
            std::ptr::null(),
            false,
            ffi::INTENT_DEFAULT,
        );
        ffi::CGDataProviderRelease(provider);
        ffi::CGColorSpaceRelease(space);
        image
    };
    assert!(!image.is_none(), "no image of {width}x{height}");
    image
}

/// The text that the person copied last, in this app or another. The phone may ask them first whether this app is to have
/// it, and may tell them that it was taken: only for a press that says so.
pub fn copied() -> Option<String> {
    pool(|| {
        // SAFETY: messages as documented; the bytes stay as long as their text, which the pool keeps till here.
        unsafe {
            let text = ffi::COPIED.send(ffi::CLIPBOARD.send_class());
            let bytes = (text != Id::NONE).then(|| CStr::from_ptr(ffi::BYTES.send(text)))?;
            Some(bytes.to_string_lossy().into_owned())
        }
    })
}
