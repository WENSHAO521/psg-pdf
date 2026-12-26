# Panopage for Android

The Android app is the desktop app's engine and interface inside an Android activity, with a phone's
bars and gestures. The package is for 64-bit ARM phones and tablets, from Android 5 (API 21); the
x86_64 build is for emulators and Chromebooks. The emulator test runs on Android 15.

## How it is put together

| Part | What it does |
|---|---|
| `apps/panopage-android/src` | The Rust library Android loads: starts `eframe`, wraps `PdfCraftApp` with what a phone adds (keyboard, Back, system bars, size) |
| `apps/panopage-android/java` | The activity: everything only Java can do. No library besides Android itself |
| `crates/android` (`psg-android`) | What the interface asks of Android, in plain Rust with no JNI: pickers and clipboard under `rfd`'s and `arboard`'s names, API keys, printing, and the queue of what Android says. Builds and is tested on every system |
| `packaging/android/build.sh` | Builds and signs the package with cargo and the SDK's own tools (no Gradle) |
| `packaging/android/emulator_test.py` | Installs the package on an emulator and uses it |

Rust and Java talk through one method each way, `MainActivity.request` and `MainActivity.tell`, both
with a JSON string. `request` never waits for Android's main thread, which itself waits for Rust when
the window goes away.

A phone whose GPU has Vulkan draws with it, any other with OpenGL. The choice is made before there is a
window (`choose_renderer`), because Android gives one window to one of the two.

`unsafe_code` is forbidden in the workspace. `apps/panopage-android` denies it instead, for two
attributes: Android finds `android_main` and `MainActivity.tell` by name, so they are exported
unmangled (`#[unsafe(no_mangle)]`). It contains no `unsafe` block.

## On a phone

`crates/ui-egui` has all of it, for any system, so it is tested without Android
(`tests/it/phone.rs`); the Android app only sets `PdfCraftApp::touch`.

- **Bars** (`chrome/phone.rs`): a screen under 480 points across, upright or on its side, has a phone's
  bars instead of the desktop's: the document's name, Search, Save, Share and the menu above the page;
  Read, Comments, Fill & Sign, Pages and Tools under it. Tools lists every tool there is; a tool's panel takes
  the lower part of the screen, the pages and bookmarks all of it. A tablet or an unfolded phone has the desktop's bars.
- **Fingers** (`platform/touch.rs`): one scrolls, or draws with a tool that draws; two zoom and move with any tool;
  a double tap zooms in and back; a long press selects a word, and handles extend it.
- **Edges**: nothing is drawn under the clock, a camera, the Home gesture or the keyboard (`app/frame.rs`,
  from the activity's insets).
- **Size**: Auto follows Android's font size, and gets smaller on a screen under 400 points across,
  down to 75 %.
- **Share** gives other apps a copy of the document as it is, saved or not (`LentFiles.java`).

## Documents

Android gives an app addresses of documents, not paths. `Documents.java` copies a picked document
into the app's folder and the interface opens the copy. Saving writes the copy, then
`psg_android::publish` writes the document it came from, and a save that doesn't get that far is
reported as failed. Android can only write over a document, not swap it for another, so
`Documents.java` keeps the old contents beside the copy meanwhile: it puts them back when the writing
fails, and on the next start completes a document that was cut off. The address is remembered, so a
document from Recent files still saves to where it came from.

Another app or a cloud can change the document meanwhile. So the copy is brought up to date before it
is opened again and before a save (`psg_android::refresh`): the interface then sees a file that changed
on disk, and asks before saving over it, as on the desktop. `Documents.publish` refuses to write over a
change that came later still. A document another app only lends for reading opens read-only, and Save offers Save As.

A picked folder (export to images, split) works the same way: what is written into its stand-in is
created in the picked folder.

## What differs from the desktop

- **Printing** goes to Android's print screen, which has the printers, copies, colour and two-sided.
- **Typing** goes through an unseen view (`TypingView`), so input methods that compose (pinyin,
  zhuyin, Hangul, kana) work.
- **Back** closes what is on top, then goes from a document to Home, then leaves the app.
- **Updates**: Panopage looks for a new version when it starts (Preferences turn that off) and
  when asked in the menu. Update downloads the package, checks it against the release's signed list as on the
  desktop ([update-signing.md](update-signing.md)), and opens Android's installer
  (`Updater::set_system_installer`), which asks the first time whether Panopage may install apps. Android
  itself takes only a package with the same signature. The installer of Android 5 and 6 can't read the
  package; there the prompt opens the release page.
- Not available: Tesseract text recognition (the built-in engine works), copying an image as a file,
  pinning a folder to Home, drag and drop from other apps, screen readers (TalkBack). accesskit_winit
  needs GameActivity for that.
- **Chinese and Korean text whose font isn't in the PDF** shows in the interface's own faces
  (霞鶩文楷, Gowun Batang): Android's own isn't one Panopage may use (`AGENTS.md` §1.4).

## Building

```sh
rustup target add aarch64-linux-android
packaging/fetch-craft-i18n.sh target/craft-i18n && export CRAFT_I18N_DIR="$PWD/target/craft-i18n"
packaging/fetch-craft-fonts.sh target/craft-fonts && export CRAFT_FONTS_DIR="$PWD/target/craft-fonts"
ANDROID_HOME=… packaging/android/build.sh
```

The package is `dist/release/psg-pdf-<version>-android-arm64.apk`. Without a signing key its name ends
in `-testkey.apk`: it installs for a test and must not be released.

### The signing key

Android installs an update only when it is signed with the same key as the installed copy. A lost key
means every user has to uninstall first, so the release key is made once, by the owner, and kept:

```sh
packaging/android/new-key.sh ~/panopage-android-key --store   # on Windows, in Git Bash
```

`--store` puts it into the repository's secrets with the GitHub CLI; without it, add them by hand as the
script says. Keep the folder somewhere safe and private: GitHub never shows a secret again.

`build.sh` takes it from `ANDROID_KEYSTORE` (the file), `ANDROID_KEYSTORE_PASSWORD` and
`ANDROID_KEY_ALIAS`. The release workflow takes them from the repository secrets `ANDROID_KEYSTORE` (the
file in base64), `ANDROID_KEYSTORE_PASSWORD` and `ANDROID_KEY_ALIAS`; until they exist, releases have no
Android package.

The key was made in December 2026. Its certificate has this SHA-256, which a downloaded package must show
too (`apksigner verify --print-certs <package>`):

```
d904e870d9ca1c9290ddb78fc16bc44c6647fc43d2f58359f9907bb47d1f723c
```

## Testing

```sh
packaging/android/build.sh --abi x86_64 --profile dev
packaging/android/emulator_test.py dist/release/psg-pdf-*-android-x86_64-testkey.apk
```

It needs hardware virtualization (KVM). It opens a document from Android's Files app and from its file
screen, scrolls, zooms, highlights, types on the on-screen keyboard, saves, shares, prints, and goes
through the sizes of phones, a foldable, tablets and a split screen, upright and on their side. Touches go
through Android; what they did is read from the interface's control channel (`crates/ui-egui/src/control`),
which only a package with the test key can open. A step fails if it doesn't get its result, or Panopage
stops or logs an internal error; the steps after it still run. The pictures in `emulator-out/` are for
looking at. The emulator has no GPU, so it tests the OpenGL way of drawing, not Vulkan.
