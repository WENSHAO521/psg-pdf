//! Panopage for Android (docs/android.md): the interface of the desktop app inside a
//! `NativeActivity`. `java/` holds the activity, which owns everything only Java can do
//! (document pickers, the keyboard, the clipboard, printing); [`host`] is the way there and back.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![cfg(target_os = "android")]

mod app;
mod host;

use std::io::Write as _;

/// Android's entry point: runs on its own thread until the activity is gone.
// Android looks this name up in the library, so it can't be mangled.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(android: winit::platform::android::activity::AndroidApp) {
    // Fails only when the process already has a logger: the activity was made anew.
    if log::set_logger(&Log).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    std::panic::set_hook(Box::new(|info| log::error!("internal error: {info}\n{}", std::backtrace::Backtrace::capture())));
    pdfcraft_engine::sign::init_crypto();
    log::info!("Panopage {}", pdfcraft_engine::build_info::version());
    if let Err(e) = app::run(android) {
        log::error!("Panopage couldn't start: {e}");
    }
}

/// Writes to standard error, which android-activity sends to the system log (`adb logcat`).
struct Log;

impl log::Log for Log {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        // The libraries log every frame's odds and ends at Info.
        let own = ["panopage", "pdfcraft", "psg_"].iter().any(|p| metadata.target().starts_with(p));
        metadata.level() <= if own { log::Level::Info } else { log::Level::Warn }
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            // `eprintln!` would panic if the pipe were gone.
            let _ = writeln!(std::io::stderr().lock(), "{} {}: {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {}
}
