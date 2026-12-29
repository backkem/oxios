# The test ground, and whose software it is

`cargo oxios run` starts an app for the iPhone on your PC. This page says which software that takes, who fetches it, and under which
licence each part is given out.

**This is a reading by engineers, not legal advice.** It is of 29 December 2026, with wasmshim at its commit `d7523e7`.

In short:

- **Nothing of Apple's is needed, fetched or used** for a run: no SDK, no simulator, no firmware, no library and no font.
- **This repository holds our own code, lists of names, and one font.** It holds no Linux, no emulator and no built program.
- **You fetch the rest yourself**, from the projects that make it. None of what a run without a GPU takes is given out under the GPL.

## What is here

| What | Licence |
|---|---|
| The loader, which stands in for the parts of Apple's system that an app calls | ours: MIT or Apache 2.0 |
| The lists of functions, classes and messages it knows | names and types, written by hand from public documentation |
| Roboto, the one font of the test ground | Apache 2.0; its text is beside it |

[`LINEAGE.md`](../LINEAGE.md) names every source of these. What comes with an app itself, such as Xilem's crates, is in
`Cargo.lock` and is there too.

## What you fetch

For every run:

| What | From | Licence |
|---|---|---|
| [wasmshim](https://github.com/backkem/wasmshim): an ARM64 processor and a Linux for programs, in WebAssembly | GitHub, by you | MIT or Apache 2.0 |
| The crates that wasmshim is built from, Wasmtime among them | crates.io, by cargo | by their own manifests: MIT, Apache 2.0 (some with LLVM's exception), Zlib, Unlicense, BSD-3-Clause and Unicode-3.0, often as a choice; none under the GPL or the LGPL |
| `wasm-tools` | crates.io, by cargo | Apache 2.0, with or without LLVM's exception, or MIT |
| Rust, with its library for ARM64 Linux: that brings the C library musl and LLVM's unwinder, which end up in the loader | rust-lang.org, by rustup | MIT or Apache 2.0; musl MIT; the unwinder Apache 2.0 with LLVM's exception |

There is no Linux kernel among them, and no Linux distribution. wasmshim answers the loader's system calls itself.

Only for an app that uses a GPU, with `cargo oxios run --linux`: three packages of Alpine Linux, which draw by Vulkan. **One of them,
`libgcc`, is under the GPL and the LGPL** ("GPL-2.0-or-later AND LGPL-2.1-or-later", as the package says). `LINEAGE.md` has the
address, the hash and the licence of each.

## If you pass something on

- **A picture of your app** is made of what your app drew, with Roboto or with the font your app brought.
- **A built wasmshim, or the loader**, holds the crates and libraries above. Their licences ask you to pass their notices on
  with them. Nothing here collects those.
- **The image that a run packs** (a `.tar` below `target`) holds your app, the loader and Roboto. With `--linux` it holds the three
  packages too, and then the GPL and the LGPL ask you for more than a notice: among other things, the source. We suggest that you
  don't pass that one on.

## Names

iPhone, iPad, iOS, UIKit and Metal are Apple's names. We use them to say what a program is for and what we stand in for. Oxios is not
Apple's, nor approved by Apple. And the test ground is not iOS, nor Apple's simulator: it runs none of their code.

Apple's own [guidelines](https://www.apple.com/legal/intellectual-property/guidelinesfor3rdparties.html) allow its names in a
phrase such as "for" or "compatible with", and not as part of a product's name. Keep that in mind when you name your app.

If you find something here that is wrong, or know more than we do, please open an issue.
