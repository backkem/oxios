//! Messages to objects.

use std::ffi::{CStr, CString};
use std::marker::PhantomData;
use std::sync::OnceLock;

use crate::ffi;
use crate::record;
use crate::types::{Class, Id, Selector, Spelled, Type};

/// A message: whose it is, its name, and as a function's type what it takes and gives.
///
/// ```ignore
/// static SET_FRAME: Message<fn(Rect)> = Message::new(c"CALayer", c"setFrame:");
/// ```
#[derive(Debug)]
pub struct Message<F> {
    class: &'static CStr,
    name: &'static CStr,
    /// Its name as the runtime keeps it, once its types were found to be the system's.
    selector: OnceLock<Known>,
    types: PhantomData<F>,
}

#[derive(Debug)]
struct Known(Selector);

// SAFETY: a selector is a constant text of the runtime's, and may be used on any thread.
unsafe impl Send for Known {}
// SAFETY: as before.
unsafe impl Sync for Known {}

impl<F> Message<F> {
    /// The message `name` of the objects of `class`, or of the class itself.
    pub const fn new(class: &'static CStr, name: &'static CStr) -> Message<F> {
        Message {
            class,
            name,
            selector: OnceLock::new(),
            types: PhantomData,
        }
    }
}

/// What a message takes and gives.
pub trait Types {
    /// As the runtime spells a method of these types.
    fn spelled() -> Spelled;
}

impl<F: Types> Message<F> {
    /// The selector; at the first call the types are compared with those of `to`'s method. An object may answer a
    /// message without having a method of that name, and then nothing can be said about its types.
    fn selector(&self, to: Id) -> Selector {
        let known = self.selector.get_or_init(|| {
            let selector = selector(self.name);
            // SAFETY: an object and a selector; the text, if there is one, is the runtime's.
            let system = unsafe {
                let method = ffi::class_getInstanceMethod(ffi::object_getClass(to), selector);
                if method.is_null() {
                    return Known(selector);
                }
                let types = ffi::method_getTypeEncoding(method);
                if types.is_null() {
                    return Known(selector);
                }
                CStr::from_ptr(types)
            };
            let (ours, system) = (F::spelled(), system.to_string_lossy());
            assert!(
                ours.is(&system),
                "{} {} has the types {system} and is declared here as {}",
                self.class.to_string_lossy(),
                self.name.to_string_lossy(),
                ours.0
            );
            Known(selector)
        });
        known.0
    }

    /// The line of its being sent.
    fn sent(&self, values: impl FnOnce(&mut String)) {
        record::line(|| {
            let name = self.name.to_string_lossy();
            let mut line = format!("{} {name}", self.class.to_string_lossy());
            values(&mut line);
            line
        });
    }
}

/// The line of what a message gave, if it gives anything.
fn gave<R: Type>(result: R) -> R {
    let mut spelled = String::new();
    R::spell(&mut spelled);
    if spelled != "v" {
        record::line(|| {
            let mut line = "  gives ".to_owned();
            result.say(&mut line);
            line
        });
    }
    result
}

/// The selector of that name.
pub fn selector(name: &CStr) -> Selector {
    // SAFETY: a text that ends.
    unsafe { ffi::sel_registerName(name.as_ptr()) }
}

/// The types as a text of C's.
pub fn text(spelled: Spelled) -> CString {
    CString::new(spelled.0).unwrap_or_default()
}

macro_rules! messages {
    ($($name:ident $type:ident),*) => {
        impl<R: Type, $($type: Type),*> Types for fn($($type),*) -> R {
            fn spelled() -> Spelled {
                let mut all = String::new();
                R::spell(&mut all);
                all.push_str("@:");
                $($type::spell(&mut all);)*
                Spelled(all)
            }
        }

        impl<R: Type, $($type: Type),*> Message<fn($($type),*) -> R> {
            /// Sends it to `to`.
            ///
            /// # Safety
            ///
            /// `to` must be an object that is there, and the message one that does with these values no more than its
            /// documentation says. That its types are right is checked.
            pub unsafe fn send(&self, to: Id $(, $name: $type)*) -> R {
                let selector = self.selector(to);
                self.sent(|line| {
                    $(
                        line.push(' ');
                        $name.say(line);
                    )*
                    let _ = line;
                });
                let send = ffi::objc_msgSend as *const ();
                // SAFETY: the function is called as the method it hands on to.
                let send = unsafe {
                    std::mem::transmute::<
                        *const (),
                        unsafe extern "C" fn(Id, Selector $(, $type)*) -> R,
                    >(send)
                };
                // SAFETY: the caller's word.
                gave(unsafe { send(to, selector $(, $name)*) })
            }

            /// Sends it to its class.
            ///
            /// # Safety
            ///
            /// As for [`Message::send`].
            pub unsafe fn send_class(&self $(, $name: $type)*) -> R {
                let class: Class = crate::class(self.class);
                // SAFETY: the caller's word.
                unsafe { self.send(class.into() $(, $name)*) }
            }
        }
    };
}

messages!();
messages!(a A);
messages!(a A, b B);
messages!(a A, b B, c C);
