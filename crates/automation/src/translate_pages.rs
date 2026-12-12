//! `translate_pages`: translate a document paragraph by paragraph through Pagewise Translate
//! (`psg-translate`), with stable segment ids, protected spans and quality checks.
//!
//! Like `ai_ask` and `ai_translate`, the call names the AI provider, the key comes from the
//! `PSG_AI_API_KEY` environment variable, and requests go only through the transport the host
//! gave; this crate opens no sockets. A provider that is not on this computer is refused unless
//! the call passes `consent` covering what would be sent.

use serde_json::{Value, json};

use psg_translate::ai::AiProvider;
use psg_translate::{Cancel, Consent, DataScope, Issue, Job, Lang, Line, MemoryCache, Protector, ReviewState, Segment, SegmentKind, Style};

use crate::error::failed;
use crate::json::Args;
use crate::{Automation, Result, ToolError};

/// The most do-not-translate terms taken, and the longest one.
const MAX_KEEP_TERMS: usize = 500;
const MAX_KEEP_CHARS: usize = 200;

fn invalid(what: impl Into<String>) -> ToolError {
    ToolError::InvalidArgs(what.into())
}

fn issue_json(issue: &Issue) -> Value {
    match issue {
        Issue::Empty => json!({ "kind": "empty" }),
        Issue::Untranslated => json!({ "kind": "untranslated" }),
        Issue::ProtectedMissing(spans) => json!({ "kind": "protected_missing", "spans": spans }),
        Issue::ProtectedRepeated(spans) => json!({ "kind": "protected_repeated", "spans": spans }),
        Issue::NumbersChanged { missing, added } => json!({ "kind": "numbers_changed", "missing": missing, "added": added }),
    }
}

fn state_name(state: ReviewState) -> &'static str {
    match state {
        ReviewState::Machine => "machine",
        ReviewState::Cached => "cached",
        ReviewState::Skipped => "skipped",
    }
}

