//! Search index ▸ Manage embedded index: the text of every page, kept inside the PDF so Find
//! can go to the pages that hold a word first, before it has read the other pages.
//!
//! The index is Panopage's own, written as page-piece data (ISO 32000-2 §14.5): the catalog's
//! `/PieceInfo` gets an entry `/PanopageIndex` with `/LastModified` and a `/Private` stream. The
//! stream is Flate-compressed UTF-8: a first line `panopage-index 1`, then one line per page,
//! `<fingerprint in hex>\t<the page's text, case folded, white space as single spaces>`. A
//! page's fingerprint is a hash of what draws it (its content, resources and annotations), so a
//! page changed since the index was made can be told apart. Other applications ignore the entry;
//! PDF Optimizer's Discard embedded search index removes it, as it does other indexes.

use std::sync::Arc;

use pdfcraft_cos::{Dict, Document as Cos, Object, PdfString, Stream};

use crate::export::ExportSource;

/// The application name of the index in the catalog's `/PieceInfo`.
pub const PIECE: &[u8] = b"PanopageIndex";
const HEADER: &str = "panopage-index 1";
/// An index larger than this once decompressed isn't read: it is not one Panopage wrote.
const MAX_INDEX: usize = 256 << 20;

/// The text of each page and the fingerprint of the page it was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchIndex {
    /// When the index was made, as a PDF date.
    pub made: String,
    pub pages: Vec<(u64, String)>,
}

/// What a document's embedded index covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexStatus {
    /// When it was made, as the PDF date it records.
    pub made: String,
    /// How many pages it holds.
    pub pages: usize,
    /// The 0-based pages that changed, were added or were removed since: Find reads them as if
    /// there were no index.
    pub changed: Vec<usize>,
}

impl IndexStatus {
    pub fn is_current(&self) -> bool {
        self.changed.is_empty()
    }
}

