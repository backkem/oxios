//! Objective-C's runtime, the least of it: classes, objects, messages, and how long an object stays.
//!
//! The system's classes are tables written by hand ([`Kind`]); a program's own come by the runtime's functions. An
//! object that is let go for the last time is not given back to memory but marked: whoever uses it once more is told
//! what it was. Every address the program hands in as an object is looked up first, so that a wrong one stops the
//! run and does not end it somewhere else.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};

use super::{Entry, answers, core_foundation, fonts, foundation, graphics, layers, threads, uikit};
use crate::stop::stop;

pub const LIBRARY: &str = "/usr/lib/libobjc.A.dylib";

pub const ANSWERS: &[Entry] = answers! {
    "_objc_msgSend" => send,
    "_sel_registerName" => register_name,
    "_objc_getClass" => get_class,
    "_objc_getProtocol" => get_protocol,
    "_objc_alloc" => alloc_object,
    "_objc_allocateClassPair" => allocate_class,
    "_objc_registerClassPair" => register_class,
    "_class_addMethod" => add_method,
    "_class_addProtocol" => add_protocol,
    "_class_getInstanceMethod" => get_method,
    "_method_getTypeEncoding" => types_of,
    "_object_getClass" => class_of,
    "_objc_retain" => retain,
    "_objc_release" => release,
    "_objc_retainAutoreleasedReturnValue" => retain,
    "_objc_autoreleasePoolPush" => push_pool,
    "_objc_autoreleasePoolPop" => pop_pool,
};

/// The address of an object, or 0 for none.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id(pub usize);

impl Id {
    pub const NONE: Id = Id(0);
}

/// What an object is beyond its class.
pub type Body = Arc<dyn Any + Send + Sync>;

/// A class of the system's.
pub struct Kind {
    pub name: &'static str,
    /// None is there before its parent.
    pub parent: &'static str,
    /// Whether it is used on the main thread only.
    pub main: bool,
    /// What a new object of it has; none is made by a program where this is missing.
    pub make: Option<fn() -> Body>,
    /// The messages its objects answer, each with its types as the runtime spells them, and those it answers itself.
    pub own: &'static [Answer],
    pub class: &'static [Answer],
}

/// A message, its types and what answers it.
pub type Answer = (&'static str, &'static str, fn() -> usize);

/// The functions of a [`Kind`].
macro_rules! messages {
    ($($name:literal $types:literal => $function:expr,)*) => {
        &[$(($name, $types, || $function as *const () as usize)),*]
    };
}
pub(super) use messages;

struct Object {
    /// The class; of a class, what holds the messages to itself.
    class: Id,
    /// How many hold it. Of a class it means nothing.
    held: AtomicUsize,
    /// Whether it was told to begin: an object is of no use between `alloc` and `init`.
    begun: AtomicBool,
    body: Mutex<Option<Body>>,
}

struct Class {
    name: String,
    parent: Id,
    methods: Mutex<BTreeMap<String, &'static Method>>,
    /// Of the system's.
    kind: Option<&'static Kind>,
    registered: AtomicBool,
    protocols: Mutex<Vec<String>>,
}

struct Method {
    types: CString,
    function: usize,
}

struct Protocol(&'static str);

/// Every object that was ever there, by its address; every class by its name; and every selector.
static OBJECTS: Mutex<BTreeSet<usize>> = Mutex::new(BTreeSet::new());
static SELECTORS: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());
static NAMES: Mutex<BTreeMap<usize, &'static str>> = Mutex::new(BTreeMap::new());
static CLASSES: LazyLock<Mutex<BTreeMap<String, Id>>> = LazyLock::new(|| {
    let mut classes = BTreeMap::new();
    let all = [
        foundation::KINDS,
        core_foundation::KINDS,
        fonts::KINDS,
        graphics::KINDS,
        layers::KINDS,
        uikit::KINDS,
    ];
    for kind in all.into_iter().flatten() {
        let parent = classes.get(kind.parent).copied().unwrap_or(Id::NONE);
        let class = pair(kind.name.to_owned(), parent, Some(kind));
        let tables = [
            (class, kind.own),
            (object(class, "a class").class, kind.class),
        ];
        for (class, table) in tables {
            for (name, types, function) in table {
                let method = Method {
                    types: CString::new(*types).unwrap_or_default(),
                    function: function(),
                };
                locked(&of_class(class).methods)
                    .insert((*name).to_owned(), Box::leak(Box::new(method)));
            }
        }
        of_class(class).registered.store(true, Ordering::Release);
        classes.insert(kind.name.to_owned(), class);
    }
    Mutex::new(classes)
});

