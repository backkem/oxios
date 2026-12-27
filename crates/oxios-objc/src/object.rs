//! Objects and how long they stay.

use std::ffi::CStr;

use crate::ffi;
use crate::types::{Class, Id};

/// An object that is ours too, and is let go when this is dropped.
#[derive(Debug, PartialEq, Eq)]
pub struct Held(Id);

impl Held {
    /// Takes over an object the system gave away: from a method whose name begins with `alloc`, `new` or `copy`, or
    /// from a function of C with `Create` or `Copy` in its name.
    ///
    /// # Safety
    ///
    /// The object must be one, and its giver must have left it to us.
    pub unsafe fn given(object: Id) -> Option<Held> {
        (!object.is_none()).then_some(Held(object))
    }

    /// Holds an object that somebody else holds so far.
    ///
    /// # Safety
    ///
    /// The object must be one that is there.
    pub unsafe fn keep(object: Id) -> Option<Held> {
        // SAFETY: the caller's object, or nothing, which is given back.
        unsafe { Held::given(ffi::objc_retain(object)) }
    }

    /// The object, which stays as long as this does.
    pub fn id(&self) -> Id {
        self.0
    }
}

impl Clone for Held {
    fn clone(&self) -> Held {
        // SAFETY: we hold it.
        Held(unsafe { ffi::objc_retain(self.0) })
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: we hold it, and no longer.
        unsafe { ffi::objc_release(self.0) }
    }
}

/// The class `name`, or the program's end: the framework that has it was not loaded, or iOS has it no more.
pub fn class(name: &CStr) -> Class {
    // SAFETY: a text that ends.
    let class = unsafe { ffi::objc_getClass(name.as_ptr()) };
    assert!(
        !class.is_none(),
        "there is no class {}",
        name.to_string_lossy()
    );
    Class(class.0)
}

/// Runs `inside`. What the system hands out meanwhile, without giving it away, is let go after it.
pub fn pool<R>(inside: impl FnOnce() -> R) -> R {
    /// So that it ends after a panic as well.
    struct Pool(*mut std::ffi::c_void);
    impl Drop for Pool {
        fn drop(&mut self) {
            // SAFETY: the pool begun below, on this thread, and none in it is open any more.
            unsafe { ffi::objc_autoreleasePoolPop(self.0) }
        }
    }
    // SAFETY: it may be called at any time.
    let _pool = Pool(unsafe { ffi::objc_autoreleasePoolPush() });
    inside()
}
