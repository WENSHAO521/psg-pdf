//! File pickers with `rfd`'s names, answered by Android's own document screens.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

/// A picked file or folder: the path of the app's copy of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHandle(PathBuf);

impl FileHandle {
    /// The copy's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The file's name.
    #[must_use]
    pub fn file_name(&self) -> String {
        self.0.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// `rfd::AsyncFileDialog` on Android. Android's screens have no title and remember the last
/// folder themselves, so those two wishes are not passed on.
#[derive(Clone, Debug, Default)]
pub struct AsyncFileDialog {
    extensions: Vec<String>,
    file_name: Option<String>,
}

type Answer = Vec<PathBuf>;

static WAITING: Mutex<BTreeMap<u64, Sender<Answer>>> = Mutex::new(BTreeMap::new());

fn waiting() -> std::sync::MutexGuard<'static, BTreeMap<u64, Sender<Answer>>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The activity's answer to a picker: `id` and the chosen `paths`, none when it was cancelled.
pub(crate) fn answer(message: &Value) {
    let Some(id) = message.get("id").and_then(Value::as_u64) else { return };
    let paths = message.get("paths").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let paths = paths.iter().filter_map(Value::as_str).map(PathBuf::from).collect();
    if let Some(reply) = waiting().remove(&id) {
        // The one who asked may have gone; then nobody needs the answer.
        let _ = reply.send(paths);
    }
}

impl AsyncFileDialog {
    /// A picker for any file.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Offer files with these extensions. Every filter counts at once: Android has no list to
    /// choose one from.
    #[must_use]
    pub fn add_filter(mut self, _name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        self.extensions.extend(extensions.iter().map(|e| e.to_string().to_ascii_lowercase()));
        self
    }

    /// The name a saved file starts with.
    #[must_use]
    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.file_name = Some(name.into());
        self
    }

    /// Accepted for `rfd`'s sake; Android's screens show no title of ours.
    #[must_use]
    pub fn set_title(self, _title: impl Into<String>) -> Self {
        self
    }

    /// Accepted for `rfd`'s sake; the app's own folder would mean nothing to the user.
    #[must_use]
    pub fn set_directory(self, _path: impl AsRef<Path>) -> Self {
        self
    }

    fn show(self, kind: &str) -> Option<Receiver<Answer>> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let (reply, answer) = channel();
        waiting().insert(id, reply);
        let args = json!({ "id": id, "kind": kind, "extensions": self.extensions, "name": self.file_name });
        match crate::request("pick", &args) {
            Ok(_) => Some(answer),
            Err(e) => {
                log::error!("couldn't show the file picker: {e}");
                waiting().remove(&id);
                None
            }
        }
    }

    /// The screen shows now; the future waits (on the picker's worker thread) for the answer.
    fn pick(self, kind: &str) -> impl Future<Output = Option<Vec<FileHandle>>> + Send + 'static {
        let answer = self.show(kind);
        async move {
            let paths = answer?.recv().ok()?;
            (!paths.is_empty()).then(|| paths.into_iter().map(FileHandle).collect())
        }
    }

    fn pick_one(self, kind: &str) -> impl Future<Output = Option<FileHandle>> + Send + 'static {
        let picked = self.pick(kind);
        async move { picked.await?.into_iter().next() }
    }

    /// One existing file.
    pub fn pick_file(self) -> impl Future<Output = Option<FileHandle>> + Send + 'static {
        self.pick_one("file")
    }

    /// One or more existing files.
    pub fn pick_files(self) -> impl Future<Output = Option<Vec<FileHandle>>> + Send + 'static {
        self.pick("files")
    }

    /// A folder to save into. What is written to the answered folder goes to the picked one.
    pub fn pick_folder(self) -> impl Future<Output = Option<FileHandle>> + Send + 'static {
        self.pick_one("folder")
    }

    /// A new file.
    pub fn save_file(self) -> impl Future<Output = Option<FileHandle>> + Send + 'static {
        self.pick_one("save")
    }
}