pub fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes an object, held once.
fn make(class: Id, body: Option<Body>, begun: bool) -> Id {
    let object = Object {
        class,
        held: AtomicUsize::new(1),
        begun: AtomicBool::new(begun),
        body: Mutex::new(body),
    };
    let object = (&raw const *Box::leak(Box::new(object))).expose_provenance();
    locked(&OBJECTS).insert(object);
    Id(object)
}

/// A class, and the one that holds the messages to itself.
fn pair(name: String, parent: Id, kind: Option<&'static Kind>) -> Id {
    let class = |parent| Class {
        name: name.clone(),
        parent,
        methods: Mutex::default(),
        kind,
        registered: AtomicBool::new(false),
        protocols: Mutex::default(),
    };
    let of_parent = match parent {
        Id::NONE => Id::NONE,
        parent => object(parent, "a class").class,
    };
    let own = make(Id::NONE, Some(Arc::new(class(of_parent))), true);
    make(own, Some(Arc::new(class(parent))), true)
}

/// The object at `id`, which must be one that is there.
fn object(id: Id, call: &str) -> &'static Object {
    if !locked(&OBJECTS).contains(&id.0) {
        stop!("{call} is given {:#x}, which is no object", id.0);
    }
    // SAFETY: an object made by `make`, which none is ever taken away from memory.
    let object = unsafe { &*std::ptr::with_exposed_provenance::<Object>(id.0) };
    if object.held.load(Ordering::Acquire) == 0 {
        stop!(
            "{call} is given an object that was let go: it was of {}",
            of_class(object.class).name
        );
    }
    object
}

fn of_class(id: Id) -> Arc<Class> {
    body(id, "the runtime")
}

/// What the object at `id` is beyond its class, which must be a `T`.
pub fn body<T: Any + Send + Sync>(id: Id, call: &str) -> Arc<T> {
    let object = object(id, call);
    let body = locked(&object.body).clone();
    match body.and_then(|body| body.downcast::<T>().ok()) {
        Some(body) => body,
        None => stop!("{call} is given what it cannot use: {}", name(id)),
    }
}

/// The name of an object's class.
fn name(id: Id) -> String {
    let object = object(id, "the runtime");
    if object.class == Id::NONE {
        return "a class".to_owned();
    }
    of_class(object.class).name.clone()
}

/// The name of the class of the object at `id`.
pub fn kind_of(id: Id, call: &str) -> String {
    object(id, call);
    name(id)
}

/// The class `name`, or an end that names it.
pub fn class(name: &str) -> Id {
    match locked(&CLASSES).get(name) {
        Some(class) => *class,
        None => stop!("the class {name} has no answer yet"),
    }
}

/// The name of the class `class`.
pub fn class_name(class: Id, call: &str) -> String {
    body::<Class>(class, call).name.clone()
}

/// Whether the class `class` says that it keeps to `protocol`.
pub fn keeps_to(class: Id, protocol: &str) -> bool {
    locked(&of_class(class).protocols)
        .iter()
        .any(|name| name == protocol)
}

/// An object that is held by the system's side.
#[derive(PartialEq, Eq)]
pub struct Held(Id);

impl Held {
    /// A new object of the class `name`, with `body`.
    pub fn new(name: &str, body: Body) -> Held {
        Held(make(class(name), Some(body), true))
    }

    /// Holds the program's object `id` as well.
    pub fn keep(id: Id, call: &str) -> Held {
        object(id, call).held.fetch_add(1, Ordering::AcqRel);
        Held(id)
    }

    pub fn id(&self) -> Id {
        self.0
    }

