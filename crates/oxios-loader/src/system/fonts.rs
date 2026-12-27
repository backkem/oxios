//! What is needed of Core Text: the fonts that the system has, by the places of their files.
//!
//! This one has a single font, which the test ground lays into every image. Whatever is asked for, that is the best there is:
//! which fonts an iPhone has, and which of them it takes for what, only an iPhone can say.

use std::ffi::c_void;
use std::sync::{Arc, LazyLock};

use super::core_foundation::{Range, file, in_text};
use super::foundation::{Nothing, PLAIN, Text, Things, constant, is_constant, nothing, string_of};
use super::objects::{Held, Id, Kind, body};
use super::{Entry, answers};
use crate::stop::stop;

pub const LIBRARY: &str = "/System/Library/Frameworks/CoreText.framework/CoreText";

pub const ANSWERS: &[Entry] = answers! {
    "_CTFontCollectionCreateFromAvailableFonts" => all,
    "_CTFontCollectionCreateMatchingFontDescriptors" => descriptors,
    "_CTFontCopyFamilyName" => family,
    "_CTFontCreateForString" => for_text,
    "_CTFontCreateForStringWithLanguage" => for_text_in,
    "_CTFontCreateWithFontDescriptor" => font,
    "_CTFontDescriptorCopyAttribute" => attribute,
    "_CTFontDescriptorCreateWithAttributes" => described,
};

pub const VALUES: &[Entry] = &[("_kCTFontURLAttribute", || *URL)];

pub const KINDS: &[Kind] = &[
    Kind {
        name: "CTFontCollection",
        ..PLAIN
    },
    Kind {
        name: "CTFontDescriptor",
        ..PLAIN
    },
    Kind {
        name: "CTFont",
        ..PLAIN
    },
];

/// Where the test ground lays the font, and the name of its family.
const FILE: &str = "/System/Library/Fonts/Roboto-Regular.ttf";
const FAMILY: &str = "Roboto";

static URL: LazyLock<usize> = LazyLock::new(|| constant(string_of("kCTFontURLAttribute")));

/// What a program knows of a font before it has it.
struct Descriptor {
    /// The file's address; one that the program describes itself has none.
    file: Option<Held>,
}

/// Any font is the one.
struct Font;

extern "C" fn all(options: Id) -> Id {
    if options != Id::NONE {
        stop!("_CTFontCollectionCreateFromAvailableFonts has no answer yet for options");
    }
    Held::new("CTFontCollection", nothing()).give()
}

extern "C" fn descriptors(collection: Id) -> Id {
    body::<Nothing>(collection, "_CTFontCollectionCreateMatchingFontDescriptors");
    let one = Descriptor {
        file: Some(file(FILE)),
    };
    let one = Held::new("CTFontDescriptor", Arc::new(one));
    Held::new("NSArray", Arc::new(Things(vec![one]))).give()
}

/// The caller's to let go, or nothing.
extern "C" fn attribute(descriptor: Id, attribute: Id) -> Id {
    const CALL: &str = "_CTFontDescriptorCopyAttribute";
    let descriptor = body::<Descriptor>(descriptor, CALL);
    if !is_constant(attribute, *URL) {
        let asked = &body::<Text>(attribute, CALL).0;
        stop!("{CALL} has no answer yet for {asked}");
    }
    let file = descriptor.file.clone();
    file.map_or(Id::NONE, Held::give)
}

/// Of attributes there are none yet, for a dictionary here is empty.
extern "C" fn described(attributes: Id) -> Id {
    body::<Nothing>(attributes, "_CTFontDescriptorCreateWithAttributes");
    Held::new("CTFontDescriptor", Arc::new(Descriptor { file: None })).give()
}

/// The font that fits best. Its size and how it is bent show in nothing that is answered here.
extern "C" fn font(descriptor: Id, _size: f64, _bent: *const c_void) -> Id {
    body::<Descriptor>(descriptor, "_CTFontCreateWithFontDescriptor");
    Held::new("CTFont", Arc::new(Font)).give()
}

extern "C" fn for_text(font: Id, text: Id, range: Range) -> Id {
    const CALL: &str = "_CTFontCreateForString";
    in_text(text, &range, CALL);
    body::<Font>(font, CALL);
    Held::keep(font, CALL).give()
}

extern "C" fn for_text_in(font: Id, text: Id, range: Range, language: Id) -> Id {
    if language != Id::NONE {
        body::<Text>(language, "_CTFontCreateForStringWithLanguage");
    }
    for_text(font, text, range)
}

extern "C" fn family(font: Id) -> Id {
    body::<Font>(font, "_CTFontCopyFamilyName");
    string_of(FAMILY).give()
}
