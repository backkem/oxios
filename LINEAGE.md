# What goes into this work and is not a Rust crate

For each: what it is, where it was read, its licence and what states it, what is made of it, and where that ends up.
What an app is made of here is this repository's own, but for one crate and the apps that use it: `crates/oxios-xilem`, `programs/life` and
`examples/counter` draw by Xilem, and take two crates from [oxidroid](https://github.com/backkem/oxidroid) (`oxi-view`, `oxidroid-ending`; MIT or
Apache 2.0, its own `LINEAGE.md`). The Rust crates are in `Cargo.lock`, each with its licence in its own manifest. The work
itself is under MIT or Apache 2.0, as its user chooses.

**The rule**, for everything written here: no source file of Apple's is an input. None is copied, translated or given to
a tool, whatever its licence; no SDK, no simulator and no `.tbd` file of Apple's is part of a build. Where a person has
looked something up in Apple's sources, or in what was made from them, it is said below, under "Looked at".

"Facts" are names, numbers and kinds, written down in a form of our own.

## Which functions, and of which library

`crates/oxios-link/libraries/*.txt`. The names were found by building our own programs against nothing: Rust's linker says which
are undefined. That they are all in `/usr/lib/libSystem.B.dylib` was written by hand: rustc asks for `-lSystem` on every
system of Apple's, and `-lc` and `-lm` are other names of it. Which framework has the others was written by hand after the documentation that has each.

Classes and messages are no symbols: a program asks for them by name while it runs. Which there are is written by hand in
`crates/oxios-loader/src/system/{uikit,layers,graphics,foundation,core_foundation,fonts}.rs`, each message with its types.

From the lists `crates/oxios-link` writes the stub libraries a program is linked against. They are used only to build; a
program holds the names of the functions it calls.

## Interfaces declared by hand

Facts: functions' names and types, structures' layouts, constants' values. The declarations are in
`crates/oxios-loader`, `crates/oxios-objc` and `crates/oxios-uikit`. Nothing of the texts is
copied, but for the few words of an error.

