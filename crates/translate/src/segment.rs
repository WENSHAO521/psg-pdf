//! The pieces of a document that are translated.

use sha2::{Digest, Sha256};

/// What a segment is in the document. Providers translate every kind the same way; the kind
/// lets a job skip what the person chose not to translate (references, for instance) and lets
/// output put each translation back in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentKind {
    Title,
    Heading,
    Paragraph,
    ListItem,
    TableCell,
    Caption,
    Footnote,
    Header,
    Footer,
    Reference,
    Annotation,
    Bookmark,
    Other,
}

/// A stable identifier: the same source text at the same place in the same document always gets
/// the same id, so a translation, its review state and its position survive re-runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SegmentId(pub [u8; 16]);

impl SegmentId {
    /// The id of the `ordinal`-th segment on 0-based `page` of the document whose fingerprint is
    /// `document` (any stable bytes: a file hash, the PDF's /ID), with this source text.
    pub fn new(document: &[u8], page: u32, ordinal: u32, text: &str) -> Self {
        let mut h = Sha256::new();
        for field in [document, &page.to_be_bytes(), &ordinal.to_be_bytes(), text.as_bytes()] {
            h.update((field.len() as u64).to_be_bytes());
            h.update(field);
        }
        let digest = h.finalize();
        let mut id = [0u8; 16];
        for (slot, byte) in id.iter_mut().zip(digest.iter()) {
            *slot = *byte;
        }
        Self(id)
    }

    /// The id as 32 lowercase hex digits.
    pub fn hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// One piece of source text, where it came from and what it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub id: SegmentId,
    /// 0-based page.
    pub page: u32,
    pub kind: SegmentKind,
    pub text: String,
    /// Where it is on the page, in page view space (points, origin top-left, y down:
    /// x0, y0, x1, y1), when known.
    pub bbox: Option<[f32; 4]>,
}

impl Segment {
    /// A segment whose id is derived from its document, page, ordinal and text.
    pub fn new(document: &[u8], page: u32, ordinal: u32, kind: SegmentKind, text: impl Into<String>) -> Self {
        let text = text.into();
        Self { id: SegmentId::new(document, page, ordinal, &text), page, kind, text, bbox: None }
    }
}

/// A document fingerprint for [`SegmentId::new`]: the SHA-256 of its bytes, computed once rather
/// than per segment.
pub fn fingerprint(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// One line of extracted page text and its box in page view space (points, y down).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub bbox: [f32; 4],
}

/// A paragraph made of lines: its text and the union of their boxes.
#[derive(Debug, Clone, PartialEq)]
pub struct Paragraph {
    pub text: String,
    pub bbox: [f32; 4],
}

/// Group lines (in reading order) into paragraphs. A new paragraph starts where the gap to the
/// previous line is larger than about two thirds of a line, where the text moves back up (a new
/// column), where the line height changes markedly (a heading and its body), or where the
/// paragraph would pass [`crate::MAX_SEGMENT_CHARS`]. Lines are joined with a space, without one
/// between Chinese, Japanese or Korean characters, and a word hyphenated across a line end is
/// joined whole. This is a reading-order heuristic, not a layout analysis: tables, captions and
/// side notes may be split or joined imperfectly.
pub fn paragraphs(lines: &[Line]) -> Vec<Paragraph> {
    let mut out: Vec<Paragraph> = Vec::new();
    let mut prev: Option<[f32; 4]> = None;
    for line in lines {
        let text = line.text.trim();
        if text.is_empty() {
            prev = None;
            continue;
        }
        let b = line.bbox;
        let finite = b.iter().all(|v| v.is_finite());
        let starts_new = match (prev, out.last()) {
            (Some(p), Some(last)) if finite => {
                let (hp, hc) = ((p[3] - p[1]).max(0.1), (b[3] - b[1]).max(0.1));
                let gap = b[1] - p[3];
                gap > 0.7 * hp.max(hc)
                    || b[1] < p[1] - 0.5 * hp
                    || (hc - hp).abs() > 0.35 * hp.max(hc)
                    || last.text.chars().count().saturating_add(text.chars().count()) >= crate::MAX_SEGMENT_CHARS
            }
            _ => true,
        };
        if starts_new {
            out.push(Paragraph { text: text.to_owned(), bbox: if finite { b } else { [0.0; 4] } });
        } else if let Some(last) = out.last_mut() {
            join(&mut last.text, text);
            last.bbox = [last.bbox[0].min(b[0]), last.bbox[1].min(b[1]), last.bbox[2].max(b[2]), last.bbox[3].max(b[3])];
        }
        prev = finite.then_some(b);
    }
    out
}

fn join(into: &mut String, next: &str) {
    let last = into.chars().next_back();
    let first = next.chars().next();
    if last == Some('-') && first.is_some_and(char::is_lowercase) && into.chars().nth_back(1).is_some_and(char::is_alphabetic) {
        into.pop();
    } else if !(last.is_some_and(is_cjk) || first.is_some_and(is_cjk)) {
        into.push(' ');
    }
    into.push_str(next);
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3000..=0x303F | 0x3040..=0x30FF | 0x3100..=0x312F | 0x3400..=0x4DBF | 0x4E00..=0x9FFF
        | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3134F)
}
