//! Standards ▸ PDF/X: checking a document against the parts of ISO 15930-7 (PDF/X-4) that can be
//! decided from the file, and Save as PDF/X, which fixes what needs no one's judgement and
//! identifies the file only when nothing else remains.
//!
//! What is checked: no encryption; a PDF/X output intent (`/S /GTS_PDFX`) with an embedded
//! destination profile; a trim box (or art box, not both) on every page, inside its media box;
//! `Trapped` said as True or False; a title; a file identifier; no JavaScript (in the catalog,
//! actions anywhere, chained ones included) and no additional actions on the document, its pages,
//! fields or annotations; every font embedded (as the PDF/A font check finds it). This is not a validator:
//! colour use against the output intent, transparency and overprint, optional content
//! configurations and the rest of the standard are not checked.

use pdfcraft_cos::{Dict, Document, Object, PdfString, Stream};

/// The PDF/X version Save as PDF/X declares.
pub const VERSION: &str = "PDF/X-4";
/// The printing condition Save as PDF/X adds when the file has none (ISO 12647-2 coated paper,
/// characterised by FOGRA39; registered at the ICC as "FOGRA39").
const CONDITION: &str = "FOGRA39";

/// One thing the document needs for PDF/X-4.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    /// The ISO 15930-7 clause.
    pub clause: &'static str,
    /// The problem in English, with `{}` where `value` goes.
    pub pattern: &'static str,
    /// A font, or a page number (from 1).
    pub value: Option<String>,
    /// Whether Save as PDF/X fixes it.
    pub fixable: bool,
}

impl Issue {
    fn new(clause: &'static str, pattern: &'static str, value: Option<String>, fixable: bool) -> Self {
        Issue { clause, pattern, value, fixable }
    }

    /// The problem in words: `translate` gives the pattern in the reader's language, and the
    /// value goes where the pattern says.
    pub fn said(&self, translate: &dyn Fn(&str) -> String) -> String {
        let pattern = translate(self.pattern);
        match &self.value {
            Some(v) => pattern.replace("{}", v),
            None => pattern,
        }
    }
}

fn catalog(doc: &Document) -> Dict {
    doc.root().and_then(|r| doc.get(r).as_dict().cloned()).unwrap_or_default()
}

