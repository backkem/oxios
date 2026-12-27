//! What a message can carry, and how Objective-C's runtime spells its type: Apple's "Type Encodings", in the
//! "Objective-C Runtime Programming Guide".

use std::ffi::{CStr, c_char, c_void};
use std::fmt::Write;

/// An object, or nothing.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id(pub *mut c_void);

impl Id {
    /// No object.
    pub const NONE: Id = Id(std::ptr::null_mut());

    /// Whether there is none.
    pub fn is_none(self) -> bool {
        self.0.is_null()
    }
}

/// A class, which is an object too.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Class(pub *mut c_void);

impl From<Class> for Id {
    fn from(class: Class) -> Id {
        Id(class.0)
    }
}

/// The name of a message, as the runtime keeps it.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selector(pub *const c_char);

/// An address that is no object.
pub type Pointer = *mut c_void;

/// A type a message can carry.
///
/// # Safety
///
/// It must lie in memory, and be passed to a function of C, as the type of Apple's that [`Type::spell`] spells.
pub unsafe trait Type: Copy {
    /// Writes the type as the runtime spells it.
    fn spell(to: &mut String);

    /// Writes the value for a record: nothing that differs from run to run.
    fn say(self, to: &mut String);
}

macro_rules! types {
    ($($type:ty, $spelled:literal, |$value:ident, $to:ident| $say:expr;)*) => {$(
        // SAFETY: each is the type of C's that the runtime spells so.
        unsafe impl Type for $type {
            fn spell(to: &mut String) {
                to.push_str($spelled);
            }

            fn say(self, $to: &mut String) {
                let $value = self;
                let _ = $say;
            }
        }
    )*};
}

types! {
    (), "v", |_nothing, to| to.write_str("done");
    Id, "@", |id, to| to.write_str(if id.is_none() { "nothing" } else { "an object" });
    Class, "#", |_class, to| to.write_str("a class");
    Selector, ":", |selector, to| if selector.0.is_null() {
        to.write_str("nothing")
    } else {
        // SAFETY: a selector is a text of the runtime's, which it never takes away.
        write!(to, "@{}", unsafe { CStr::from_ptr(selector.0) }.to_string_lossy())
    };
    // `BOOL`, which is C's `bool` on every iPhone there is.
    bool, "B", |yes, to| write!(to, "{yes}");
    // `NSInteger`, `NSUInteger`, `CGFloat`.
    i64, "q", |number, to| write!(to, "{number}");
    u64, "Q", |number, to| write!(to, "{number}");
    f64, "d", |number, to| write!(to, "{number}");
    *const c_char, "*", |text, to| if text.is_null() {
        to.write_str("nothing")
    } else {
        // SAFETY: what a message calls `const char *` is a text that ends.
        write!(to, "{:?}", unsafe { CStr::from_ptr(text) }.to_string_lossy())
    };
}

/// A time in seconds, `CFTimeInterval`: a record says only that it is one.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seconds(pub f64);

// SAFETY: it is a `double`.
unsafe impl Type for Seconds {
    fn spell(to: &mut String) {
        f64::spell(to);
    }

    fn say(self, to: &mut String) {
        to.push_str("a time");
    }
}

/// Where a message takes a block and need not get one: none.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoBlock(*const c_void);

impl NoBlock {
    /// None.
    pub const NONE: NoBlock = NoBlock(std::ptr::null());
}

// SAFETY: a block is an address, and none is null.
unsafe impl Type for NoBlock {
    fn spell(to: &mut String) {
        to.push_str("@?");
    }

    fn say(self, to: &mut String) {
        to.push_str("no block");
    }
}

/// The types of a method's result and of what it takes, as the runtime spells them. Each method takes the object
/// and the selector first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spelled(pub String);

impl Spelled {
    /// Whether `system`, which the runtime gives, means the same.
    ///
    /// The runtime adds numbers, the places of what is passed; letters that say how it is passed (`const`, `in` and
    /// so on); and names behind `@` or in what is only pointed to.
    pub fn is(&self, system: &str) -> bool {
        plain(&self.0) == plain(system)
    }
}

/// The spelling without what [`Spelled::is`] passes over.
fn plain(spelled: &str) -> String {
    let mut plain = String::new();
    let mut letters = spelled.chars().peekable();
    // A structure's name may hold any letter or number.
    let mut name = false;
    while let Some(letter) = letters.next() {
        match letter {
            '=' => name = false,
            '{' => name = true,
            '0'..='9' | 'r' | 'n' | 'N' | 'o' | 'O' | 'R' | 'V' if !name => continue,
            '"' if !name => {
                letters.by_ref().find(|letter| *letter == '"');
                continue;
            }
            _ => (),
        }
        plain.push(letter);
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spelled(text: &str) -> Spelled {
        Spelled(text.to_owned())
    }

    #[test]
    fn the_systems_additions_are_passed_over() {
        assert!(spelled("v@:@").is("v24@0:8@16"));
        assert!(spelled("v@:@").is("v24@0:8@\"UIView\"16"));
        assert!(spelled("v@:").is("Vv16@0:8"));
        assert!(spelled("@@:*").is("@24@0:8r*16"));
        let rect = "{CGRect={CGPoint=dd}{CGSize=dd}}";
        assert!(spelled(&format!("{rect}@:")).is(&format!("{rect}16@0:8")));
    }

    #[test]
    fn another_type_is_another() {
        assert!(!spelled("v@:q").is("v20@0:8B16"));
        assert!(!spelled("v@:").is("v24@0:8@16"));
        assert!(!spelled("{CGPoint=dd}@:").is("{CGSize=dd}16@0:8"));
        assert!(!spelled("{A1=dd}@:").is("{A2=dd}16@0:8"));
    }

    #[test]
    fn a_record_says_no_address() {
        let mut said = String::new();
        Id(std::ptr::dangling_mut()).say(&mut said);
        said.push(' ');
        true.say(&mut said);
        said.push(' ');
        0.5.say(&mut said);
        said.push(' ');
        Seconds(3.0).say(&mut said);
        assert_eq!(said, "an object true 0.5 a time");
    }
}