    /// Hands it to the program, which lets it go.
    pub fn give(self) -> Id {
        let id = self.0;
        std::mem::forget(self);
        id
    }

    /// Hands it to the program for as long as the pool of this thread stays.
    pub fn lend(self) -> Id {
        let id = self.0;
        POOLS.with_borrow_mut(|pools| match pools.last_mut() {
            Some(pool) => pool.push(self),
            None => stop!("there is no pool on this thread for {}", name(id)),
        });
        id
    }
}

impl Clone for Held {
    fn clone(&self) -> Held {
        Held::keep(self.0, "the system")
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let object = object(self.0, "the system");
        if object.held.fetch_sub(1, Ordering::AcqRel) == 1 {
            // What it holds is let go when nobody looks at it any more.
            let body = locked(&object.body).take();
            drop(body);
        }
    }
}

/// Whether an object is still there.
pub fn is_held(id: Id) -> bool {
    // SAFETY: as in `object`; the system only asks for one it has made.
    let object = unsafe { &*std::ptr::with_exposed_provenance::<Object>(id.0) };
    object.held.load(Ordering::Acquire) > 0
}

/// How many objects of each class are held, the classes themselves left out.
pub fn left() -> BTreeMap<String, usize> {
    let mut left = BTreeMap::new();
    let objects = locked(&OBJECTS).clone();
    for id in objects {
        // SAFETY: as in `object`.
        let object = unsafe { &*std::ptr::with_exposed_provenance::<Object>(id) };
        let class = object.class;
        // A class's own class is that of messages to itself, which has none.
        if object.held.load(Ordering::Acquire) > 0
            && class != Id::NONE
            && self::object(class, "the runtime").class != Id::NONE
        {
            *left.entry(of_class(class).name.clone()).or_insert(0) += 1;
        }
    }
    left
}

/// The method for the message `name` that the objects of `class` have.
fn method(mut class: Id, name: &str) -> Option<&'static Method> {
    while class != Id::NONE {
        let this = of_class(class);
        if let Some(method) = locked(&this.methods).get(name) {
            return Some(method);
        }
        class = this.parent;
    }
    None
}

/// The program's own function for the message `name`, if the class of `id` has one: for the system to call. Its types
/// were looked at when it was added.
pub fn answer(id: Id, name: &str) -> Option<usize> {
    let object = object(id, "the system");
    method(object.class, name).map(|method| method.function)
}

/// The address of the selector `name`.
pub fn selector(name: &str) -> usize {
    let mut selectors = locked(&SELECTORS);
    if let Some(selector) = selectors.get(name) {
        return *selector;
    }
    let text = CString::new(name).unwrap_or_default().into_raw();
    let selector = text.expose_provenance();
    selectors.insert(name.to_owned(), selector);
    locked(&NAMES).insert(selector, Box::leak(name.to_owned().into_boxed_str()));
    selector
}

/// The name of the selector at `selector`.
pub fn selector_name(selector: usize, call: &str) -> &'static str {
    match locked(&NAMES).get(&selector) {
        Some(name) => name,
        None => stop!("{call} is given {selector:#x}, which is no selector"),
    }
}

/// `objc_msgSend`: finds the method and goes on in it, as if it had been called itself. All that may hold a value of
/// the call is kept over the search: the registers of arguments, those of numbers, and `x8`.
#[unsafe(naked)]
unsafe extern "C" fn send() {
    std::arch::naked_asm!(
        "stp x29, x30, [sp, #-224]!",
        "mov x29, sp",
        "stp x0, x1, [sp, #16]",
        "stp x2, x3, [sp, #32]",
        "stp x4, x5, [sp, #48]",
        "stp x6, x7, [sp, #64]",
        "str x8, [sp, #80]",
        "stp q0, q1, [sp, #96]",
        "stp q2, q3, [sp, #128]",
        "stp q4, q5, [sp, #160]",
        "stp q6, q7, [sp, #192]",
        "bl {find}",
        "mov x16, x0",
        "ldp q6, q7, [sp, #192]",
        "ldp q4, q5, [sp, #160]",
        "ldp q2, q3, [sp, #128]",
        "ldp q0, q1, [sp, #96]",
        "ldr x8, [sp, #80]",
        "ldp x6, x7, [sp, #64]",
        "ldp x4, x5, [sp, #48]",
        "ldp x2, x3, [sp, #32]",
        "ldp x0, x1, [sp, #16]",
        "ldp x29, x30, [sp], #224",
        "br x16",
        find = sym find,
    )
}