fn rect(doc: &Document, d: &Dict, key: &[u8]) -> Option<[f64; 4]> {
    let o = doc.resolve(d.get(key)?);
    let [a, b, c, e] = o.as_array()?.as_slice() else { return None };
    let v = [a, b, c, e].map(|x| doc.resolve(x).as_f64());
    let [Some(x0), Some(y0), Some(x1), Some(y1)] = v else { return None };
    [x0, y0, x1, y1].iter().all(|x| x.is_finite()).then(|| [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
}

fn inside(inner: [f64; 4], outer: [f64; 4]) -> bool {
    const SLACK: f64 = 0.01;
    inner[0] >= outer[0] - SLACK && inner[1] >= outer[1] - SLACK && inner[2] <= outer[2] + SLACK && inner[3] <= outer[3] + SLACK
}

/// Whether the catalog has an output intent of type GTS_PDFX with a destination profile.
fn has_pdfx_intent(doc: &Document, cat: &Dict) -> bool {
    let Some(list) = cat.get(b"OutputIntents").map(|o| doc.resolve(o)) else { return false };
    list.as_array().is_some_and(|items| {
        items.iter().any(|i| {
            let i = doc.resolve(i);
            i.as_dict().is_some_and(|d| {
                d.name(b"S") == Some(b"GTS_PDFX") && d.get(b"DestOutputProfile").is_some_and(|p| matches!(&*doc.resolve(p), Object::Stream(_)))
            })
        })
    })
}

fn trapped_said(doc: &Document) -> bool {
    doc.trailer().get(b"Info").map(|i| doc.resolve(i)).and_then(|i| i.as_dict().and_then(|d| d.get(b"Trapped").map(|t| doc.resolve(t)))).is_some_and(
        |t| match &*t {
            Object::Name(n) => matches!(n.as_slice(), b"True" | b"False"),
            _ => false,
        },
    )
}

fn has_javascript(doc: &Document, cat: &Dict) -> bool {
    let names_js = cat.get(b"Names").map(|n| doc.resolve(n)).is_some_and(|n| n.as_dict().is_some_and(|d| d.get(b"JavaScript").is_some()));
    let open_js = cat.get(b"OpenAction").map(|a| doc.resolve(a)).is_some_and(|a| a.as_dict().is_some_and(|d| d.name(b"S") == Some(b"JavaScript")));
    names_js || open_js
}

/// What `doc` needs for PDF/X-4, in the order a person would fix it.
pub fn verify(doc: &Document) -> Vec<Issue> {
    let mut out = Vec::new();
    if doc.trailer().get(b"Encrypt").is_some() {
        out.push(Issue::new("6.1.2", "The document is encrypted", None, false));
    }
    let cat = catalog(doc);
    if !has_pdfx_intent(doc, &cat) {
        out.push(Issue::new("6.2.2", "The document has no PDF/X output intent", None, true));
    }
    for (n, p) in pdfcraft_model::pages(doc).iter().enumerate() {
        let page = Some((n + 1).to_string());
        let media = rect(doc, &p.dict, b"MediaBox");
        match (rect(doc, &p.dict, b"TrimBox"), rect(doc, &p.dict, b"ArtBox")) {
            (Some(_), Some(_)) => out.push(Issue::new("6.1.10", "Page {} has both a trim box and an art box", page, false)),
            (None, None) => out.push(Issue::new("6.1.10", "Page {} has no trim box", page, true)),
            (Some(b), None) | (None, Some(b)) => {
                if media.is_some_and(|m| !inside(b, m)) {
                    out.push(Issue::new("6.1.10", "Page {}'s trim box isn't inside its media box", page, false));
                }
            }
        }
    }
    if !trapped_said(doc) {
        out.push(Issue::new("6.1.11", "The document doesn't say whether it is trapped", None, true));
    }
    if pdfcraft_organize::info(doc, "Title").filter(|t| !t.trim().is_empty()).is_none() {
        out.push(Issue::new("6.1.12", "The document has no title", None, false));
    }
    if doc.trailer().get(b"ID").is_none() {
        out.push(Issue::new("6.1.3", "The document has no file identifier", None, true));
    }
    if cat.get(b"AA").is_some() || has_javascript(doc, &cat) {
        out.push(Issue::new("6.6", "The document has JavaScript or additional actions", None, true));
    }
    for i in pdfcraft_preflight::verify(doc, pdfcraft_preflight::Level::A2b) {
        match (i.clause, i.pattern) {
            ("6.2.11.4", _) => out.push(match i.value {
                Some(font) => Issue::new("6.3.5", "The font {} isn't embedded", Some(font), false),
                None => Issue::new("6.3.5", "A font isn't embedded", None, false),
            }),
            // JavaScript anywhere, and additional actions on pages, fields and annotations (which
            // can run it), as the PDF/A check finds them: Save as PDF/X removes only the
            // document's own, so these are for a person to take out. The document's own are the
            // check above.
            ("6.5.1", "A {} action isn't allowed") if i.value.as_deref() == Some("JavaScript") => {
                out.push(Issue::new("6.6", "A {} action isn't allowed", i.value, false))
            }
            ("6.5.2", p) if p != "The document has additional actions (/AA)" => out.push(Issue::new("6.6", p, i.value, false)),
            _ => {}
        }
    }
    out
}

/// Save as PDF/X: add a FOGRA39 output intent when there is no PDF/X one, give each page without
/// a trim or art box a trim box the size of what it shows, say the file isn't trapped unless it
/// says so, give it a file identifier, remove JavaScript and additional actions, then identify
/// it as PDF/X-4 when nothing else remains. Refused, naming what remains, otherwise; the
/// caller's edit then changes nothing.
pub fn convert(doc: &mut Document) -> Result<(), String> {
    let root = doc.root().ok_or("the PDF has no catalog")?;
    let mut cat = catalog(doc);
    if !has_pdfx_intent(doc, &cat) {
        let mut profile = Dict::new();
        profile.set(b"N".to_vec(), Object::Int(4));
        let profile = doc.add(Object::Stream(Stream::from_raw(profile, craft_cms::builtin::COATED_FOGRA39_ICC.to_vec())));
        let mut intent = Dict::new();
        intent.set(b"Type".to_vec(), Object::name("OutputIntent"));
        intent.set(b"S".to_vec(), Object::name("GTS_PDFX"));
        intent.set(b"OutputConditionIdentifier".to_vec(), PdfString::text(CONDITION));
        intent.set(b"RegistryName".to_vec(), PdfString::text("http://www.color.org"));
        intent.set(b"Info".to_vec(), PdfString::text("Coated FOGRA39 (ISO 12647-2:2004)"));
        intent.set(b"DestOutputProfile".to_vec(), Object::Ref(profile));
        let mut list = cat.get(b"OutputIntents").map(|o| doc.resolve(o)).and_then(|o| o.as_array().cloned()).unwrap_or_default();
        list.push(Object::Dict(intent));
        cat.set(b"OutputIntents".to_vec(), Object::Array(list));
    }
    cat.remove(b"AA");
    if let Some(mut names) = cat.get(b"Names").map(|n| doc.resolve(n)).and_then(|n| n.as_dict().cloned())
        && names.remove(b"JavaScript").is_some()
    {
        cat.set(b"Names".to_vec(), Object::Dict(names));
    }
    if cat.get(b"OpenAction").map(|a| doc.resolve(a)).is_some_and(|a| a.as_dict().is_some_and(|d| d.name(b"S") == Some(b"JavaScript"))) {
        cat.remove(b"OpenAction");
    }
    doc.update_dict(root, |c| *c = cat).map_err(|e| e.to_string())?;
    for p in pdfcraft_model::pages(doc) {
        if rect(doc, &p.dict, b"TrimBox").is_none() && rect(doc, &p.dict, b"ArtBox").is_none() {
            let crop = p.crop(doc);
            let trim = Object::Array(crop.iter().map(|v| Object::Real(*v)).collect());
            doc.update_dict(p.obj, |d| d.set(b"TrimBox".to_vec(), trim)).map_err(|e| e.to_string())?;
        }
    }
    if doc.trailer().get(b"ID").is_none() {
        let id = pdfcraft_cos::new_file_id(doc.bytes(), 0);
        doc.trailer_mut().set(b"ID".to_vec(), id);
    }
    // Trapped and the identification are written together, last.
    let left: Vec<Issue> = verify(doc).into_iter().filter(|i| !i.fixable).collect();
    if let Some(first) = left.first() {
        let said = first.said(&|s| s.to_string());
        return Err(match left.len() {
            1 => format!("not identified as {VERSION}: {said}"),
            n => format!("not identified as {VERSION}: {said}, and {} more", n - 1),
        });
    }
    pdfcraft_organize::declare_pdfx(doc, VERSION).map_err(|e| e.to_string())?;
    Ok(())
}

impl crate::Document {
    /// Standards ▸ PDF/X ▸ Verify: what the document needs for PDF/X-4.
    pub fn pdfx_verify(&self) -> Vec<Issue> {
        self.editor.as_ref().map(|e| verify(&e.cos)).unwrap_or_default()
    }
}
