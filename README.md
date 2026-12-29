# oxios

iPhone apps in pure Rust, built on Windows or Linux. No Mac, no Xcode, no Apple SDK. And a way to run the very same file on
your PC, without an iPhone.

```sh
cargo oxios build -p counter
```

Run that in this folder and you get `target/oxios/counter.app`: the app's folder, with its program and its `Info.plist`.

> **This is a preview, and nothing of it has run on an iPhone yet.** Expect missing pieces and breaking changes. An iPhone only
> starts apps that are signed. `cargo oxios` can sign one with your own Apple developer account:
> [docs/signing.md](docs/signing.md) has the steps. Without an account, apps run on the test ground below.

You need [Rust](https://rustup.rs) installed by `rustup`. It picks the version this folder asks for by itself.

## Run it on your PC

An app needs somebody to touch it, so a run takes a script: tap here, turn the phone, go away, come back. Or stay away until the
phone stops the app, lose the network, copy a text. `crates/oxios-loader/src/system/uikit/script.rs` lists every line of one.

The test ground stands on [wasmshim](https://github.com/backkem/wasmshim), which runs ARM64 Linux programs on any PC. Get it once;
building it takes some minutes:

```sh
git clone https://github.com/backkem/wasmshim ../wasmshim
cargo install --locked wasm-tools@1.261.0
cargo oxios wasmshim ../wasmshim
```

Then run the counter:

```sh
cargo oxios run -p counter --script examples/counter/day.txt
```

The app's screen comes out as PNG files, wherever the script asks for one: in `target/pictures/counter`.

**It isn't iOS.** The program is the real one, instruction for instruction. What answers it is ours: a small ARM64 Linux
program that stands in for the parts of the C library, Objective-C and UIKit that these apps use, written from public
documentation. It is strict on purpose. A function, class or message it doesn't know stops the run and is named, and so does
a mistake that a phone might forgive: UIKit on the wrong thread, an object used after it was released, a picture that would
be stretched. Whether our answers are the right ones, only a phone can say.

## A whole app

This is all of `counter`'s Rust code. The screen is a [Xilem](https://docs.rs/xilem_masonry) view, and `Plain` gives it
Xilem's standard look.

```rust
use oxios_xilem::{App, Device, Plain};
use xilem_masonry::WidgetView;
use xilem_masonry::view::{MainAxisAlignment, flex_col, label, text_button};

/// The app: all it knows.
struct Counter {
    count: u32,
}

impl App for Counter {
    type Look = Plain;

    fn begin(kept: &[u8], _: &Device) -> Counter {
        Counter {
            count: kept.try_into().map_or(0, u32::from_le_bytes),
        }
    }

    fn view(&mut self) -> impl WidgetView<Counter> + use<> {
        flex_col((
            label(self.count.to_string()).text_size(48.0),
            text_button("One more", |app: &mut Counter| app.count += 1),
        ))
        .main_axis_alignment(MainAxisAlignment::Center)
    }

    /// So that the count is there again when iOS has ended the app out of sight.
    fn kept(&self) -> Vec<u8> {
        self.count.to_le_bytes().to_vec()
    }
}

oxios_xilem::app!(Counter);
```

The only other files it needs are its `Cargo.toml` and `Info.plist`, both in `examples/counter`. If you know
[oxidroid](https://github.com/backkem/oxidroid): it's the same app as over there, with another first line and another last one.

`oxios-xilem` takes care of what people expect from any app:

- It is drawn again at once when the phone is turned, switched between light and dark, or set to larger letters.
- It is told how much the camera and the rounded corners cover, so that it can keep its content clear of them.
- What it kept is there again after the phone has ended it in the background.
- If it panicked, it says so at the next start, with a way to share the report.

To see all of that at once, crash included, run `programs/life`. It is a counter too, with its own colours for day and night:

```sh
cargo oxios run -p life --script programs/life/day.txt -- fall
```

There is no keyboard yet, no second finger and no support for screen readers.

Its text is drawn with the phone's own fonts. The test ground has one font, Roboto, so there every app looks as if it had
picked that. Which fonts an iPhone gives your app, and which one it ends up with, we don't know yet. If you want to be sure,
bring your own: `App::fonts` takes one.

If you'd rather draw everything yourself, `examples/window` is an app without Xilem: just a window and its pixels.

## Make your own

1. Copy `examples/counter` to a new folder in `examples`.
2. Change the name: `name` in `Cargo.toml`, and `CFBundleExecutable`, `CFBundleIdentifier` and `CFBundleName` in
   `Info.plist`.
3. Run `cargo oxios build -p <your app>`.

Files that should lie beside the program go into a folder `resources`. Your app can also live outside this folder: point to
it with `--manifest-path`, and copy `[profile.release]` from the `Cargo.toml` here into yours.

`cargo oxios` without arguments lists everything it can do.

### When the linker doesn't know a function

Without an SDK, somebody has to tell the linker what is in Apple's libraries. That is a set of short lists written by hand, in
`crates/oxios-link/libraries`, with only what these apps needed so far. If your app needs more, the build stops and names it:

```text
on no list of what an iPhone's libraries have, so the program was not linked: _getppid
```

Look the function up in Apple's documentation and add it to a list of your own: a folder `libraries` in your app, in the same
form. To run the app on the test ground, it also needs an answer in `crates/oxios-loader/src/system`.

## What's inside

For an app:

| Crate | What it does |
|---|---|
| `oxios-xilem` | Runs a Xilem view as an app: drawing, touch, and everything in the list above |
| `oxios-uikit` | The app's window as safe Rust: its lifecycle, pixels, touches and frames |
| `oxios-objc` | Objective-C's objects and messages from Rust, with each message's types checked against the system's own |

To build one:

| Crate | What it does |
|---|---|
| `oxios` | The command `cargo oxios` |
| `oxios-build` | Turns a Cargo package into the app's folder, and looks it over |
| `oxios-link` | Creates the libraries that Rust links against, from the lists |
| `oxios-sign` | Signs the app with your key and certificate, and reads a signed one back |
| `oxios-plist` | Reads and writes property lists, the form of `Info.plist` |
| `oxios-macho` | Reads a program in Apple's file format |

To run it here:

| Crate | What it does |
|---|---|
| `oxios-ground` | Packs an app with the loader, starts it, and gives back what it said and showed |
| `oxios-loader` | Loads the app on ARM64 Linux and answers what it calls |

`programs` holds small programs for the checks alone. Each crate's documentation has the
details:

```sh
cargo doc --no-deps --open --target aarch64-apple-ios -p oxios-objc -p oxios-uikit -p oxios-xilem
cargo doc --no-deps --open -p oxios-build -p oxios-ground -p oxios-link -p oxios-macho \
    -p oxios-plist -p oxios-sign
```

## Good to know

- **Builds are repeatable.** The same Rust version on the same system gives exactly the same folder, whatever folder you
  build in.
- **An app says how old an iPhone may be** in one place, `MinimumOSVersion` in its `Info.plist`. The program is built for that
  version. It can't be older than iOS 17.
- **The licences of the crates you use are up to you.** Nothing collects them.
- **An app that uses a GPU** can run on the test ground too, by Vulkan and without a GPU: `cargo oxios run --linux`.
  `LINEAGE.md` says which packages that takes. On a phone it would be Metal, which the test ground doesn't have.

## Tried, and what came of it

We tried a few larger things on the test ground. Their code is not in this repository, so for now you have only our word for
them, and none of them has run on a phone.

- **WebAssembly without an interpreter.** iOS doesn't let an app make memory executable. But a component that is compiled on the PC
  and put into the app's own file has its machine code there already, and Wasmtime runs it from there. It can also suspend such a
  component and resume it later.
- **WebGPU.** `wgpu` draws a triangle here by Vulkan, the same one as on Linux. A phone would take Metal, which we have not
  tried.
- **A game.** It is a WebAssembly component that draws by WebGPU. A whole round can be played here, and apart from some edges its
  pictures are the same as on a PC.
- **A server.** Seven components with a network of their own run as one app. It connects to its counterpart on a PC and serves a
  web page.

Two things you can check yourself with `cargo xtask check`: `programs/life` gives the same pictures here as on your PC, pixel for
pixel, and a program built with `panic = "unwind"` catches a panic and goes on.

## Contributing

Run these before you send a change:

```sh
cargo fmt --all --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo clippy --target aarch64-apple-ios -p counter -p life -p window -p first -p mistakes -- -D warnings
cargo clippy --target aarch64-unknown-linux-musl -p oxios-loader -- -D warnings
cargo xtask check
```

The last one tries everything that is promised here, on the test ground: about half a minute, once the examples are built. It
also looks for things that don't belong here, such as scripts or paths from your own machine, and for things that are missing:
a licence, or a line in `LINEAGE.md` about where a data file came from.

**No file of Apple's may be an input**, whatever its licence: not to a tool, not copied, not translated. Names, numbers and types
are looked up in public documentation and written down by hand. If you read one of Apple's sources all the same, say so in
`LINEAGE.md`.

## Licence

MIT (`LICENSE-MIT`) or Apache 2.0 (`LICENSE-APACHE`), whichever you prefer. `LINEAGE.md` lists everything this project was made
from, and under which licence. What a run on your PC takes besides, which you fetch yourself, is in
[`docs/test-ground-licences.md`](docs/test-ground-licences.md).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined
in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