extern "C" fn find(to: Id, selector: usize) -> usize {
    let message = selector_name(selector, "_objc_msgSend");
    if to == Id::NONE {
        stop!("{message} is sent to nothing: allowed, and hardly meant");
    }
    let object = object(to, message);
    let Some(found) = method(object.class, message) else {
        stop!("the message {message} to {} has no answer yet", name(to));
    };
    // A method may be of a parent that is for any thread: whose object it is decides.
    let main = of_class(object.class).kind.is_some_and(|kind| kind.main);
    if main && !threads::is_first() {
        stop!(
            "{message} is sent to {} on another thread than the first",
            name(to)
        );
    }
    let begins = message.starts_with("init");
    if !begins && !object.begun.load(Ordering::Acquire) {
        stop!(
            "{message} is sent to a {} before it was initialised",
            name(to)
        );
    }
    if begins {
        object.begun.store(true, Ordering::Release);
    }
    found.function
}

/// The text at `text`.
///
/// # Safety
///
/// It is one that ends.
pub unsafe fn text(text: *const c_char, call: &str) -> String {
    if text.is_null() {
        stop!("{call} is given no text");
    }
    // SAFETY: the caller's word.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

unsafe extern "C" fn register_name(name: *const c_char) -> usize {
    // SAFETY: the program's text.
    selector(&unsafe { text(name, "_sel_registerName") })
}

/// On a phone it gives nothing for a name that is not known; here the run stops, for then our list lacks it.
unsafe extern "C" fn get_class(name: *const c_char) -> Id {
    // SAFETY: the program's text.
    class(&unsafe { text(name, "_objc_getClass") })
}

unsafe extern "C" fn get_protocol(name: *const c_char) -> Id {
    static MADE: OnceLock<Vec<(&str, Id)>> = OnceLock::new();
    // SAFETY: the program's text.
    let name = unsafe { text(name, "_objc_getProtocol") };
    let made = MADE.get_or_init(|| {
        let protocol = |name: &&'static str| {
            let body = Arc::new(Protocol(name));
            (*name, Held::new("Protocol", body).give())
        };
        uikit::PROTOCOLS.iter().map(protocol).collect()
    });
    match made.iter().find(|(known, _)| *known == name) {
        Some((_, protocol)) => *protocol,
        None => stop!("the protocol {name} has no answer yet"),
    }
}

unsafe extern "C" fn allocate_class(parent: Id, name: *const c_char, extra: usize) -> Id {
    if extra != 0 {
        stop!("_objc_allocateClassPair has no answer yet for more than a class");
    }
    // SAFETY: the program's text.
    let name = unsafe { text(name, "_objc_allocateClassPair") };
    let kind = body::<Class>(parent, "_objc_allocateClassPair").kind;
    if locked(&CLASSES).contains_key(&name) {
        return Id::NONE;
    }
    pair(name, parent, kind)
}

extern "C" fn register_class(class: Id) {
    let this = body::<Class>(class, "_objc_registerClassPair");
    if this.registered.swap(true, Ordering::AcqRel) {
        stop!("the class {} is registered twice", this.name);
    }
    locked(&CLASSES).insert(this.name.clone(), class);
}