/// Text folded as the index keeps it: case folded, each run of white space one space.
pub fn normalize(text: &str) -> String {
    let folded = pdfcraft_render::text::fold_case(text);
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fnv(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Objects a page's fingerprint reads at most: past this, the rest of its resources aren't
/// followed (a fingerprint only tells a changed page from an unchanged one).
const MAX_FINGERPRINT_OBJECTS: usize = 4096;

/// Hash `o` and what it refers to, each referenced object once, at most 16 levels deep and
/// [`MAX_FINGERPRINT_OBJECTS`] objects in all. Dictionary keys are hashed in order, so the hash
/// doesn't depend on how a writer ordered them. `/Parent` and `/P` lead back up the page tree and
/// aren't followed.
fn hash_object(doc: &Cos, o: &Object, hash: u64, depth: usize, seen: &mut std::collections::HashSet<pdfcraft_cos::ObjRef>) -> u64 {
    if depth > 16 || seen.len() >= MAX_FINGERPRINT_OBJECTS {
        return hash;
    }
    if let Object::Ref(r) = o {
        if !seen.insert(*r) {
            return fnv(hash, b"seen");
        }
        let target = doc.get(*r);
        return hash_object(doc, &target, hash, depth + 1, seen);
    }
    match o {
        Object::Stream(s) => {
            let h = hash_dict(doc, &s.dict, fnv(hash, b"stream"), depth, seen);
            fnv(h, &s.raw)
        }
        Object::Array(a) => a.iter().fold(fnv(hash, b"["), |h, x| hash_object(doc, x, h, depth + 1, seen)),
        Object::Dict(d) => hash_dict(doc, d, fnv(hash, b"<<"), depth, seen),
        Object::String(s) => fnv(hash, &s.bytes),
        Object::Int(n) => fnv(hash, &n.to_le_bytes()),
        Object::Real(r) => fnv(hash, &r.to_le_bytes()),
        Object::Name(n) => fnv(fnv(hash, b"/"), n),
        Object::Bool(b) => fnv(hash, &[u8::from(*b)]),
        _ => fnv(hash, b"null"),
    }
}

fn hash_dict(doc: &Cos, d: &Dict, hash: u64, depth: usize, seen: &mut std::collections::HashSet<pdfcraft_cos::ObjRef>) -> u64 {
    let mut entries: Vec<(&[u8], &Object)> =
        d.iter().map(|(k, v)| (k.as_slice(), v)).filter(|(k, _)| !matches!(*k, b"Parent" | b"P" | b"Length")).collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    entries.into_iter().fold(hash, |h, (k, v)| hash_object(doc, v, fnv(h, k), depth + 1, seen))
}

/// The fingerprint of each page: what its content streams, resources and annotations hold.
pub fn fingerprints(doc: &Cos) -> Vec<u64> {
    pdfcraft_model::pages(doc)
        .iter()
        .map(|p| {
            // What the page's text is read from: its content, the fonts and forms its resources
            // name (a font's /ToUnicode decides its text), and its annotations.
            let mut seen = std::collections::HashSet::new();
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for key in [&b"Contents"[..], b"Resources", b"Annots"] {
                if let Some(o) = p.dict.get(key) {
                    h = hash_object(doc, o, fnv(h, key), 0, &mut seen);
                }
            }
            h
        })
        .collect()
}

/// Read every page's text from `source` into an index. `progress` hears how many pages are done
/// and stops the work when it answers false.
pub fn build(source: ExportSource, fingerprints: Vec<u64>, made: String, mut progress: impl FnMut(usize) -> bool) -> Result<SearchIndex, String> {
    crate::guard(move || {
        if fingerprints.len() != source.pages {
            return Err("the document changed while its index was being made".to_owned());
        }
        let mut renderer = pdfcraft_render::PageRenderer::new(source.bytes.clone(), source.config.clone());
        let mut pages = Vec::with_capacity(source.pages);
        for (page, fingerprint) in fingerprints.into_iter().enumerate() {
            if !progress(page) {
                return Err("making the index was cancelled".to_owned());
            }
            let res =
                renderer.render(pdfcraft_render::RenderRequest { page, kind: pdfcraft_render::RequestKind::Text, scale: 1.0, ..Default::default() });
            // A page whose text couldn't be read is no empty page: an index that said so would
            // be reported complete and current.
            if let Some(error) = res.error {
                return Err(format!("page {}: {error}", page + 1));
            }
            let text = res.text.map(|t| normalize(&t.plain_text())).ok_or_else(|| format!("page {}: its text could not be read", page + 1))?;
            pages.push((fingerprint, text));
        }
        progress(pages.len());
        Ok(SearchIndex { made, pages })
    })?
}

fn piece_info(doc: &Cos) -> Option<Dict> {
    let cat = doc.root().and_then(|r| doc.get(r).as_dict().cloned())?;
    cat.get(b"PieceInfo").map(|p| doc.resolve(p)).and_then(|p| p.as_dict().cloned())
}

/// The index embedded in `doc`, when there is one that Panopage can read.
pub fn read(doc: &Cos) -> Option<SearchIndex> {
    let piece = piece_info(doc)?.get(PIECE).map(|p| doc.resolve(p)).and_then(|p| p.as_dict().cloned())?;
    let made = piece.get(b"LastModified").map(|d| doc.resolve(d)).and_then(|d| d.as_string().map(PdfString::to_text)).unwrap_or_default();
    let data = piece.get(b"Private").map(|s| doc.resolve(s)).and_then(|s| match &*s {
        Object::Stream(s) => s.decoded_within(MAX_INDEX).ok(),
        _ => None,
    })?;
    let text = String::from_utf8(data).ok()?;
    let mut lines = text.split('\n');
    if lines.next()? != HEADER {
        return None;
    }
    let pages = lines
        .filter(|l| !l.is_empty())
        .map(|l| {
            let (hash, text) = l.split_once('\t').unwrap_or((l, ""));
            Some((u64::from_str_radix(hash, 16).ok()?, text.to_owned()))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(SearchIndex { made, pages })
}

/// What the index in `doc` covers, compared with the pages as they are now.
pub fn status(doc: &Cos) -> Option<IndexStatus> {
    let index = read(doc)?;
    let now = fingerprints(doc);
    let changed = (0..now.len().max(index.pages.len())).filter(|&i| index.pages.get(i).map(|p| p.0) != now.get(i).copied()).collect();
    Some(IndexStatus { made: index.made, pages: index.pages.len(), changed })
}

/// The 0-based pages whose indexed text holds `query` (folded as the index is), leaving out pages
/// changed since the index was made. `None` with no index.
pub fn pages_with(doc: &Cos, query: &str) -> Option<Vec<usize>> {
    let index = read(doc)?;
    let now = fingerprints(doc);
    let query = normalize(query);
    if query.is_empty() {
        return Some(Vec::new());
    }
    Some(index.pages.iter().enumerate().filter(|(i, (hash, text))| now.get(*i) == Some(hash) && text.contains(&query)).map(|(i, _)| i).collect())
}

fn set_pieces(doc: &mut Cos, pieces: Option<Dict>) -> Result<(), String> {
    let root = doc.root().ok_or("the PDF has no catalog")?;
    doc.update_dict(root, |cat| match pieces {
        Some(p) if !p.is_empty() => cat.set(b"PieceInfo".to_vec(), Object::Dict(p)),
        _ => {
            cat.remove(b"PieceInfo");
        }
    })
    .map_err(|e| e.to_string())
}

/// Embed `index` in `doc`, replacing an index Panopage embedded before. Other applications'
/// page-piece data stays.
pub fn embed(doc: &mut Cos, index: &SearchIndex) -> Result<(), String> {
    let mut data = String::with_capacity(index.pages.iter().map(|p| p.1.len() + 18).sum::<usize>() + HEADER.len() + 1);
    data.push_str(HEADER);
    data.push('\n');
    for (hash, text) in &index.pages {
        // The text has no line breaks or tabs: `normalize` made all white space single spaces.
        data.push_str(&format!("{hash:016x}\t{}\n", text.replace(['\n', '\t', '\r'], " ")));
    }
    let stream = doc.add(Object::Stream(Stream::flate(Dict::new(), data.as_bytes())));
    let mut piece = Dict::new();
    piece.set(b"LastModified".to_vec(), PdfString::text(&index.made));
    piece.set(b"Private".to_vec(), Object::Ref(stream));
    let mut pieces = piece_info(doc).unwrap_or_default();
    pieces.set(PIECE.to_vec(), Object::Dict(piece));
    set_pieces(doc, Some(pieces))
}

/// Remove the index Panopage embedded, if any.
pub fn remove(doc: &mut Cos) -> Result<(), String> {
    let mut pieces = piece_info(doc).ok_or("this document has no embedded index")?;
    pieces.remove(PIECE).ok_or("this document has no embedded index")?;
    set_pieces(doc, Some(pieces))
}

impl crate::Document {
    /// The fingerprint of each page now, for [`build`].
    pub fn page_fingerprints(&self) -> Vec<u64> {
        self.editor.as_ref().map(|e| fingerprints(&e.cos)).unwrap_or_default()
    }

    /// What the embedded index covers, if the document has one.
    pub fn search_index_status(&self) -> Option<IndexStatus> {
        self.editor.as_ref().and_then(|e| status(&e.cos))
    }

    /// The pages the embedded index says hold `query`; `None` with no index.
    pub fn search_index_pages(&self, query: &str) -> Option<Vec<usize>> {
        self.editor.as_ref().and_then(|e| pages_with(&e.cos, query))
    }
}

/// A reference that keeps an index cheap to clone inside an edit.
pub type SharedIndex = Arc<SearchIndex>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edit, Session};

    fn embed_index(s: &mut Session, id: crate::DocId) {
        let doc = s.get(id).unwrap();
        let index = build(doc.export_source(), doc.page_fingerprints(), s.pdf_date_now(), |_| true).unwrap();
        s.apply(id, Edit::EmbedSearchIndex { index: Arc::new(index) }).unwrap();
    }

    #[test]
    fn an_embedded_index_finds_pages_survives_saving_and_notices_changes() {
        let (mut s, id) = crate::tests::session_with(3);
        assert_eq!(s.get(id).unwrap().search_index_status(), None);
        assert_eq!(s.get(id).unwrap().search_index_pages("page"), None);
        embed_index(&mut s, id);
        let doc = s.get(id).unwrap();
        assert_eq!(doc.can_undo(), Some("Embed search index"));
        let status = doc.search_index_status().unwrap();
        assert_eq!((status.pages, status.is_current(), status.made.as_str()), (3, true, "D:20231114221320Z"));
        // Folded and with white space as one space, like Find's own text.
        assert_eq!(doc.search_index_pages("PAGE  2"), Some(vec![1]));
        assert_eq!(doc.search_index_pages("page"), Some(vec![0, 1, 2]));
        assert_eq!(doc.search_index_pages("nowhere"), Some(vec![]));

        // Saved and opened again, the index is still there and still current.
        let saved = s.save_bytes(id).unwrap();
        let mut again = Session::new();
        let id2 = again.open("again.pdf", None, saved, None).unwrap();
        assert!(again.get(id2).unwrap().search_index_status().unwrap().is_current());

        // A deleted page leaves the pages after it out of date, and they are not listed.
        s.apply(id, Edit::DeletePages { pages: vec![0] }).unwrap();
        let status = s.get(id).unwrap().search_index_status().unwrap();
        assert_eq!(status.changed, vec![0, 1, 2]);
        assert_eq!(s.get(id).unwrap().search_index_pages("page"), Some(vec![]));
        // Updating it makes it current again; removing it leaves no index.
        embed_index(&mut s, id);
        let status = s.get(id).unwrap().search_index_status().unwrap();
        assert_eq!((status.pages, status.is_current()), (2, true));
        assert_eq!(s.get(id).unwrap().search_index_pages("page 3"), Some(vec![1]));
        s.apply(id, Edit::RemoveSearchIndex).unwrap();
        assert_eq!(s.get(id).unwrap().search_index_status(), None);
        assert!(s.apply(id, Edit::RemoveSearchIndex).is_err());
    }

    #[test]
    fn a_changed_font_changes_the_fingerprint_and_an_unreadable_page_fails_the_build() {
        let mut doc = pdfcraft_cos::Document::open(Arc::new(crate::tests::fixture(2))).unwrap();
        let before = fingerprints(&doc);
        assert_ne!(before[0], before[1], "pages with other text differ");
        // A font's mapping to Unicode changes the text read from the page, not its content.
        let font = pdfcraft_cos::ObjRef { num: 3, generation: 0 };
        doc.update_dict(font, |d| d.set(b"Encoding".to_vec(), Object::name("MacRomanEncoding"))).unwrap();
        let after = fingerprints(&doc);
        assert_ne!(before[0], after[0]);
        assert_ne!(before[1], after[1]);

        let broken = ExportSource { bytes: Arc::new(b"not a pdf".to_vec()), config: Default::default(), pages: 1, sizes: vec![(100.0, 100.0)] };
        let error = build(broken, vec![0], "D:20260101000000Z".into(), |_| true).unwrap_err();
        assert!(error.starts_with("page 1:"), "{error}");
    }

    #[test]
    fn another_applications_piece_data_stays() {
        let mut doc = pdfcraft_cos::Document::open(Arc::new(crate::tests::fixture(1))).unwrap();
        let root = doc.root().unwrap();
        let mut other = Dict::new();
        other.set(b"LastModified".to_vec(), PdfString::text("D:20200101000000Z"));
        let mut pieces = Dict::new();
        pieces.set(b"OtherApp".to_vec(), Object::Dict(other));
        doc.update_dict(root, |c| c.set(b"PieceInfo".to_vec(), Object::Dict(pieces))).unwrap();
        let index = SearchIndex { made: "D:20260101000000Z".into(), pages: vec![(fingerprints(&doc)[0], "page 1".into())] };
        embed(&mut doc, &index).unwrap();
        assert_eq!(read(&doc), Some(index));
        remove(&mut doc).unwrap();
        let pieces = piece_info(&doc).unwrap();
        assert!(pieces.get(b"OtherApp").is_some() && pieces.get(PIECE).is_none());
    }
}
