//! Spans that must come back exactly as they were.
//!
//! Before a text is sent, every protected span is replaced by a placeholder `⟦n⟧` (n counts from
//! 0 within the text) and kept aside; [`Masked::restore`] puts the spans back into the
//! translation and reports any placeholder the provider lost, repeated or invented. The span's
//! own text is never sent, so a DOI, a citation or a formula can't be translated or altered.

use std::sync::OnceLock;

use regex::Regex;

/// The most spans protected in one text; past this the rest are left in the text (and the
/// number check in [`crate::qa`] still watches them).
pub const MAX_SPANS: usize = 1_000;

const OPEN: char = '⟦';
const CLOSE: char = '⟧';

/// The built-in patterns, in priority order (earlier wins where two overlap).
const PATTERNS: &[(&str, &str)] = &[
    ("url", r#"(?i)\b(?:https?|ftp)://[^\s<>"'⟦⟧]+"#),
    ("doi", r#"(?i)\b(?:doi:\s*)?10\.\d{4,9}/[^\s<>"'⟦⟧]+"#),
    ("email", r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b"),
    ("orcid", r"\b\d{4}-\d{4}-\d{4}-\d{3}[\dX]\b"),
    ("isbn", r"\bISBN(?:-1[03])?:?\s*(?:97[89][- ]?)?\d{1,5}[- ]?\d{1,7}[- ]?\d{1,7}[- ]?[\dX]\b"),
    ("issn", r"\b[EeLl]?ISSN:?\s*\d{4}-\d{3}[\dX]\b"),
    ("citation", r"\[\d{1,4}(?:\s*[-–,]\s*\d{1,4})*\]"),
    ("math", r"\$[^$\n]{1,400}\$|\\\([^\n]{1,400}?\\\)"),
];

/// Trailing characters that end a sentence rather than an address.
const TRAILING: &[char] = &['.', ',', ';', ':', ')', ']', '}', '>', '!', '?', '。', '，', '；', '：', '）', '」', '』'];

fn compiled() -> &'static [Regex] {
    static RES: OnceLock<Vec<Regex>> = OnceLock::new();
    RES.get_or_init(|| {
        PATTERNS
            .iter()
            .filter_map(|(name, pat)| match Regex::new(pat) {
                Ok(re) => Some(re),
                Err(e) => {
                    log::error!("translate: protected-span pattern {name} does not compile: {e}");
                    None
                }
            })
            .collect()
    })
}

/// Finds the spans to protect: the built-in patterns plus terms the person never wants
/// translated (names, product names, glossary entries marked "keep").
#[derive(Debug, Clone, Default)]
pub struct Protector {
    keep: Vec<String>,
}

impl Protector {
    /// A protector with the built-in patterns and these do-not-translate terms (empty and
    /// duplicate terms are dropped; longer terms win over shorter ones they contain).
    pub fn new(keep: impl IntoIterator<Item = String>) -> Self {
        let mut keep: Vec<String> = keep.into_iter().map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()).collect();
        keep.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()).then_with(|| a.cmp(b)));
        keep.dedup();
        Self { keep }
    }

    /// Mask `text`.
    pub fn mask(&self, text: &str) -> Masked {
        let mut found: Vec<(usize, usize)> = Vec::new();
        for re in compiled() {
            for m in re.find_iter(text) {
                let trimmed = m.as_str().trim_end_matches(TRAILING);
                // A closing bracket that belongs to the span (balanced inside it) stays.
                let end = m.start() + rebalance(m.as_str(), trimmed.len());
                push_span(&mut found, m.start(), end);
            }
        }
        for term in &self.keep {
            for (start, _) in text.match_indices(term.as_str()) {
                if is_word_boundary(text, start, start + term.len()) {
                    push_span(&mut found, start, start + term.len());
                }
            }
        }
        found.sort_unstable();
        found.truncate(MAX_SPANS);

        let mut masked = String::with_capacity(text.len());
        let mut spans = Vec::with_capacity(found.len());
        let mut at = 0usize;
        for (start, end) in found {
            let (Some(before), Some(span)) = (text.get(at..start), text.get(start..end)) else { continue };
            masked.push_str(before);
            masked.push_str(&placeholder(spans.len()));
            spans.push(span.to_owned());
            at = end;
        }
        masked.push_str(text.get(at..).unwrap_or_default());
        Masked { text: masked, spans }
    }
}

