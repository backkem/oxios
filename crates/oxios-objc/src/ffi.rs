//! The runtime's functions: Apple's "Objective-C Runtime" reference. Those with `objc_retain`'s kind of name are
//! what a compiler calls, and are written down in Clang's "Objective-C Automatic Reference Counting", 7, "Runtime
//! support".

use std::ffi::{c_char, c_void};

use crate::types::{Class, Id, Selector};

/// A method, as the runtime keeps it.
pub type Kept = *mut c_void;

#[link(name = "objc")]
unsafe extern "C" {
    /// Takes and gives what the method it finds does: it is called only as a function of those types.
    pub fn objc_msgSend();
    pub fn sel_registerName(name: *const c_char) -> Selector;

    pub fn objc_getClass(name: *const c_char) -> Id;
    pub fn objc_getProtocol(name: *const c_char) -> Id;
    pub fn objc_allocateClassPair(parent: Class, name: *const c_char, extra: usize) -> Class;
    pub fn objc_registerClassPair(class: Class);
    pub fn class_addMethod(
        class: Class,
        name: Selector,
        function: *const c_void,
        types: *const c_char,
    ) -> bool;
    pub fn class_addProtocol(class: Class, protocol: Id) -> bool;
    pub fn class_getInstanceMethod(class: Class, name: Selector) -> Kept;
    pub fn method_getTypeEncoding(method: Kept) -> *const c_char;
    pub fn object_getClass(object: Id) -> Class;

    pub fn objc_retain(object: Id) -> Id;
    pub fn objc_release(object: Id);
    pub fn objc_autoreleasePoolPush() -> *mut c_void;
    pub fn objc_autoreleasePoolPop(pool: *mut c_void);
}