| Read | Where, revision | Licence, and what states it | What was taken |
|---|---|---|---|
| the crate `libc`, 0.2.192: `src/unix/mod.rs`, `src/unix/bsd/mod.rs`, `src/unix/bsd/apple/mod.rs`, `src/new/apple/libpthread`; for signals and memory also `src/new/apple/xnu/{arm/_mcontext,mach/arm/_structs,sys/_types/_ucontext}.rs` | crates.io | MIT or Apache 2.0: its manifest | the C library's functions, Apple's numbers of errors, flags, clocks and `sysconf`, `struct stat`, the sizes of the thread structures; the flags of `mmap` and `sigaction`, `struct sigaction`, `stack_t`, `siginfo_t`, `ucontext_t` and the registers in it; the first word of a `pthread_cond_t` made without a call |
| the same crate, for sockets, files and events: `src/unix/bsd/apple/mod.rs`, `src/unix/bsd/mod.rs`; and for Linux's side `src/unix/linux_like/mod.rs`, `src/unix/linux_like/linux/mod.rs`, `src/unix/linux_like/linux/musl/mod.rs` | crates.io | as above | `struct sockaddr_in`, `sockaddr_in6`, `kevent`, `dirent`; the numbers of families, options, flags, errors, commands of `fcntl` and `ioctl`, filters and flags of a queue |
| the crate `mio`, 1.2.6, `src/sys/unix/selector/kqueue.rs` | crates.io | MIT: its manifest | what an event loop asks of a queue: which flags, that it hears of errors in the place of its changes, and how it wakes itself |
| Rust's `library/std/src/sys/sync/thread_parking/darwin.rs`, `sys/thread_local/guard/apple.rs`, `sys/args/unix.rs` | `rust-lang/rust` `20ddd01716a8` | MIT or Apache 2.0: the project's `COPYRIGHT` | the functions of Dispatch and their constants; `_tlv_atexit`, and that it may not be called while a thread's variables are given up |
| the instructions rustc 1.100 writes for `f64::sin_cos` and `f32::sin_cos` | compiled here, 2026-12-26 | our own program | which registers `__sincos_stret` and `__sincosf_stret` give back the sine and the cosine in |
| `llvm/lib/Target/AArch64/AArch64CallingConvention.td` | `llvm/llvm-project`, tag `llvmorg-22.1.0` | Apache 2.0 with LLVM's exception, at its head | which registers the function that finds a thread's variable must keep |
| "Writing ARM64 code for Apple platforms" | developer.apple.com, 2026-12-25 | public documentation: read, nothing of it copied | variadic arguments on the stack and small ones packed there, `x18`, who extends small arguments, the red zone |
| "Determining Instruction Set Characteristics" | developer.apple.com, 2026-12-26 | as above | the names of SHA-3's and SHA-512's instructions, the old ones and the new, and that the answer is 1 or 0 |
| the crate `cpufeatures`, 0.2.17 and 0.3.2: `src/aarch64.rs` | crates.io | MIT or Apache 2.0: its manifest | what a program asks of `sysctlbyname`: a number of four bytes, by those names and by that of `FEAT_DIT` |
| "Threading Programming Guide", "Configuring the Stack Size of a Thread" | developer.apple.com, archive, 2026-12-25 | as above | a secondary thread's stack: 512 KB, at least 16 KB; the first one's: 1 MB |
| `dispatch_semaphore_signal`, `dispatch_semaphore_wait`, `dispatch_time`, `dispatch_time_t` | developer.apple.com, 2026-12-25 | as above | when a waiting thread is woken; that a time is a number only Dispatch understands, by a clock that stands while the phone sleeps |
| the manual pages `intro(2)`, `strerror_r(3)`, `pthread_detach(3)` for iOS | developer.apple.com, archive, 2026-12-25 | as above | the words for each number of an error, and what is given for one without words or for too little room |
| "Objective-C Runtime": `objc_msgSend`, `sel_registerName`, `objc_getClass`, `objc_getProtocol`, `objc_allocateClassPair`, `objc_registerClassPair`, `class_addMethod`, `class_addProtocol`, `class_getInstanceMethod`, `method_getTypeEncoding`, `object_getClass`; `NSObject`'s `alloc`, `new`, `init` | developer.apple.com, 2026-12-25 | as above | the functions; that a method of the class's own is found in the class of the class |
| "Objective-C Runtime Programming Guide", "Type Encodings" | developer.apple.com, archive, 2026-12-25 | as above | the letter of each type |
| "Objective-C Automatic Reference Counting", "Runtime support" | clang.llvm.org, 2026-12-25 | Apache 2.0 with LLVM's exception: the project's | `objc_retain`, `objc_release`, `objc_autoreleasePoolPush`, `objc_autoreleasePoolPop` |
| UIKit: `UIApplicationMain`; `UIApplicationDelegate`'s `application:configurationForConnectingSceneSession:options:`; `UISceneDelegate`'s seven calls; `UIScene`, `UIWindowScene`, `UISceneSession`, `UISceneConfiguration`, `UIWindow`, `UIViewController`, `UIView`, `UIResponder`'s four calls for touches, `UITouch`, `UITraitCollection`; "Specifying the scenes your app supports" | developer.apple.com, 2026-12-25 | as above | what our app calls and is called with, in which order, and which class each comes from |
| UIKit, for the counter: `UITraitChangeObservable`'s `registerForTraitChanges:withAction:`, `UITraitUserInterfaceStyle`, `UITraitPreferredContentSizeCategory`, `UITraitCollection`'s `userInterfaceStyle`; `UIFontMetrics`' `defaultMetrics` and `scaledValueForValue:compatibleWithTraitCollection:`; `UIViewController`'s `preferredStatusBarStyle`, `setNeedsStatusBarAppearanceUpdate` and `presentViewController:animated:completion:`; `UIActivityViewController`; "Restoring your app's state" | developer.apple.com, 2026-12-26 | as above | the same; that a sheet to share needs a place of its own on an iPad; that iOS forgets what an app kept when it crashes at its start |
| `UIUserInterfaceStyle`, `UIStatusBarStyle` and `IUITraitChangeObservable` in .NET's binding | learn.microsoft.com, 2026-12-26 | public documentation: read, nothing of it copied | the numbers of the first two, and what the third takes |
| Core Animation: `CALayer`, `CATransaction`, `CADisplayLink`, `CACurrentMediaTime` | developer.apple.com, 2026-12-25 | as above | the same; that a layer's contents fade in unless the transaction says otherwise, that a view's own layer is the view's |
| Core Graphics: `CGColorSpaceCreateWithName`, `kCGColorSpaceSRGB`, `CGDataProviderCreateWithData`, `CGImageCreate`, their releases, `CGImageAlphaInfo`, `CGColorRenderingIntent`, `CGBitmapInfo` | developer.apple.com, 2026-12-25 | as above | the same; until when the bytes of an image must stay as they are |
| `CGImageAlphaInfo` in .NET's binding | learn.microsoft.com, 2026-12-25 | public documentation: read, nothing of it copied | the number 5 of `kCGImageAlphaNoneSkipLast`, which Apple's pages do not say |
| Foundation: `NSString`'s `stringWithUTF8String:`, `NSSet`'s `allObjects`, `NSArray`'s `count` and `objectAtIndex:`, `NSRunLoop`'s `mainRunLoop`, `NSRunLoopCommonModes` | developer.apple.com, 2026-12-25 | as above | the same |
| Foundation, for the counter: `NSHomeDirectory`, `NSString`'s `UTF8String`, `NSArray`'s `arrayWithObject:` | developer.apple.com, 2026-12-26 | as above | the same |
| `NSObject`'s `performSelectorOnMainThread:withObject:waitUntilDone:` | developer.apple.com, 2026-12-26 | as above | that any thread may send it, that the main one is told in its turn and in the order of the calls |
| `UIPasteboard` for `away`: `generalPasteboard`, `string` | developer.apple.com, 2026-12-26 | as above | what the person copied last is a text or nothing |
| "Information Property List": `UIApplicationSceneManifest`, `UILaunchScreen`, `CFBundleExecutable`, `UISupportedInterfaceOrientations` | developer.apple.com, 2026-12-25 | as above | the keys an app must have to get a scene and all of the screen |
| Wasmtime 50.0.1: `src/runtime/code_memory.rs`, `src/runtime/vm/sys/unix/{mmap,signals,unwind,vm}.rs`, `build.rs` | crates.io | Apache 2.0 with LLVM's exception: its `LICENSE` | what it asks of the system: how memory is reserved, which signals with which flags, what it reads and changes of the registers, that LLVM's `__register_frame` takes one description and libgcc's a table |
| the crate `ash`, 0.38.0, `src/entry.rs` | crates.io | MIT or Apache 2.0: its manifest | the name a program opens Vulkan by on Apple's systems, and the one function it looks up there |
| Core Foundation: `CFArrayGetValueAtIndex`, `CFDictionaryCreate`, `CFGetTypeID`, `CFStringCreateWithBytes`, `CFStringGetBytes`, `CFStringGetLength`, `CFURLCopyFileSystemPath` | developer.apple.com, 2026-12-27 | public documentation: read, nothing of it copied | the functions; what may be nothing; that a length counts as UTF-16 does; that the number of a kind may change; who lets go of what |
| Core Text: `CTFontCollectionCreateFromAvailableFonts`, `CTFontCollectionCreateMatchingFontDescriptors`, `CTFontDescriptorCopyAttribute`, `kCTFontURLAttribute`, `CTFontDescriptorCreateWithAttributes`, `CTFontCreateWithFontDescriptor`, `CTFontCreateForString`, `CTFontCreateForStringWithLanguage`, `CTFontCopyFamilyName` | developer.apple.com, 2026-12-27 | as above | the same; that a font is always given, the best there is |
| `NSSearchPathForDirectoriesInDomains` | developer.apple.com, 2026-12-27 | as above | that it names places in the order to look in them, and some that are not there |
| `NSSearchPathDirectory`, `NSSearchPathDomain` and `CFUrlPathStyle` in .NET's binding | learn.microsoft.com, 2026-12-27 | public documentation: read, nothing of it copied | the numbers of the library directory, of all domains and of a POSIX path |
| `kCFStringEncodingUTF8` in Factor's binding | docs.factorcode.org, 2026-12-27 | as above | its number |
| "Objective-C Automatic Reference Counting", "Runtime support" | clang.llvm.org, 2026-12-27 | Apache 2.0 with LLVM's exception: the project's | `objc_retainAutoreleasedReturnValue` |
| the crate `fontique`, 0.12.0, `src/backend/coretext.rs` | crates.io | Apache 2.0 or MIT: at its head | what Xilem asks where it looks for the fonts of a system, and that it reads their files itself |
| the crate `objc2-core-foundation`, 0.3.2: `src/string.rs`, `url.rs`, `array.rs`, `retained.rs`, which its authors wrote by hand; and `objc2-foundation`, 0.3.2, `src/string.rs`, likewise | crates.io | MIT, Apache 2.0 or Zlib; MIT: their manifests | with what a program calls the functions above, that `CFRetain` and `CFRelease` are given no nothing, and that a text is read by `lengthOfBytesUsingEncoding:` and `UTF8String` |
| the crates `objc2-metal` and `objc2-foundation`, 0.3.2: `src/device.rs`; `src/array.rs` and `src/iter.rs`, which their authors wrote by hand; and `parking_lot_core`, 0.9: `src/thread_parker/unix.rs` | crates.io | MIT; MIT or Apache 2.0: their manifests | what a program asks where it looks for a GPU by Metal and finds none: `MTLCreateSystemDefaultDevice`, an `NSArray` begun `initWithObjects:count:` and walked through `countByEnumeratingWithState:objects:count:`; that a wait is until a time of day |
| The Itanium C++ ABI, exceptions | itanium-cxx-abi.github.io | not opened: the names are as the linker gives them, and what they are called with goes by unread to LLVM's own, which Rust links into the loader | which names belong to it |

