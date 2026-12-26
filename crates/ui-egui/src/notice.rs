//! What kind of notice the toast shows, and the details an internal error offers to copy
//! (UI-12). The toast says in the interface language what didn't work; the details, in English
//! for whoever reads a report, say which version, system and part of the app it was, with an
//! error code, and the program's own message with anything a document or path put in it left out.

/// What the toast is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeKind {
    /// News that needs nothing from the user: it goes after a few seconds.
    #[default]
    Info,
    /// Something the user asked for didn't happen, for a reason the notice gives. It stays longer,
    /// marked as an error, and can be closed.
    Error,
    /// A bug in the app stopped something: the notice says so in plain words and offers the
    /// details to copy into a report.
    Internal,
}

impl NoticeKind {
    /// How long the toast stays, in seconds, while the pointer is not over it.
    pub fn seconds(self) -> f64 {
        match self {
            NoticeKind::Info => 3.5,
            NoticeKind::Error => 8.0,
            NoticeKind::Internal => 15.0,
        }
    }

    /// Marked as something that went wrong (the warning icon, the danger edge, a Close button).
    pub fn is_error(self) -> bool {
        self != NoticeKind::Info
    }
}

/// Longest program message kept in the details, in characters.
const MAX_MESSAGE: usize = 240;

/// The details of an internal error in `module` (a command id, or the part of the app), as text
/// to copy: product, version, build, system, module, an error code and the cleaned message.
pub fn internal_details(module: &str, message: &str) -> String {
    let message = clean(message);
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    format!(
        "{product} {version} ({build})\nSystem: {os} {arch}\nModule: {module}\nError code: {code}\nMessage: {message}\n",
        product = crate::brand::APP_NAME,
        version = pdfcraft_engine::build_info::version(),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        module = clean(module),
        code = error_code(module, &message),
    )
}

/// A short code that is the same each time the same part of the app fails the same way, so two
/// reports of one bug can be matched: `PNP-INT-` and six hex digits. Digits in the message are
/// left out of it, as they change from document to document.
pub fn error_code(module: &str, message: &str) -> String {
    // FNV-1a: stable across builds and platforms, unlike the standard library's hasher.
    let mut hash: u32 = 0x811c_9dc5;
    for b in module.bytes().chain([0]).chain(message.bytes().filter(|b| !b.is_ascii_digit())) {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("PNP-INT-{:06X}", hash & 0x00ff_ffff)
}

/// `message` with what a document, a file name or a person could have put in it left out: text
/// in quotes or backticks, anything that looks like a path, and control characters; cut to
/// [`MAX_MESSAGE`] characters. What is left is the program's own wording and numbers.
pub fn clean(message: &str) -> String {
    let mut out = String::with_capacity(message.len().min(MAX_MESSAGE * 4));
    let mut quote: Option<char> = None;
    for c in message.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None => match c {
                '`' | '"' | '“' | '«' => {
                    quote = Some(match c {
                        '“' => '”',
                        '«' => '»',
                        c => c,
                    });
                    out.push('…');
                }
                c if c.is_control() => out.push(' '),
                c => out.push(c),
            },
        }
    }
    let words: Vec<String> = out.split(' ').map(|w| if looks_like_path(w) { "<path>".to_owned() } else { w.to_owned() }).collect();
    let joined = words.join(" ");
    let trimmed = joined.trim();
    if trimmed.chars().count() > MAX_MESSAGE {
        let mut cut: String = trimmed.chars().take(MAX_MESSAGE).collect();
        cut.push('…');
        cut
    } else {
        trimmed.to_owned()
    }
}

/// A word that names a file or folder: it has a path separator with text on both sides, or
/// starts at a root, a home folder or a drive.
fn looks_like_path(word: &str) -> bool {
    let w = word.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | ':' | '.' | '\'' | '[' | ']'));
    if w.len() < 3 {
        return false;
    }
    let bytes = w.as_bytes();
    let drive = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/');
    let rooted = w.starts_with('/') || w.starts_with('~') || w.starts_with("\\\\");
    let inner = w.trim_start_matches(['/', '\\']).contains(['/', '\\']);
    drive || rooted && w.len() > 1 || inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_details_name_the_version_system_module_and_code() {
        let d = internal_details("file.save", "index out of bounds: the len is 3 but the index is 5");
        assert!(d.starts_with(&format!("Panopage {}", pdfcraft_engine::build_info::version())), "{d}");
        assert!(d.contains(&format!("System: {} {}", std::env::consts::OS, std::env::consts::ARCH)), "{d}");
        assert!(d.contains("Module: file.save"), "{d}");
        assert!(d.contains("Error code: PNP-INT-"), "{d}");
        assert!(d.contains("Message: index out of bounds: the len is 3 but the index is 5"), "{d}");
    }

    #[test]
    fn document_text_and_paths_stay_out_of_the_details() {
        let m = "byte index 7 is not a char boundary; it is inside 'é' (bytes 6..8) of `Dear Dr. Kim, my password is hunter2` at /home/hy/Documents/contract.pdf and C:\\Users\\hy\\secret.pdf";
        let d = internal_details("edit.text", m);
        for leak in ["Dear Dr. Kim", "hunter2", "/home/hy", "contract.pdf", "C:\\Users", "secret.pdf"] {
            assert!(!d.contains(leak), "{leak} leaked into: {d}");
        }
        assert!(d.contains("byte index 7 is not a char boundary"), "{d}");
    }

    #[test]
    fn a_long_message_is_cut() {
        let d = clean(&"overflow ".repeat(100));
        assert!(d.chars().count() <= MAX_MESSAGE + 1, "{}", d.chars().count());
        assert!(d.ends_with('…'));
    }

    #[test]
    fn the_same_failure_gets_the_same_code_whatever_its_numbers() {
        let a = error_code("pages.rotate", "index out of bounds: the len is 3 but the index is 5");
        let b = error_code("pages.rotate", "index out of bounds: the len is 12 but the index is 40");
        let c = error_code("pages.delete", "index out of bounds: the len is 3 but the index is 5");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), "PNP-INT-".len() + 6);
    }

    #[test]
    fn errors_stay_longer_than_news() {
        assert!(NoticeKind::Error.seconds() > NoticeKind::Info.seconds());
        assert!(NoticeKind::Internal.seconds() > NoticeKind::Error.seconds());
        assert!(!NoticeKind::Info.is_error() && NoticeKind::Error.is_error() && NoticeKind::Internal.is_error());
    }
}
