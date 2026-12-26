//! What the activity says on its own, queued until the interface's next frame.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::Value;

/// Something that happened on the Android side.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A file another app asked Panopage to open, already copied to this path.
    Open(PathBuf),
    /// A file another app asked Panopage to open couldn't be read: its name, and why.
    OpenFailed(String, String),
    /// Finished text from the keyboard.
    Commit(String),
    /// Text still being composed (pinyin, a word being corrected); empty when that ended.
    Compose(String),
    /// Delete this many characters before and after the cursor.
    Delete(usize, usize),
    /// The same counted as Java counts, in UTF-16 units: an emoji is two ([`crate::Around`]).
    DeleteUtf16(usize, usize),
    /// Enter, from the keyboard's own Enter or Done key.
    Enter,
    /// What the system bars, a camera cut-out and the keyboard cover, in pixels:
    /// left, top, right, bottom.
    Insets([f32; 4]),
    /// Android's Font size setting, 1.0 being its default.
    TextScale(f32),
    /// Pixels per point of the screen the activity is on now. The other screen of a foldable, or
    /// Android's Display size setting, changes it.
    Density(f32),
}

/// More waiting events than any real use makes; later ones are dropped rather than kept forever.
const MAX_QUEUED: usize = 4096;

static QUEUE: Mutex<Vec<Event>> = Mutex::new(Vec::new());

type Waker = Box<dyn Fn() + Send + Sync>;

fn waker() -> &'static Mutex<Option<Waker>> {
    static WAKER: OnceLock<Mutex<Option<Waker>>> = OnceLock::new();
    WAKER.get_or_init(Mutex::default)
}

/// `wake` is called whenever an event is queued, to ask for a frame.
pub fn set_waker(wake: impl Fn() + Send + Sync + 'static) {
    *waker().lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(wake));
}

/// The events since the last call, oldest first.
#[must_use]
pub fn take_events() -> Vec<Event> {
    std::mem::take(&mut *QUEUE.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Takes one message from the activity: an answer to a file picker goes to whoever asked,
/// anything else is queued for the next frame. A message that makes no sense is logged.
pub fn deliver(message: &Value) {
    if message.get("event").and_then(Value::as_str) == Some("picked") {
        crate::files::answer(message);
        return;
    }
    let Some(event) = parse(message) else {
        log::warn!("unknown message from Android: {}", message.get("event").unwrap_or(&Value::Null));
        return;
    };
    {
        let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
        if queue.len() < MAX_QUEUED {
            queue.push(event);
        }
    }
    if let Some(wake) = &*waker().lock().unwrap_or_else(PoisonError::into_inner) {
        wake();
    }
}

fn parse(message: &Value) -> Option<Event> {
    let text = |key: &str| message.get(key).and_then(Value::as_str).map(str::to_string);
    let count = |key: &str| message.get(key).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
    let edge = |key: &str| message.get(key).and_then(Value::as_f64).map_or(0.0, |v| v.clamp(0.0, 100_000.0) as f32);
    Some(match message.get("event")?.as_str()? {
        "open" => Event::Open(PathBuf::from(text("path")?)),
        "open_failed" => Event::OpenFailed(text("name")?, text("error")?),
        "commit" => Event::Commit(text("text")?),
        "compose" => Event::Compose(text("text")?),
        "delete" => Event::Delete(count("before"), count("after")),
        "delete_utf16" => Event::DeleteUtf16(count("before"), count("after")),
        "enter" => Event::Enter,
        "insets" => Event::Insets([edge("left"), edge("top"), edge("right"), edge("bottom")]),
        "text_scale" => Event::TextScale(message.get("scale").and_then(Value::as_f64).map_or(1.0, |s| s.clamp(0.5, 3.0) as f32)),
        "density" => Event::Density(message.get("scale").and_then(Value::as_f64).filter(|s| *s > 0.0)?.clamp(0.5, 8.0) as f32),
        _ => return None,
    })
}