impl Automation {
    pub(crate) fn translate_pages(&mut self, a: &Args) -> Result<Value> {
        let to = Lang::parse(a.str("to")?).map_err(|e| invalid(format!("to: {e}")))?;
        let from = match a.opt_str("from")? {
            None => None,
            Some(t) => Some(Lang::parse(t).map_err(|e| invalid(format!("from: {e}")))?),
        };
        let style = match a.opt_str("style")?.unwrap_or("academic") {
            "literal" => Style::Literal,
            "academic" => Style::Academic,
            "technical" => Style::Technical,
            "natural" => Style::Natural,
            "plain" => Style::Plain,
            other => return Err(invalid(format!("style must be literal, academic, technical, natural or plain, not {other:?}"))),
        };
        let consent = match a.opt_str("consent")?.unwrap_or("none") {
            "none" => Consent::default(),
            "pages" => Consent::up_to(DataScope::Pages),
            "full_text" => Consent::up_to(DataScope::FullText),
            other => return Err(invalid(format!("consent must be none, pages or full_text, not {other:?}"))),
        };
        let keep: Vec<String> = match a.get("keep") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) if items.len() <= MAX_KEEP_TERMS => items
                .iter()
                .map(|v| v.as_str().filter(|s| s.chars().count() <= MAX_KEEP_CHARS).map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| Args::wrong("keep", &format!("an array of strings of at most {MAX_KEEP_CHARS} characters")))?,
            Some(_) => return Err(Args::wrong("keep", &format!("an array of at most {MAX_KEEP_TERMS} strings"))),
        };
        let out_path = a.opt_str("path")?;
        if let Some(p) = out_path
            && !p.to_ascii_lowercase().ends_with(".json")
        {
            return Err(invalid("path must end in .json: the segments are written as JSON"));
        }
        let profile = crate::ai::provider(a.get("provider"))?;
        let Some(transport) = self.ai_transport.clone() else {
            return Err(failed(
                "this host has no network access for AI providers: the automation tools and pdfcraft-cli open no sockets. Use Pagewise, or a host that provides a transport",
            ));
        };
        let target = match out_path {
            Some(p) => Some(self.resolve(p, true)?),
            None => None,
        };

        let doc = self.doc_to_copy(a)?;
        let (id, count) = (doc.id, doc.info.pages.len());
        let fingerprint = psg_translate::fingerprint(&doc.bytes);
        let pages = match a.opt_ints("pages")? {
            Some(_) => self.pages(a, "pages")?,
            None => (0..count).collect(),
        };
        let scope = if pages.len() == count { DataScope::FullText } else { DataScope::Pages };
        let texts = self.page_texts(id, &pages)?;
        let mut segments = Vec::new();
        for (page, text) in pages.iter().zip(texts.iter()) {
            let page = u32::try_from(*page).unwrap_or(u32::MAX);
            let mut lines: Vec<Line> = Vec::new();
            let mut current: Option<(u32, Line)> = None;
            for (i, g) in text.glyphs.iter().enumerate() {
                let line_no = text.line_of.get(i).copied().unwrap_or_default();
                match &mut current {
                    Some((n, line)) if *n == line_no => {
                        if text.space_before.get(i).copied().unwrap_or(false) {
                            line.text.push(' ');
                        }
                        line.text.push_str(&g.text);
                        let b = &mut line.bbox;
                        *b = [b[0].min(g.rect[0]), b[1].min(g.rect[1]), b[2].max(g.rect[2]), b[3].max(g.rect[3])];
                    }
                    _ => {
                        if let Some((_, done)) = current.take() {
                            lines.push(done);
                        }
                        current = Some((line_no, Line { text: g.text.clone(), bbox: g.rect }));
                    }
                }
            }
            if let Some((_, done)) = current {
                lines.push(done);
            }
            for (ordinal, p) in psg_translate::paragraphs(&lines).into_iter().enumerate() {
                let ordinal = u32::try_from(ordinal).unwrap_or(u32::MAX);
                let mut seg = Segment::new(&fingerprint, page, ordinal, SegmentKind::Paragraph, p.text);
                seg.bbox = Some(p.bbox);
                segments.push(seg);
            }
        }
        if segments.is_empty() {
            return Err(failed("the pages have no text to translate; run ocr first on scanned pages"));
        }

        // Consent first, so a refused call needs no key and sends nothing.
        if !psg_ai::provider::is_loopback(&profile.base_url) && !consent.allows(&psg_translate::Location::Remote { host: String::new() }, scope) {
            return Err(failed(format!(
                "this provider is not on this computer: sending {scope} needs consent. Pass consent \"{}\" to allow it",
                if scope == DataScope::FullText { "full_text" } else { "pages" }
            )));
        }
        let key = std::env::var(psg_ai::secret::KEY_ENV).ok().filter(|k| !k.trim().is_empty());
        if profile.needs_key() && key.is_none() {
            return Err(failed(format!("this provider needs an API key: set the {} environment variable", psg_ai::secret::KEY_ENV)));
        }
        let provider = AiProvider::new(profile, key, transport).map_err(|e| invalid(format!("provider: {e}")))?;
        let mut job = Job::new(from, to.clone(), scope);
        job.style = style;
        job.protector = Protector::new(keep);
        let info = psg_translate::Provider::info(&provider);
        let output =
            job.run(&provider, &segments, consent, &mut MemoryCache::new(segments.len()), &Cancel::default(), &mut |_| {}).map_err(|e| match e {
                psg_translate::Error::ConsentRequired { scope, host } => failed(format!(
                    "{host} is not on this computer: sending {scope} needs consent. Pass consent \"{}\" to allow it",
                    if scope == DataScope::FullText { "full_text" } else { "pages" }
                )),
                psg_translate::Error::Invalid(m) => invalid(m),
                other => failed(other.to_string()),
            })?;

        let with_issues = output.results.iter().filter(|r| !r.issues.is_empty()).count();
        let mut out = json!({
            "segments": output.results.iter().map(|r| json!({
                "id": r.id.hex(),
                "page": r.page.saturating_add(1),
                "bbox": segments.iter().find(|s| s.id == r.id).and_then(|s| s.bbox),
                "source": r.source,
                "translation": r.translation,
                "state": state_name(r.state),
                "issues": r.issues.iter().map(issue_json).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "to": to.as_str(),
            "from": job.from.as_ref().map(Lang::as_str),
            "provider": { "id": info.id, "model": info.model, "on_device": info.location == psg_translate::Location::OnDevice, "languages_verified": false },
            "requests": output.requests,
            "chars_sent": output.chars_sent,
            "segments_with_issues": with_issues,
            "reviewed": false,
        });
        if let Some(target) = target {
            let bytes = serde_json::to_vec_pretty(&out).map_err(|e| failed(format!("could not write the segments: {e}")))?;
            crate::write_atomic(&target, &bytes)?;
            out["path"] = json!(target);
        }
        Ok(out)
    }
}
