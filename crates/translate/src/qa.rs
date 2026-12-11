//! Checks on each translation. They flag; they never change the text.

use crate::protect::RestoreReport;

/// Something a reviewer should look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// The provider returned nothing.
    Empty,
    /// The translation is the source unchanged.
    Untranslated,
    /// Protected spans (DOI, URL, citation, formula …) the provider dropped; they were appended
    /// at the end of the translation so nothing is lost, but their place must be checked.
    ProtectedMissing(Vec<String>),
    /// Protected spans that appear more than once in the translation.
    ProtectedRepeated(Vec<String>),
    /// Numbers in the source that are not in the translation, or the other way round.
    NumbersChanged { missing: Vec<String>, added: Vec<String> },
}

/// Check one translation. `source` and `translated` are the masked texts (protected spans are
/// placeholders, so their digits are not counted twice); `spans` names them for the report.
pub fn check(source: &str, translated: &str, spans: &[String], restore: &RestoreReport, same_language: bool) -> Vec<Issue> {
    let mut issues = Vec::new();
    if translated.trim().is_empty() && !source.trim().is_empty() {
        issues.push(Issue::Empty);
        return issues;
    }
    if !same_language && translated.trim() == source.trim() && source.chars().any(char::is_alphabetic) {
        issues.push(Issue::Untranslated);
    }
    let name = |ns: &[usize]| ns.iter().filter_map(|&n| spans.get(n).cloned()).collect::<Vec<_>>();
    if !restore.missing.is_empty() {
        issues.push(Issue::ProtectedMissing(name(&restore.missing)));
    }
    if !restore.repeated.is_empty() {
        issues.push(Issue::ProtectedRepeated(name(&restore.repeated)));
    }
    let mut want = numbers(&strip_placeholders(source));
    let mut got = numbers(&strip_placeholders(translated));
    let mut missing = Vec::new();
    want.sort();
    got.sort();
    for n in want {
        if let Some(i) = got.iter().position(|g| *g == n) {
            got.remove(i);
        } else {
            missing.push(n);
        }
    }
    if !missing.is_empty() || !got.is_empty() {
        issues.push(Issue::NumbersChanged { missing, added: got });
    }
    issues
}

/// Digit runs, with decimal separators inside them normalised (`1,234.5` and `1 234,5` both
/// read as `12345`), so a translation that only changes the grouping style is not flagged.
fn numbers(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            current.push(c);
        } else if !current.is_empty() && matches!(c, '.' | ',' | '\u{a0}' | '\u{202f}' | '\'') && chars.peek().is_some_and(|n| n.is_ascii_digit()) {
            continue;
        } else if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn strip_placeholders(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for c in text.chars() {
        match c {
            '⟦' => inside = true,
            '⟧' if inside => inside = false,
            _ if inside => {}
            _ => out.push(c),
        }
    }
    out
}
