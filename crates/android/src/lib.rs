//! What Panopage asks of Android, as plain Rust with no JNI in it.
//!
//! The app (`apps/panopage-android`) installs a [`Host`], the one door to its Java activity: every
//! request is an operation name with JSON arguments, answered with JSON. What the activity has to
//! say on its own (a picked file, typed text, the keyboard's height) comes back through
//! [`deliver`]. So the interface and this crate build, and are tested, on any system.
//!
//! Android gives an app documents, not paths: a picked file is a `content://` address that only
//! the activity can read. The activity copies it into the app's own folder and answers with that
//! path, which the rest of Panopage opens like any other. A save writes the copy and then
//! [`publish`] sends it back to the document it came from; a save counts only once that worked.
//! [`refresh`] brings a copy up to date before it is opened or saved over.
//!
//! `ui-egui` uses this crate in place of `rfd` and `arboard`, which don't support Android: the
//! names it needs from them ([`AsyncFileDialog`], [`FileHandle`], [`Clipboard`], [`ImageData`],
//! [`Error`]) are at the root, with the same meaning.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod clipboard;
mod events;
mod files;
pub mod secrets;
mod typing;

use std::sync::{Arc, OnceLock, PoisonError, RwLock};

use serde_json::{Value, json};

pub use clipboard::{Clipboard, Error, ImageData};
pub use events::{Event, deliver, set_waker, take_events};
pub use files::{AsyncFileDialog, FileHandle};
pub use typing::Around;

/// The Android side: runs one operation and answers it. Called from any thread.
pub trait Host: Send + Sync {
    /// Runs `op`. An error is a sentence for the log or the user, in English.
    ///
    /// # Errors
    /// When the activity can't be reached or the operation failed there.
    fn request(&self, op: &str, args: &Value) -> Result<Value, String>;
}

type Slot = RwLock<Option<Arc<dyn Host>>>;

fn slot() -> &'static Slot {
    static HOST: OnceLock<Slot> = OnceLock::new();
    HOST.get_or_init(Slot::default)
}

/// Installs the activity's side, replacing an earlier one (a new activity in the same process).
pub fn install(host: Arc<dyn Host>) {
    *slot().write().unwrap_or_else(PoisonError::into_inner) = Some(host);
}

/// Runs `op` on the installed host.
///
/// # Errors
/// When there is no host yet or the operation failed.
pub fn request(op: &str, args: &Value) -> Result<Value, String> {
    let host = slot().read().unwrap_or_else(PoisonError::into_inner).clone();
    host.ok_or_else(|| "Android isn't ready yet".to_string())?.request(op, args)
}

/// Brings the file at `path` up to date with the document it is the copy of, which another app or a
/// cloud may have changed since. A file that is up to date, or no copy, isn't touched.
///
/// # Errors
/// When the document can't be read now: the copy stays as it was.
pub fn refresh(path: &std::path::Path) -> Result<(), String> {
    let Some(path) = path.to_str() else { return Ok(()) };
    request("refresh", &json!({ "path": path })).map(|_| ())
}

/// Sends the file at `path`, just written, to the document it is the copy of. Files the user
/// didn't pick (settings, recovery) have none and are left alone.
///
/// # Errors
/// When the document couldn't be written: the user's file still has its old contents.
pub fn publish(path: &std::path::Path) -> std::io::Result<()> {
    let Some(path) = path.to_str() else { return Ok(()) };
    request("publish", &json!({ "path": path })).map(|_| ()).map_err(std::io::Error::other)
}

/// Opens Android's print screen for the PDF at `path`; the user picks the printer there.
///
/// # Errors
/// When the print screen couldn't be shown.
pub fn print(path: &std::path::Path, title: &str) -> Result<(), String> {
    let path = path.to_str().ok_or("the print file's name isn't text")?;
    request("print", &json!({ "path": path, "title": title })).map(|_| ())
}

/// Offers a PDF called `name` to the other apps: Android asks the user which.
///
/// # Errors
/// When the copy couldn't be written or the list of apps shown.
pub fn share(name: &str, pdf: &[u8]) -> Result<(), String> {
    let made = request("share_file", &json!({ "name": name }))?;
    let path = made.get("path").and_then(Value::as_str).ok_or("Android made no file to share")?;
    std::fs::write(path, pdf).map_err(|e| e.to_string())?;
    request("share", &json!({ "path": path })).map(|_| ())
}

/// Whether Android can take an update from the app ([`install_update`]).
pub fn can_install_updates() -> bool {
    request("can_install", &Value::Null).is_ok_and(|answer| answer.as_bool() == Some(true))
}

/// Opens Android's installer with the downloaded `package`, a newer Panopage. The user confirms
/// there; Android then closes the app to replace it.
///
/// # Errors
/// When the installer didn't open, with what to do instead.
pub fn install_update(package: &std::path::Path) -> Result<(), String> {
    let path = package.to_str().ok_or("the package's name isn't text")?;
    request("install", &json!({ "path": path })).map(|_| ())
}

/// Shows or hides the on-screen keyboard.
///
/// # Errors
/// When the activity can't be reached.
pub fn show_keyboard(shown: bool) -> Result<(), String> {
    request("keyboard", &json!({ "shown": shown })).map(|_| ())
}

/// Makes the clock and icons in the system bars light, for a `dark` interface, or dark.
///
/// # Errors
/// When the activity can't be reached.
pub fn colour_system_bars(dark: bool) -> Result<(), String> {
    request("bars", &json!({ "dark": dark })).map(|_| ())
}

/// Leaves the app without closing it, as Android's Back does on an app's first screen.
///
/// # Errors
/// When the activity can't be reached.
pub fn go_to_background() -> Result<(), String> {
    request("background", &Value::Null).map(|_| ())
}

#[cfg(test)]
mod tests;