/// A text with its protected spans replaced by placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Masked {
    /// What is sent.
    pub text: String,
    /// The spans, by placeholder number.
    pub spans: Vec<String>,
}

/// What went wrong putting spans back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RestoreReport {
    /// Placeholders that did not come back; their spans are appended at the end so nothing is lost.
    pub missing: Vec<usize>,
    /// Placeholders that came back more than once (each copy is restored).
    pub repeated: Vec<usize>,
    /// Placeholder-like marks that name no span; left as they are.
    pub unknown: usize,
}

impl RestoreReport {
    pub fn is_clean(&self) -> bool {
        self.missing.is_empty() && self.repeated.is_empty() && self.unknown == 0
    }
}

impl Masked {
    /// Put the spans back into `translated`.
    pub fn restore(&self, translated: &str) -> (String, RestoreReport) {
        let mut out = String::with_capacity(translated.len());
        let mut seen = vec![0usize; self.spans.len()];
        let mut report = RestoreReport::default();
        let mut rest = translated;
        while let Some(open) = rest.find(OPEN) {
            let (before, after_open) = rest.split_at(open);
            out.push_str(before);
            let inner = after_open.get(OPEN.len_utf8()..).unwrap_or_default();
            let close = inner.find(CLOSE).filter(|&c| c <= 6);
            let number = close.and_then(|c| inner.get(..c)).and_then(|n| n.trim().parse::<usize>().ok());
            match (close, number.and_then(|n| self.spans.get(n).map(|s| (n, s)))) {
                (Some(c), Some((n, span))) => {
                    out.push_str(span);
                    if let Some(count) = seen.get_mut(n) {
                        *count = count.saturating_add(1);
                    }
                    rest = inner.get(c + CLOSE.len_utf8()..).unwrap_or_default();
                }
                _ => {
                    report.unknown = report.unknown.saturating_add(1);
                    out.push(OPEN);
                    rest = inner;
                }
            }
        }
        out.push_str(rest);
        for (n, count) in seen.iter().enumerate() {
            match count {
                0 => {
                    report.missing.push(n);
                    if let Some(span) = self.spans.get(n) {
                        out.push(' ');
                        out.push_str(span);
                    }
                }
                1 => {}
                _ => report.repeated.push(n),
            }
        }
        (out, report)
    }
}

fn placeholder(n: usize) -> String {
    format!("{OPEN}{n}{CLOSE}")
}

/// Keep closing brackets that are balanced by an opening one inside the span (a DOI such as
/// `10.1002/(SICI)1097-4636(199706)`): return the byte length to keep.
fn rebalance(full: &str, trimmed_len: usize) -> usize {
    let mut keep = trimmed_len;
    let tail = full.get(trimmed_len..).unwrap_or_default();
    for c in tail.chars() {
        let (open, close) = match c {
            ')' => ('(', ')'),
            ']' => ('[', ']'),
            _ => break,
        };
        let head = full.get(..keep).unwrap_or_default();
        if head.matches(open).count() > head.matches(close).count() {
            keep += c.len_utf8();
        } else {
            break;
        }
    }
    keep
}

fn push_span(found: &mut Vec<(usize, usize)>, start: usize, end: usize) {
    if end > start && !found.iter().any(|&(s, e)| start < e && s < end) {
        found.push((start, end));
    }
}

fn is_word_boundary(text: &str, start: usize, end: usize) -> bool {
    let before = text.get(..start).and_then(|s| s.chars().next_back());
    let after = text.get(end..).and_then(|s| s.chars().next());
    let joins = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    !joins(before) && !joins(after)
}