Linux's side (`crates/oxios-loader/src/linux.rs`) is declared as POSIX has it, with musl's sizes and Linux's numbers for
ARM64, by the same crate `libc`.

**Our own reading, for a phone to confirm.** Of the C library: that the thread that ends the program gives up its own
variables first (as C++'s standard has `exit` do it); that a stack must be whole pages of 16 KB; Linux's `ENOTSUP` as
Apple's 45; the words for errors, which are the manual's and not a phone's. Of the frameworks: the path each has as a
library, and that a constant is in the one whose documentation names it; `BOOL` spelled `B`; the number 0 of
`kCGRenderingIntentDefault`; that a scene hears it comes to the foreground before its view is laid out, and that its
fingers are taken away before it hears that it goes; that what we make our app of is enough for a phone to start it;
that an app hears of a phone set otherwise while it was away when it comes back, and of the traits before its view is laid
out; that letters of all sizes grow alike, which on a phone they need not; that a sheet to share leaves the app in use; that the 1 of
`UIDeviceFamily` is an iPhone, and that an app for it alone needs no place for that sheet on an iPad. Of its fonts: which there are, that an
app may read their files, which one Xilem then takes for the words of an app that brings none, and which places
`NSSearchPathForDirectoriesInDomains` names; the test ground has one font, Roboto, in `/System/Library/Fonts`. From memory: `struct timeval`'s
smaller second number, `CFRange`, the four bytes of an encoding and the 4 of `NSUTF8StringEncoding`, what `NSFastEnumerationState` holds, that an app which the phone has stopped hears of no interrupted call afterwards, and that `objc_alloc` is `alloc` said shorter.

## Formats written here

The code is our own, written to a published description; no code was copied.

| Format | Where | Described in |
|---|---|---|
| Mach-O: a program read back | `crates/oxios-macho` | `llvm/include/llvm/BinaryFormat/MachO.h`, `llvm/llvm-project`, tag `llvmorg-22.1.0`; Apache 2.0 with LLVM's exception, at its head. What Rust's own linker writes was compared by LLVM's `llvm-objdump` |
| How the stack is walked, a word for each function (`__unwind_info`) | `crates/oxios-macho/src/frames.rs` | `lld/MachO/UnwindInfoSection.cpp`, which writes it, and `llvm/lib/Target/AArch64/MCTargetDesc/AArch64AsmBackend.cpp`, which makes the words, `llvm/llvm-project`, tag `llvmorg-22.1.0`; Apache 2.0 with LLVM's exception, at their heads: read by a summary of each, 2026-12-26. The numbers 2 and 3 of a page's kind, which they take from a header, were seen in the linker's own files. That header, `compact_unwind_encoding.h`, was not opened |
| The same in DWARF's form | `crates/oxios-loader/src/system/unwind.rs` | DWARF 5, sections 6.4 and 7.24, and the ABI's "DWARF for the Arm 64-bit Architecture" for the registers' numbers, from memory; LLVM's unwinder reads it and a test's registers come back right |
| The text of a stub library, version 4 | `crates/oxios-link/src/lib.rs` | `llvm/lib/TextAPI/TextStub.cpp`, the same project, tag and licence |
| tar | `crates/oxios-ground/src/image.rs` | POSIX, `pax`, the `ustar` interchange format |
| PNG, its pixels not compressed | `crates/oxios-ground/src/picture.rs` | the W3C's "Portable Network Graphics"; RFC 1950, RFC 1951 |
| A property list as XML | `crates/oxios-plist` | what is written by hand for an app, and Apple's public "Property List Programming Guide"; base 64 after RFC 4648 |
| A zip, its files not compressed: `.ipa` | `crates/oxios-build/src/ipa.rs` | PKWARE's "APPNOTE.TXT", 6.3.10, from memory; `unzip -t` reads it. That the app is in `Payload` is the form every `.ipa` has |
| The manifest by which a phone installs an app | the same file | "ManifestURL" and its parts, developer.apple.com, 2026-12-26; for the link, "Apple Platform Deployment", support.apple.com, 2026-12-27: public documentation, read and nothing copied |
| A signature in a program: its blobs, their numbers and places, the code directory | `crates/oxios-sign/src/{code,program,seal}.rs` | `llvm/include/llvm/BinaryFormat/MachO.h`, `llvm/llvm-project`, tag `llvmorg-22.1.0`, Apache 2.0 with LLVM's exception, at its head; `src/cmd/internal/codesign/codesign.go`, `golang/go`, BSD, at its head. `llvm-objcopy` writes the same directory |
| The requirement an app is known by | `crates/oxios-sign/src/code.rs` | `anchore/quill` `71af37810dd7`, Apache 2.0: the numbers and the order; what it means in "TN3127: Inside Code Signing: Requirements" |
| What an app may do, in DER | `crates/oxios-sign/src/entitlements.rs` | `aluedeke/go-codesign` `5ed22b985417`, `pkg/codesign/entitlements.go`, MIT; X.690 |
| The list of an app's files, `CodeResources` | `crates/oxios-sign/src/resources.rs` | "TN3126: Inside Code Signing: Hashes"; the rules by name, which every app has, after `aluedeke/go-codesign` `5ed22b985417`, `pkg/codesign/resources.go`, MIT |
| The signature, CMS, and Apple's two attributes in it | `crates/oxios-sign/src/cms.rs` | RFC 5652, RFC 5754; the attributes after the same project's `codesign.go`. OpenSSL reads it |
| A provisioning profile, read | `crates/oxios-sign/src/keys.rs` | "TN3125: Inside Code Signing: Provisioning Profiles" |
| A request for a certificate | the same file | RFC 2986. OpenSSL reads it |

## For a run on the test ground alone

What a run takes, whose it is and under which licence, is in [`docs/test-ground-licences.md`](docs/test-ground-licences.md).

Not here, and never in an app: whoever runs an app with `cargo oxios run --linux DIR` fetches these packages of Alpine Linux
v3.23 for `aarch64`, each below `https://dl-cdn.alpinelinux.org/alpine/v3.23/`, and unpacks them into `DIR`.

| Package | SHA-256 | Licence, as the package says | What for |
|---|---|---|---|
| `community/aarch64/chromium-swiftshader-149.0.7827.53-r0.apk` | `b5f3b265f4f14adf8f92a79520f4688eb242c27cd4eb6cb878a72c6386ccb25e` | BSD-3-Clause; SwiftShader itself Apache 2.0: its project | draws by Vulkan without a GPU |
| `main/aarch64/libgcc-15.2.0-r2.apk` | `eaaafda78fde1c904e1741680ddea91649f051e29a343152c8a4327605704b0f` | GPL-2.0-or-later AND LGPL-2.1-or-later | the library above is linked with it |
| `main/aarch64/musl-1.2.5-r24.apk` | `d7043c549029c98d438e9bc94213b006e5c88540eb58d1f5b0f0d1d56dbf9c98` | MIT | the C library both are linked with |

## Looked at

| What | When, by whom | What became of it |
|---|---|---|
| the crate `object`, 0.40.0, `src/macho.rs` (Apache 2.0 or MIT). Its own first lines say that it is "based heavily on header files from `MacOSX26.2.sdk`" | 2026-12-25, by the builder of the first rung: a search that listed its lines on chained pointers and threads' variables | put aside when those first lines were read; the constants here are LLVM's. Nothing uses the crate |
| the crate `objc2-core-text`, 0.3.2, `src/generated/CTFont.rs`, made by its authors from an SDK's headers | 2026-12-26, by the builder of the counter: a search that listed the lines of two functions, to see who calls them | nothing: the two are only refused here, by their names, which the linker gave |

## Every other file

That is, all that are neither Rust, a manifest (`Cargo.toml`) nor prose (`.md`). `cargo xtask check` refuses one that is
not here, and a line here without its file.

| File | What it is, and where it is from |
|---|---|
| `.cargo/config.toml` | written here |
| `.gitattributes` | written here |
| `.gitignore` | written here |
| `Cargo.lock` | written by cargo: `serde_json` and what it brings, for the tools alone; RustCrypto's crates for signing and what they bring, for the tools alone (`docs/signing.md` names them); and Xilem 0.5.0 with what it brings, for `crates/oxios-xilem`. All are from crates.io, Xilem's at the versions oxidroid has. And oxidroid's two crates, from its public repository, at the commit that `Cargo.toml` names; one of them wants two more on Android alone, which are never compiled here. Among Xilem's, for an iPhone only, are `objc2` and its crates for Core Foundation, Core Text and Foundation (MIT, or also Apache 2.0 or Zlib), which their authors generate from the headers of Apple's SDK: they are the library's, and nothing here is taken from them |
| `LICENSE-APACHE` | the text of the Apache License 2.0 |
| `LICENSE-MIT` | the text of the MIT licence |
| `crates/oxios-ground/fonts/LICENSE.txt` | the text of the Apache License 2.0, as it lies beside the font in oxidroid |
| `crates/oxios-ground/fonts/Roboto-Regular.ttf` | the font Roboto: Copyright 2011 Google Inc., Apache 2.0, whose text is beside it. The font of the tests of Masonry, which Xilem draws with, copied from there by oxidroid and from oxidroid here. It is the one font of the test ground, so that pictures are the same everywhere; no app holds it |
| `crates/oxios-link/libraries/CoreFoundation.txt` | written here, by hand: "Which functions, and of which library", above |
| `crates/oxios-link/libraries/CoreGraphics.txt` | the same |
| `crates/oxios-link/libraries/CoreText.txt` | the same |
| `crates/oxios-link/libraries/Foundation.txt` | the same |
| `crates/oxios-link/libraries/QuartzCore.txt` | the same |
| `crates/oxios-link/libraries/UIKit.txt` | the same |
| `crates/oxios-link/libraries/libSystem.txt` | the same |
| `crates/oxios-link/libraries/libiconv.txt` | the same; the path is what we know it by |
| `crates/oxios-link/libraries/libobjc.txt` | the same |
| `crates/oxios-sign/made-up/key.pem` | made by OpenSSL for the tests: a key that opens nothing |
| `crates/oxios-sign/made-up/leaf.cer` | the same: a certificate for nobody |
| `crates/oxios-sign/made-up/office.cer` | the same: the one above it |
| `crates/oxios-sign/made-up/profile.mobileprovision` | the same: a profile written by hand, signed by OpenSSL |
| `crates/oxios-sign/made-up/root.cer` | the same: the root |
| `examples/counter/Info.plist` | written here, by hand: what an iPhone is told of the app |
| `examples/counter/day.txt` | written here: a script |
| `examples/window/Info.plist` | written here, by hand |
| `examples/window/day.txt` | written here: a script |
| `programs/away/Info.plist` | written here, by hand |
| `programs/away/script.txt` | written here: a script |
| `programs/first/first.txt` | written here: a file for the program to read |
| `programs/life/Info.plist` | written here, by hand |
| `programs/life/day.txt` | written here: a script |
| `programs/life/record.txt` | written here: what the program shows in `day.txt`, as sums, by its own test on Windows |
| `programs/life/taps.txt` | written here: a script, with the taps of `oxi-view`'s own test |
| `programs/life/view.txt` | cut from oxidroid, `crates/oxi-view/tests/record/record.txt`: what its test shows for the same taps |
| `programs/mistakes/Info.plist` | written here, by hand |
| `programs/mistakes/touch.txt` | written here: a script |
| `rust-toolchain.toml` | written here |
