# Signing an app for an iPhone

An iPhone starts a program only if somebody it trusts has signed it. For a person's own app on their own devices that somebody is the
person, with a certificate that Apple gives to a paid account. This page says what `cargo oxios` writes, where each part was read, and
which steps are yours on Apple's site.

**No iPhone has seen an app signed here yet.** What was tried is under "How it is checked"; what only a phone can tell is at the end.

## Your steps

You need a paid Apple developer account. Everything that comes back goes into one folder, outside of any repository; `KEYS` below.
Steps 2 to 6 are at <https://developer.apple.com/account>, under "Certificates, Identifiers & Profiles".

| | What you do | What comes back into `KEYS` |
|---|---|---|
| 1 | Run `cargo oxios key KEYS`, for example a folder `oxios-keys` beside your documents. It makes your private key. Only you can read the folder, and the key never leaves it | `key.pem`, `request.certSigningRequest` |
| 2 | Devices, "+": a name and the identifier (UDID) of each iPhone or iPad. With the device connected to a PC, the Apple Devices app should show it where the serial number is, after a click or two on that line | nothing |
| 3 | Identifiers, "+", "App IDs", "App": a description and the "Explicit" bundle ID, the `CFBundleIdentifier` of the app's `Info.plist`. No capabilities | nothing |
| 4 | Certificates, "+", "Apple Distribution": upload `request.certSigningRequest`, then Download | a `.cer` with your name |
| 5 | <https://www.apple.com/certificateauthority/>: "Worldwide Developer Relations - G3" and "Apple Inc. Root" | two more `.cer` |
| 6 | Profiles, "+", "Ad Hoc": the App ID of step 3, the certificate of step 4, your devices, a name; then Download | a `.mobileprovision` |

Then, for each version of the app:

```sh
cargo oxios build -p <your app> --with KEYS
cargo oxios ipa target/oxios/<your app>.app <your app>.ipa
```

The second command writes two files: the app, and beside it `<your app>.plist`, which tells the phone where the app is. To install it:

1. In the `.plist`, replace `https://ipa.invalid/` by the address the `.ipa` will have.
2. Put both files where the phone can fetch them over HTTPS, without a login.
3. On the phone, open this in Safari, as a link on a page: `itms-services://?action=download-manifest&url=<address of the .plist>`

The form of the link is Apple's, from the "Apple Platform Deployment" guide. Nobody has tried it with an app made here yet. Keep in mind
that whoever has the address can read the app and the identifiers of your devices in it.

If something is missing in `KEYS`, the first command says what. The profile ends after a year at most, and the app starts no more
then: steps 4 and 6 again. A new device is a new step 2 and 6. **Keep the key**: whoever has it, and your certificate, signs as you. If
it is lost or in other hands, revoke the certificate on the same site; what was signed with it then stops starting.

## What is written

`crates/oxios-sign` does this, in this order. "TN" are Apple's technotes, which are public documentation.

1. **The profile** is copied into the app, `embedded.mobileprovision` (TN3125). It is a signed file around a property list: which app,
   which devices, whose certificate, and what the app may ask for. Only the list is read; the signature on it is the phone's to check.
2. **The list of files**, `_CodeSignature/CodeResources`: a SHA-256 for every file but the program and `Info.plist`; a second, older
   list with SHA-1, which nothing should use any more; and rules by name of what is on them, which are the same in every app
   (TN3126; the older list's form and the rules after `aluedeke/go-codesign`).
3. **What the app may do**, its entitlements: its name with the team's before it, the team, and whether a debugger may look in, all by the
   profile. Once as XML and once in DER, which a phone goes by since iOS 15 (TN3126, and "Using the latest code signature format").
   The DER is `[APPLICATION 16] { INTEGER 1, value }`; a dictionary is `[16]` around sequences of key and value.
4. **What the app is known by**, its designated requirement, so that a later version counts as the same app: its name, that Apple's authority stands
   behind it, the name on the certificate, and the mark of Apple's office for developers on the certificate above (TN3127 for the
   meaning, `anchore/quill` for the bytes).
5. **The code directory**: SHA-256 of each 4,096 bytes of the program, and of the four parts above and `Info.plist`; the app's name, the
   team's, and where the instructions are (LLVM's `MachO.h`, Go's `codesign.go`). Version `0x20400`, the first that iOS 15 takes. Its
   own SHA-256, cut to twenty bytes, is what a phone calls this very version of the app.
6. **The signature** over the directory: CMS (RFC 5652), detached, with RSA and SHA-256 (RFC 5754), the time, and the certificates up
   to the root. The directory's hash is in it twice more in two attributes of Apple's own, as Apple's tool writes them.
7. All of 3 to 6 is laid at the program's end, in one blob, and the program gets a load command that says where
   (`LC_CODE_SIGNATURE`).

Signing the same folder again at the same second gives the same bytes. An app with a second program in it, a framework or an extension, is
refused: each would want a signature of its own.

## Whose code it is made with

The hashes, RSA, the certificate and DER are [RustCrypto](https://github.com/RustCrypto)'s crates, each at an exact version: `rsa`
0.10.0, `x509-cert` 0.3.2, `sha2` 0.11.1, `sha1` 0.11.0; and `getrandom` 0.4.4 for the system's randomness. They are in the tool
alone. No app links one.

- **Not `cms`**: its release (0.2.3) is of an older generation of these crates, its next one a release candidate. What a
  signature needs of RFC 5652 is one structure, in `crates/oxios-sign/src/cms.rs`.
- **RUSTSEC-2023-0071** ("Marvin"): older versions of `rsa` could give a key away through the time they take, to somebody who sends many
  messages and measures. 0.10.0 is the version the advisory names as patched. It would matter little here in any case: this tool runs on
  your own PC, signs what you ask it to, decrypts nothing and answers nobody.

They bring 30 more names into `Cargo.lock`. 25 are RustCrypto's too, two of them (`tls_codec` and its derive) never compiled. The
other 5 are `crypto-primes` (Entropy), `flagset` (Enarx), `rand_core` (rust-random), `typenum` (its author, paholg) and `r-efi` (for
UEFI, never compiled).

## How it is checked

- `cargo test -p oxios-sign`: a small app is signed with the made-up keys in `crates/oxios-sign/made-up`, which OpenSSL made, and read back by
  `seal`, which shares nothing with the signer but the hash. Every file changed, cut or taken away is found, and so is a new one. The
  signature is checked with the certificate's key.
- `cargo oxios check` reads any signed folder back the same way.
- By hand, once for each change of what is written: `openssl cms -verify` with the made-up root over the directory, and `llvm-objcopy` over the
  signed program. The latter writes a code directory of its own, whose hashes of the pages must be ours but for the first one's, where the
  load command is.
- `cargo xtask check` runs the counter from its signed folder.

## For a phone to confirm

- Which of Apple's two attributes in the signature it wants. One other tool's authors say that iOS 26 refuses them; another writes both.
- That a true value in the DER of the entitlements is `0xFF`, as DER has it; some tools write `1`. Ad Hoc apps have none that is true.
- That it takes an `Info.plist` without the words Xcode adds about itself, such as `DTPlatformName`.
