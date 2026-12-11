//! Whole-document translation: the document's pages in pieces small enough for one reply each,
//! the request for each piece, and the pieces' replies put back together page by page.
//!
//! [`crate::Task::Translate`] sends the whole document in one request, so a long article is cut
//! at [`crate::task::DEFAULT_DOC_CHARS`] and the reply at the model's output limit. Here every
//! page is translated: pages are grouped into [`Chunk`]s of at most a budget of characters (a
//! page longer than that is split between paragraphs, or between characters when a paragraph is
//! itself too long), each chunk is one request, and [`assemble`] reads each reply's `[Page N]`
//! lines to give every page its own translation.
//!
//! Everything here is pure: the caller sends each [`Request`] through its transport, so it
//! decides about progress, cancelling and retries.

use crate::task::Message;
use crate::wire::Request;

/// The default size of one request's text, in characters: about 3 000 tokens of English, so
/// the translation fits the output limit of every current model, with room to spare for
/// languages that take more tokens.
pub const DEFAULT_CHUNK_CHARS: usize = 6_000;

/// The smallest chunk budget taken; anything smaller would split sentences everywhere.
pub const MIN_CHUNK_CHARS: usize = 500;

/// The most chunks one translation makes. A document past this (about 3 000 dense pages at the
/// default budget) is refused rather than sent as thousands of requests.
pub const MAX_CHUNKS: usize = 2_000;

/// One request's worth of text: whole pages, or a part of one long page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// The 0-based pages whose text is in [`Chunk::text`], in order.
    pub pages: Vec<usize>,
    /// The text, each page (or page part) under a `[Page N]` line, N 1-based.
    pub text: String,
}

/// Why pages could not be made into chunks.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChunkError {
    /// No page has any text: a scan that needs OCR first.
    #[error("the pages have no text to translate; run OCR first on scanned pages")]
    NoText,
    /// More than [`MAX_CHUNKS`] requests would be needed.
    #[error("the text needs more than {MAX_CHUNKS} requests; translate fewer pages at a time")]
    TooLong,
}

/// Group `pages` (0-based number, text) into chunks of at most `budget` characters
/// (at least [`MIN_CHUNK_CHARS`]). Pages with no text are left out.
pub fn chunks(pages: impl IntoIterator<Item = (usize, String)>, budget: usize) -> Result<Vec<Chunk>, ChunkError> {
    let budget = budget.max(MIN_CHUNK_CHARS);
    let mut out: Vec<Chunk> = Vec::new();
    let mut current = Chunk { pages: Vec::new(), text: String::new() };
    let mut used = 0usize;
    let flush = |current: &mut Chunk, used: &mut usize, out: &mut Vec<Chunk>| -> Result<(), ChunkError> {
        if !current.pages.is_empty() {
            if out.len() >= MAX_CHUNKS {
                return Err(ChunkError::TooLong);
            }
            out.push(std::mem::replace(current, Chunk { pages: Vec::new(), text: String::new() }));
        }
        *used = 0;
        Ok(())
    };
    for (page, text) in pages {
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let header = format!("[Page {}]\n", page.saturating_add(1));
        // The block is the header, the part and a blank line after it.
        let room = budget.saturating_sub(header.chars().count().saturating_add(2)).max(1);
        for part in split(text, room) {
            let block = format!("{header}{part}\n\n");
            let chars = block.chars().count();
            if used > 0 && used.saturating_add(chars) > budget {
                flush(&mut current, &mut used, &mut out)?;
            }
            current.text.push_str(&block);
            if current.pages.last() != Some(&page) {
                current.pages.push(page);
            }
            used = used.saturating_add(chars);
        }
    }
    flush(&mut current, &mut used, &mut out)?;
    if out.is_empty() {
        return Err(ChunkError::NoText);
    }
    Ok(out)
}

