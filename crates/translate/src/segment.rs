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
    /// Where it is on the page, in PDF user space (x0, y0, x1, y1), when known.
    pub bbox: Option<[f32; 4]>,
}

impl Segment {
    /// A segment whose id is derived from its document, page, ordinal and text.
    pub fn new(document: &[u8], page: u32, ordinal: u32, kind: SegmentKind, text: impl Into<String>) -> Self {
        let text = text.into();
        Self { id: SegmentId::new(document, page, ordinal, &text), page, kind, text, bbox: None }
    }
}