/// A method that the system calls must have the types it calls it with; and one of a name that it never calls is a
/// slip, unless its name says that it is the program's own.
unsafe extern "C" fn add_method(
    class: Id,
    selector: usize,
    function: *const c_void,
    types: *const c_char,
) -> bool {
    const CALL: &str = "_class_addMethod";
    let this = body::<Class>(class, CALL);
    let name = selector_name(selector, CALL);
    // SAFETY: the program's text.
    let types = unsafe { text(types, CALL) };
    let known = uikit::HEARD.iter().find(|(heard, _)| *heard == name);
    match known {
        Some((_, right)) if *right != types => stop!(
            "the method {name} of {} is of the types {types}, and is called with {right}",
            this.name
        ),
        None if !name.starts_with("oxios") => stop!(
            "the method {name} of {} is one the system does not call",
            this.name
        ),
        _ => (),
    }
    let method = Method {
        types: CString::new(types).unwrap_or_default(),
        function: function.expose_provenance(),
    };
    let mut methods = locked(&this.methods);
    if methods.contains_key(name) {
        return false;
    }
    methods.insert(name.to_owned(), Box::leak(Box::new(method)));
    true
}

extern "C" fn add_protocol(class: Id, protocol: Id) -> bool {
    let this = body::<Class>(class, "_class_addProtocol");
    let name = body::<Protocol>(protocol, "_class_addProtocol").0;
    let mut protocols = locked(&this.protocols);
    if protocols.iter().any(|known| known == name) {
        return false;
    }
    protocols.push(name.to_owned());
    true
}

/// What a program gets as a `Method` is the address of ours.
extern "C" fn get_method(class: Id, selector: usize) -> *const c_void {
    let name = selector_name(selector, "_class_getInstanceMethod");
    body::<Class>(class, "_class_getInstanceMethod");
    match method(class, name) {
        Some(method) => (&raw const *method).cast(),
        None => std::ptr::null(),
    }
}

unsafe extern "C" fn types_of(method: *const c_void) -> *const c_char {
    // SAFETY: what `get_method` gave, which stays.
    unsafe { &*method.cast::<Method>() }.types.as_ptr()
}

extern "C" fn class_of(id: Id) -> Id {
    if id == Id::NONE {
        return id;
    }
    object(id, "_object_getClass").class
}

extern "C" fn retain(id: Id) -> Id {
    if id != Id::NONE {
        Held::keep(id, "_objc_retain").give();
    }
    id
}

pub extern "C" fn release(id: Id) {
    if id != Id::NONE {
        object(id, "_objc_release");
        drop(Held(id));
    }
}

/// `+alloc`: an object of the class, or of what the program made of it, not yet begun.
pub extern "C" fn alloc(class: Id, _selector: usize) -> Id {
    let this = body::<Class>(class, "alloc");
    let Some(make_body) = this.kind.and_then(|kind| kind.make) else {
        stop!("a new {} has no answer yet", this.name);
    };
    if !this.registered.load(Ordering::Acquire) {
        stop!("the class {} is used before it is registered", this.name);
    }
    make(class, Some(make_body()), false)
}

/// A shorter way to say `+alloc`.
extern "C" fn alloc_object(class: Id) -> Id {
    alloc(class, 0)
}

/// `+new`: `alloc` and `init`.
pub extern "C" fn new(class: Id, selector: usize) -> Id {
    let id = alloc(class, selector);
    object(id, "new").begun.store(true, Ordering::Release);
    id
}

pub extern "C" fn init(id: Id, _selector: usize) -> Id {
    id
}

/// A new object of the program's class `class`, for the system.
pub fn instance(class: Id) -> Held {
    Held(new(class, 0))
}

thread_local! {
    static POOLS: RefCell<Vec<Vec<Held>>> = const { RefCell::new(Vec::new()) };
}

/// Gives the pool's number, from 1.
extern "C" fn push_pool() -> usize {
    POOLS.with_borrow_mut(|pools| {
        pools.push(Vec::new());
        pools.len()
    })
}

/// Ends the pool and those that were begun after it.
extern "C" fn pop_pool(pool: usize) {
    while let Some(ended) = POOLS.with_borrow_mut(|pools| {
        let ends = pool > 0 && pools.len() >= pool;
        ends.then(|| pools.pop()).flatten()
    }) {
        // Letting go may call the program, which may use a pool.
        drop(ended);
    }
}

/// Runs `inside` with a pool of its own.
pub fn pool<R>(inside: impl FnOnce() -> R) -> R {
    let pool = push_pool();
    let result = inside();
    pop_pool(pool);
    result
}