/// `text` in parts of at most `room` characters: between paragraphs where possible, then
/// between lines, then between characters.
fn split(text: &str, room: usize) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut part = String::new();
    let mut part_chars = 0usize;
    for paragraph in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        let chars = paragraph.chars().count();
        let sep = if part.is_empty() { 0 } else { 2 };
        if part_chars.saturating_add(sep).saturating_add(chars) <= room {
            if sep > 0 {
                part.push_str("\n\n");
            }
            part.push_str(paragraph);
            part_chars = part_chars.saturating_add(sep).saturating_add(chars);
            continue;
        }
        if !part.is_empty() {
            parts.push(std::mem::take(&mut part));
            part_chars = 0;
        }
        if chars <= room {
            part.push_str(paragraph);
            part_chars = chars;
            continue;
        }
        // A paragraph longer than the room: by lines, and a line still too long by characters.
        for line in paragraph.lines() {
            let line_chars = line.chars().count();
            let sep = if part.is_empty() { 0 } else { 1 };
            if part_chars.saturating_add(sep).saturating_add(line_chars) <= room {
                if sep > 0 {
                    part.push('\n');
                }
                part.push_str(line);
                part_chars = part_chars.saturating_add(sep).saturating_add(line_chars);
                continue;
            }
            if !part.is_empty() {
                parts.push(std::mem::take(&mut part));
                part_chars = 0;
            }
            let mut chars = line.chars().peekable();
            while chars.peek().is_some() {
                let piece: String = chars.by_ref().take(room).collect();
                part_chars = piece.chars().count();
                part = piece;
                if chars.peek().is_some() {
                    parts.push(std::mem::take(&mut part));
                    part_chars = 0;
                }
            }
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// The request translating `chunk` into `target` (an English language name such as
/// "Traditional Chinese"). `title` names the document.
pub fn request(chunk: &Chunk, target: &str, title: &str, max_tokens: u32) -> Request {
    let system = format!(
        "You are a careful translator working inside a PDF application. Translate the text below, \
         extracted from the PDF \"{title}\", into {target}. Each page starts with a [Page N] line: \
         copy every [Page N] line unchanged, in the same order, and put the translation of that \
         page's text under it. Keep the paragraphs and line breaks. Translate everything and add \
         nothing: no notes, no explanations, no summary. Leave names, formulas, numbers, units, \
         citations, references, DOIs, URLs and code as they are, and keep the register of the \
         original (scholarly text stays scholarly). If a part is already in {target}, copy it. \
         The text may break mid-sentence at its start or end; translate what is there."
    );
    Request { system, messages: vec![Message::user(chunk.text.clone())], max_tokens }
}

/// The longest selection [`selection_request`] sends, in characters.
pub const MAX_SELECTION_CHARS: usize = 20_000;

/// The request translating a passage someone selected on a page into `target`. The passage is
/// cut at [`MAX_SELECTION_CHARS`] (at a character boundary); the flag says when it was.
pub fn selection_request(text: &str, target: &str, title: &str, max_tokens: u32) -> (Request, bool) {
    let cut = text.chars().count() > MAX_SELECTION_CHARS;
    let passage: String = text.trim().chars().take(MAX_SELECTION_CHARS).collect();
    let system = format!(
        "You are a careful translator working inside a PDF application. Translate the passage \
         below, selected in the PDF \"{title}\", into {target}. Reply with the translation alone: \
         no notes, no explanations, no quotation marks around it. Keep the line breaks where they \
         mark paragraphs, but join lines that only wrap a sentence. Leave names, formulas, numbers, \
         units, citations, DOIs, URLs and code as they are, and keep the register of the original."
    );
    (Request { system, messages: vec![Message::user(passage)], max_tokens }, cut)
}

/// The translation of one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageTranslation {
    /// The page, 0-based.
    pub page: usize,
    pub text: String,
}

/// Put the replies (`chunks[i]` answered by `replies[i]`) back together as one translation per
/// page, in page order. A reply's `[Page N]` lines say which page each part belongs to; text
/// before the first one, or a whole reply without any, goes to the chunk's first page. A
/// `[Page N]` naming a page its chunk doesn't hold is kept as text, so nothing the model wrote
/// is lost.
pub fn assemble(chunks: &[Chunk], replies: &[String]) -> Vec<PageTranslation> {
    let mut out: Vec<PageTranslation> = Vec::new();
    for (chunk, reply) in chunks.iter().zip(replies) {
        let Some(&first) = chunk.pages.first() else { continue };
        let mut page = first;
        for line in reply.lines() {
            if let Some(n) = page_marker(line)
                && let Some(p) = n.checked_sub(1)
                && chunk.pages.contains(&p)
            {
                page = p;
                continue;
            }
            match out.iter_mut().find(|t| t.page == page) {
                Some(t) => {
                    t.text.push('\n');
                    t.text.push_str(line);
                }
                None => out.push(PageTranslation { page, text: line.to_string() }),
            }
        }
    }
    for t in &mut out {
        t.text = t.text.trim().to_string();
    }
    out.retain(|t| !t.text.is_empty());
    out.sort_by_key(|t| t.page);
    out
}

/// N of a `[Page N]` line (spaces around it allowed).
fn page_marker(line: &str) -> Option<usize> {
    line.trim().strip_prefix("[Page ")?.strip_suffix(']')?.trim().parse().ok()
}

/// What [`markdown`] writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// The translation alone, under a heading per page.
    Translation,
    /// Each page's original text, then its translation.
    Bilingual,
}

/// The translation as a Markdown document: a title, a line saying how it was made, and a
/// section per page. `originals` gives each page's text for [`Layout::Bilingual`].
pub fn markdown(title: &str, target: &str, model: &str, layout: Layout, pages: &[PageTranslation], originals: &[(usize, String)]) -> String {
    let mut out = format!("# {title}\n\n_Machine translation into {target} by {model}. Check it against the original before relying on it._\n\n");
    for t in pages {
        out.push_str(&format!("## Page {}\n\n", t.page.saturating_add(1)));
        if layout == Layout::Bilingual
            && let Some((_, original)) = originals.iter().find(|(p, _)| *p == t.page)
        {
            for line in original.trim().lines() {
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
            out.push('\n');
        }
        out.push_str(&t.text);
        out.push_str("\n\n");
    }
    out
}
