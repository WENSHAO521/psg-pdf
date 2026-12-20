//! Standards ▸ PDF/UA: checking a document against the parts of ISO 14289-1 (PDF/UA-1) that can
//! be decided from the file, and Save as PDF/UA, which fixes what needs no one's judgement and
//! identifies the file only when nothing else remains.
//!
//! What is checked: a structure tree, `/MarkInfo` saying the file is tagged and not suspect, a
//! title in the XMP metadata and the window showing it (`DisplayDocTitle`), every font embedded
//! (as the PDF/A check finds it), and the accessibility checker's machine-decidable rules (the
//! primary language, tagged content, annotations and form fields, the tab order, alternate
//! text, tables, lists, headings and the rest). Bookmarks are left out: ISO 14289-1 doesn't
//! require them. This is not a validator: a person still has to judge the reading order, the
//! tags' meaning, colour and the other manual checks.

use pdfcraft_cos::{Document, Object};

/// The PDF/UA part Save as PDF/UA declares.
pub const PART: u8 = 1;

/// One thing the document needs for PDF/UA-1.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    /// The ISO 14289-1 clause.
    pub clause: &'static str,
    /// The problem in English, with `{}` where `value` goes.
    pub pattern: &'static str,
    /// A font, or an accessibility rule's name.
    pub value: Option<String>,
    /// Whether Save as PDF/UA fixes it.
    pub fixable: bool,
}

impl Issue {
    fn new(clause: &'static str, pattern: &'static str, value: Option<String>, fixable: bool) -> Self {
        Issue { clause, pattern, value, fixable }
    }

    /// The problem in words: `translate` gives the pattern (and a rule's name) in the reader's
    /// language, and the value goes where the pattern says.
    pub fn said(&self, translate: &dyn Fn(&str) -> String) -> String {
        let pattern = translate(self.pattern);
        match &self.value {
            Some(v) if self.pattern.contains("{rule}") => pattern.replace("{rule}", &translate(v)),
            Some(v) => pattern.replace("{}", v),
            None => pattern,
        }
    }
}

fn catalog(doc: &Document) -> pdfcraft_cos::Dict {
    doc.root().and_then(|r| doc.get(r).as_dict().cloned()).unwrap_or_default()
}

fn sub_dict(doc: &Document, d: &pdfcraft_cos::Dict, key: &[u8]) -> pdfcraft_cos::Dict {
    d.get(key).and_then(|o| doc.resolve(o).as_dict().cloned()).unwrap_or_default()
}

/// Whether `key` holds `true`, directly or through a reference.
fn is_true(doc: &Document, d: &pdfcraft_cos::Dict, key: &[u8]) -> bool {
    d.get(key).is_some_and(|o| matches!(&*doc.resolve(o), Object::Bool(true)))
}

