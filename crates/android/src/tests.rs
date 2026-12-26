//! One test: the host, the waker and the queue are the process's own, so parallel tests would
//! see each other's.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use serde_json::{Value, json};

use super::*;

/// An activity that keeps a clipboard, one document, and what it was asked.
#[derive(Default)]
struct Fake {
    asked: Mutex<Vec<(String, Value)>>,
    text: Mutex<Option<String>>,
    refuse_publish: std::sync::atomic::AtomicBool,
    image: PathBuf,
}

impl Host for Fake {
    fn request(&self, op: &str, args: &Value) -> Result<Value, String> {
        self.asked.lock().unwrap().push((op.to_string(), args.clone()));
        match op {
            "pick" => {
                // As the activity does: the answer comes later, as a message.
                let paths = if args["kind"] == "save" { json!(["/docs/1/new.pdf"]) } else { json!([]) };
                deliver(&json!({ "event": "picked", "id": args["id"], "paths": paths }));
                Ok(Value::Null)
            }
            "refresh" if args["path"] == "/docs/1/offline.pdf" => Err("offline".into()),
            "publish" if self.refuse_publish.load(Ordering::SeqCst) => Err("the document is gone".into()),
            "clipboard_text" => Ok(json!({ "text": *self.text.lock().unwrap() })),
            "clipboard_set_text" => {
                *self.text.lock().unwrap() = args["text"].as_str().map(str::to_string);
                Ok(Value::Null)
            }
            "clipboard_image" | "clipboard_image_file" => Ok(json!({ "path": self.image })),
            _ => Ok(Value::Null),
        }
    }
}

fn ready<T>(future: impl std::future::Future<Output = T>) -> T {
    match std::pin::pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("the picker's future must wait inside its one poll"),
    }
}

#[test]
fn the_activity_and_the_interface_talk_through_the_host() {
    assert!(publish(Path::new("/docs/1/a.pdf")).is_err(), "a save can't count before the activity is there");

    let image = std::env::temp_dir().join(format!("psg-android-{}.png", std::process::id()));
    let host = Arc::new(Fake { image, ..Fake::default() });
    install(host.clone());

    // Pickers: the chosen path, or nothing when cancelled.
    let save = AsyncFileDialog::new().add_filter("PDF", &["PDF"]).set_file_name("new.pdf").save_file();
    assert_eq!(ready(save).map(|h| h.path().to_path_buf()), Some(PathBuf::from("/docs/1/new.pdf")));
    assert_eq!(ready(AsyncFileDialog::new().pick_files()), None);
    let (_, asked) = host.asked.lock().unwrap()[0].clone();
    assert_eq!((&asked["name"], &asked["extensions"]), (&json!("new.pdf"), &json!(["pdf"])));

    // A copy is brought up to date, or says why not.
    assert_eq!(refresh(Path::new("/docs/1/new.pdf")), Ok(()));
    assert_eq!(host.asked.lock().unwrap().last(), Some(&("refresh".into(), json!({ "path": "/docs/1/new.pdf" }))));
    assert_eq!(refresh(Path::new("/docs/1/offline.pdf")), Err("offline".into()));

    // A document that refuses the new contents fails the save.
    assert!(publish(Path::new("/docs/1/new.pdf")).is_ok());
    host.refuse_publish.store(true, Ordering::SeqCst);
    assert!(publish(Path::new("/docs/1/new.pdf")).unwrap_err().to_string().contains("gone"));

    // The clipboard.
    let mut clipboard = Clipboard::new().unwrap();
    assert_eq!(clipboard.get_text(), Err(Error::ContentNotAvailable));
    clipboard.set_text("全景頁").unwrap();
    assert_eq!(clipboard.get_text().as_deref(), Ok("全景頁"));
    let bytes: Vec<u8> = (0..24).collect();
    clipboard.set_image(ImageData { width: 3, height: 2, bytes: bytes.clone().into() }).unwrap();
    let back = clipboard.get_image().unwrap();
    assert_eq!((back.width, back.height, back.bytes.into_owned()), (3, 2, bytes));

    // Messages wake the interface and wait for its frame, in order; nonsense is dropped.
    let woken = Arc::new(AtomicUsize::new(0));
    let count = woken.clone();
    set_waker(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    deliver(&json!({ "event": "compose", "text": "ni" }));
    deliver(&json!({ "event": "commit", "text": "你" }));
    deliver(&json!({ "event": "insets", "top": 84, "bottom": -5 }));
    deliver(&json!({ "event": "delete", "before": 2 }));
    deliver(&json!({ "event": "delete_utf16", "before": 2, "after": 1 }));
    deliver(&json!({ "event": "mystery" }));
    deliver(&json!(["not", "a", "message"]));
    assert_eq!(
        take_events(),
        [
            Event::Compose("ni".into()),
            Event::Commit("你".into()),
            Event::Insets([0.0, 84.0, 0.0, 0.0]),
            Event::Delete(2, 0),
            Event::DeleteUtf16(2, 1)
        ]
    );
    assert_eq!(woken.load(Ordering::SeqCst), 5);
    assert!(take_events().is_empty());
}

#[test]
fn a_keyboard_deletes_whole_characters() {
    let mut around = crate::Around::new("a😀", "字🎉b");
    assert_eq!(around.characters(2, 1), (1, 1), "an emoji is two of Java's characters");
    assert_eq!(around.characters(3, 3), (2, 2));
    assert_eq!(around.characters(1, 0), (1, 0), "half of one is all of it");
    around.deleted(1, 2);
    around.typed("你😀");
    assert_eq!(around.characters(3, 1), (2, 1));
    assert_eq!(crate::Around::default().characters(2, 1), (2, 1), "nothing known: a password");
    around.deleted(9, 9);
    assert_eq!(around.characters(1, 1), (1, 1));
}
