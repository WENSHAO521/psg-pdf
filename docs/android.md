# Panopage for Android

The Android app is the same interface and engine as the desktop app, inside an Android activity.
It runs on Android 8 (API 26) and later, on 64-bit ARM phones and tablets; the x86_64 build is for
emulators and Chromebooks.

## How it is put together

| Part | What it does |
|---|---|
| `apps/panopage-android/src` | The Rust library Android loads: starts `eframe`, wraps `PdfCraftApp` with what a phone adds (keyboard, Back, system bars, size) |
| `apps/panopage-android/java` | The activity: everything only Java can do. No library besides Android itself |
| `crates/android` (`psg-android`) | What the interface asks of Android, in plain Rust with no JNI: pickers and clipboard under `rfd`'s and `arboard`'s names, API keys, printing, and the queue of what Android says. Builds and is tested on every system |
| `packaging/android/build.sh` | Builds and signs the package with cargo and the SDK's own tools (no Gradle) |
| `packaging/android/emulator-test.sh` | Installs the package on an emulator and uses it |

Rust and Java talk through one method each way, `MainActivity.request` and `MainActivity.tell`, both
with a JSON string. `request` never waits for Android's main thread, which itself waits for Rust when
the window goes away.

`unsafe_code` is forbidden in the workspace. `apps/panopage-android` denies it instead, for two
attributes: Android finds `android_main` and `MainActivity.tell` by name, so they are exported
unmangled (`#[unsafe(no_mangle)]`). It contains no `unsafe` block.

## Documents

Android gives an app addresses of documents, not paths. `Documents.java` copies a picked document
into the app's folder and the interface opens the copy. Saving writes the copy, then
`psg_android::publish` writes the document it came from, and a save that doesn't get that far is
reported as failed. The address is remembered, so a document from Recent files still saves to where
it came from. A document another app only lends for reading opens read-only, and Save offers Save As.

A picked folder (export to images, split) works the same way: what is written into its stand-in is
created in the picked folder.

## What differs from the desktop

- **Printing** goes to Android's print screen, which has the printers, copies, colour and two-sided.
- **Typing** goes through an unseen view (`TypingView`), so input methods that compose (pinyin,
  zhuyin, Hangul, kana) work.
- **Back** closes what is on top, then goes from a document to Home, then leaves the app.
- **Interface size** Auto follows Android's font size, and gets smaller on a screen narrower than
  the 480 points the interface is laid out for, down to 75 %.
- **Updates**: Help ▸ Check for updates tells of a new version, but the app can't replace itself; the
  new package is installed from the release page.
- Not available: Tesseract text recognition (the built-in engine works), copying an image as a file,
  pinning a folder to Home, drag and drop from other apps, screen readers (TalkBack). accesskit_winit
  needs GameActivity for that.
- **Chinese, Japanese and Korean text whose font isn't in the PDF** needs an installed font Panopage
  may use (`AGENTS.md` §1.4), and Android's own is one it may not.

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
keytool -genkeypair -keystore panopage-android.keystore -alias panopage -keyalg RSA -keysize 4096 -validity 20000
```

`build.sh` takes it from `ANDROID_KEYSTORE` (the file), `ANDROID_KEYSTORE_PASSWORD` and
`ANDROID_KEY_ALIAS`.

## Testing

```sh
packaging/android/build.sh --abi x86_64 --profile dev
packaging/android/emulator-test.sh dist/release/psg-pdf-*-android-x86_64-testkey.apk
```

The test needs hardware virtualization (KVM). It fails if Panopage stops, logs an internal error or a
step doesn't get its result; its screenshots in `emulator-out/` are for looking at.