/// What `doc` needs for PDF/UA-1, in the order a person would fix it.
pub fn verify(doc: &Document) -> Vec<Issue> {
    let mut out = Vec::new();
    let cat = catalog(doc);
    let tagged = pdfcraft_a11y::has_struct_tree(doc);
    if !tagged {
        out.push(Issue::new("7.1", "The document isn't tagged (Make accessible adds tags)", None, false));
    }
    let mark = sub_dict(doc, &cat, b"MarkInfo");
    if tagged && !is_true(doc, &mark, b"Marked") {
        out.push(Issue::new("7.1", "The document doesn't say it is tagged (MarkInfo)", None, true));
    }
    if is_true(doc, &mark, b"Suspects") {
        out.push(Issue::new("7.1", "The document's tags are marked as suspect", None, false));
    }
    let title = pdfcraft_organize::info(doc, "Title").filter(|t| !t.trim().is_empty());
    if title.is_none() {
        out.push(Issue::new("7.1", "The document has no title", None, false));
    } else if !xmp_has_title(doc) {
        out.push(Issue::new("7.1", "The title isn't in the XMP metadata", None, true));
    }
    if !is_true(doc, &sub_dict(doc, &cat, b"ViewerPreferences"), b"DisplayDocTitle") {
        out.push(Issue::new("7.1", "The window doesn't show the document's title", None, true));
    }
    for i in pdfcraft_preflight::verify(doc, pdfcraft_preflight::Level::A2b) {
        if i.clause == "6.2.11.4" {
            out.push(match i.value {
                Some(font) => Issue::new("7.21.4.1", "The font {} isn't embedded", Some(font), false),
                None => Issue::new("7.21.4.1", "A font isn't embedded", None, false),
            });
        }
    }
    // The tagged-PDF and title rules are the checks above; ISO 14289-1 doesn't ask for bookmarks.
    let skip = [pdfcraft_a11y::Rule::TaggedPdf, pdfcraft_a11y::Rule::Title, pdfcraft_a11y::Rule::Bookmarks];
    let report = pdfcraft_a11y::check(doc, &pdfcraft_a11y::Options::default());
    for r in report.results.iter().filter(|r| !skip.contains(&r.rule)) {
        match r.status {
            pdfcraft_a11y::Status::Failed => {
                out.push(Issue::new("7", "The accessibility check fails: {rule}", Some(r.rule.name().to_string()), false))
            }
            // A rule a program can decide that came back for a person to check: the checker
            // couldn't read all it needed (a page past its decoding budget), so it isn't passed.
            pdfcraft_a11y::Status::Manual if !r.rule.manual() => {
                out.push(Issue::new("7", "The accessibility check couldn't finish: {rule}", Some(r.rule.name().to_string()), false))
            }
            _ => {}
        }
    }
    out
}

/// Whether the catalog's XMP packet has a `dc:title`.
fn xmp_has_title(doc: &Document) -> bool {
    pdfcraft_organize::xmp_title(doc).is_some_and(|t| !t.trim().is_empty())
}

/// Save as PDF/UA: mark a tagged document as tagged, have the window show its title, then
/// identify it as PDF/UA-1 (its title mirrored into XMP) when nothing else remains. Refused,
/// naming what remains, otherwise; the caller's edit then changes nothing.
pub fn convert(doc: &mut Document) -> Result<(), String> {
    let root = doc.root().ok_or("the PDF has no catalog")?;
    let cat = catalog(doc);
    let tagged = pdfcraft_a11y::has_struct_tree(doc);
    let mut mark = sub_dict(doc, &cat, b"MarkInfo");
    let mut prefs = sub_dict(doc, &cat, b"ViewerPreferences");
    if tagged {
        mark.set(b"Marked".to_vec(), Object::Bool(true));
    }
    prefs.set(b"DisplayDocTitle".to_vec(), Object::Bool(true));
    doc.update_dict(root, |c| {
        if tagged {
            c.set(b"MarkInfo".to_vec(), Object::Dict(mark));
        }
        c.set(b"ViewerPreferences".to_vec(), Object::Dict(prefs));
    })
    .map_err(|e| e.to_string())?;
    let left: Vec<Issue> = verify(doc).into_iter().filter(|i| !(i.fixable && i.pattern == "The title isn't in the XMP metadata")).collect();
    if let Some(first) = left.first() {
        let said = first.said(&|s| s.to_string());
        return Err(match left.len() {
            1 => format!("not identified as PDF/UA-1: {said}"),
            n => format!("not identified as PDF/UA-1: {said}, and {} more", n - 1),
        });
    }
    pdfcraft_organize::declare_pdfua(doc, PART).map_err(|e| e.to_string())?;
    Ok(())
}

impl crate::Document {
    /// Standards ▸ PDF/UA ▸ Verify: what the document needs for PDF/UA-1.
    pub fn pdfua_verify(&self) -> Vec<Issue> {
        self.editor.as_ref().map(|e| verify(&e.cos)).unwrap_or_default()
    }
}
