//! Classes whose methods are Rust functions.

use std::ffi::{CStr, c_void};

use crate::ffi;
use crate::message::{Types, selector, text};
use crate::object::class;
use crate::types::{Class, Id, Selector, Spelled, Type};

/// A function that can be a method: it takes the object and the selector first.
///
/// # Safety
///
/// [`Method::address`] must give a function of the types that [`Method::spelled`] says.
pub unsafe trait Method: Copy {
    /// Its types as the runtime spells them.
    fn spelled() -> Spelled;

    /// Where it is.
    fn address(self) -> *const c_void;
}

macro_rules! methods {
    ($($type:ident),*) => {
        // SAFETY: the types are those of the function.
        unsafe impl<R: Type, $($type: Type),*> Method
            for unsafe extern "C" fn(Id, Selector $(, $type)*) -> R
        {
            fn spelled() -> Spelled {
                <fn($($type),*) -> R as Types>::spelled()
            }

            fn address(self) -> *const c_void {
                self as *const c_void
            }
        }
    };
}

methods!();
methods!(A);
methods!(A, B);
methods!(A, B, C);

/// A class that is being made.
#[derive(Debug)]
pub struct NewClass(Class);

impl NewClass {
    /// Begins the class `name`, a kind of `parent`. There may be none of that name yet.
    pub fn new(name: &CStr, parent: &CStr) -> NewClass {
        // SAFETY: a class that is there and a text that ends, which is copied.
        let new = unsafe { ffi::objc_allocateClassPair(class(parent), name.as_ptr(), 0) };
        assert!(
            !new.0.is_null(),
            "the class {} is there already",
            name.to_string_lossy()
        );
        NewClass(new)
    }

    /// Gives it the method `name`, in place of its parent's, if that has one.
    ///
    /// # Safety
    ///
    /// The method must do what the documentation of `name` says of it. If the system calls it on any thread, the
    /// function must bear that.
    pub unsafe fn method<M: Method>(self, name: &CStr, method: M) -> NewClass {
        let types = text(M::spelled());
        // SAFETY: a class not yet registered, a selector, and a function of those types; the text is copied.
        let added = unsafe {
            ffi::class_addMethod(self.0, selector(name), method.address(), types.as_ptr())
        };
        assert!(added, "the method {} was not taken", name.to_string_lossy());
        self
    }

    /// Says that it keeps to `protocol`, if the system knows one of that name.
    pub fn keeps_to(self, protocol: Id) -> NewClass {
        if !protocol.is_none() {
            // SAFETY: a class not yet registered and a protocol.
            unsafe { ffi::class_addProtocol(self.0, protocol) };
        }
        self
    }

    /// Finishes it.
    pub fn register(self) -> Class {
        // SAFETY: a class not yet registered.
        unsafe { ffi::objc_registerClassPair(self.0) };
        self.0
    }
}

/// The protocol `name`, or nothing if the system knows none of that name.
pub fn protocol(name: &CStr) -> Id {
    // SAFETY: a text that ends.
    unsafe { ffi::objc_getProtocol(name.as_ptr()) }
}
