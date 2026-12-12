//! Running segments through a provider.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::cache::{Cache, CacheKey};
use crate::privacy::{Consent, DataScope};
use crate::protect::{Masked, Protector};
use crate::provider::{Batch, Provider, Style};
use crate::qa::{self, Issue};
use crate::segment::{Segment, SegmentId, SegmentKind};
use crate::{Error, Lang, MAX_SEGMENT_CHARS, MAX_SEGMENTS};

/// A flag the person sets to stop a job; the job checks it before every request.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Whether a person has looked at a translation. Machine output is never marked reviewed by
/// this crate; only the review interface may do that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewState {
    /// Translated by a provider in this run.
    Machine,
    /// Taken from the cache (a machine translation from an earlier run).
    Cached,
    /// Not translated: its kind was excluded, or it had no text.
    Skipped,
}

/// One segment's result.
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentResult {
    pub id: SegmentId,
    pub page: u32,
    pub source: String,
    pub translation: String,
    pub state: ReviewState,
    pub issues: Vec<Issue>,
}

/// Progress after each request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub requests: usize,
}

/// Everything the job returns.
#[derive(Debug, Clone, PartialEq)]
pub struct JobOutput {
    pub results: Vec<SegmentResult>,
    /// Requests sent to the provider (not counting cache hits).
    pub requests: usize,
    /// Characters sent to the provider.
    pub chars_sent: u64,
}

/// What to translate and how.
#[derive(Debug, Clone)]
pub struct Job {
    pub from: Option<Lang>,
    pub to: Lang,
    pub style: Style,
    /// How much of the document the job sends, for the consent check.
    pub scope: DataScope,
    /// Segment kinds left as they are (for instance [`SegmentKind::Reference`]).
    pub skip: Vec<SegmentKind>,
    pub protector: Protector,
    /// The term base version, part of the cache key.
    pub terms_version: String,
    /// How many times a request that failed with [`Error::Transient`] is sent again.
    pub retries: u32,
}

impl Job {
    pub fn new(from: Option<Lang>, to: Lang, scope: DataScope) -> Self {
        Self { from, to, style: Style::default(), scope, skip: Vec::new(), protector: Protector::default(), terms_version: String::new(), retries: 2 }
    }

    /// Translate `segments` with `provider`. Nothing is sent unless `consent` allows this job's
    /// scope for the provider's location. Cached translations are reused and new ones stored.
    /// Requests are filled up to the provider's limits; each is retried on transient errors.
    pub fn run(
        &self,
        provider: &dyn Provider,
        segments: &[Segment],
        consent: Consent,
        cache: &mut dyn Cache,
        cancel: &Cancel,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<JobOutput, Error> {
        let info = provider.info();
        let caps = provider.capabilities();
        if !consent.allows(&info.location, self.scope) {
            let host = match &info.location {
                crate::Location::Remote { host } => host.clone(),
                crate::Location::OnDevice => info.name.clone(),
            };
            return Err(Error::ConsentRequired { scope: self.scope, host });
        }
        caps.supports(&info.name, self.from.as_ref(), &self.to)?;
        if segments.len() > MAX_SEGMENTS {
            return Err(Error::Invalid(format!("{} segments is more than one job takes ({MAX_SEGMENTS}); split the document", segments.len())));
        }
        if let Some(long) = segments.iter().find(|s| s.text.chars().count() > MAX_SEGMENT_CHARS) {
            return Err(Error::Invalid(format!("a segment on page {} is longer than {MAX_SEGMENT_CHARS} characters", long.page.saturating_add(1))));
        }
        let same_language = self.from.as_ref().is_some_and(|f| f == &self.to);
        let max_chars = caps.max_chars_per_request.max(1);
        let max_texts = caps.max_texts_per_request.max(1);

        let mut results: Vec<Option<SegmentResult>> = vec![None; segments.len()];
        // Pending: (index, masked, cache key).
        let mut pending: Vec<(usize, Masked, CacheKey)> = Vec::new();
        for (i, seg) in segments.iter().enumerate() {
            let skipped = |text: String| SegmentResult {
                id: seg.id,
                page: seg.page,
                source: seg.text.clone(),
                translation: text,
                state: ReviewState::Skipped,
                issues: Vec::new(),
            };
            if self.skip.contains(&seg.kind) || seg.text.trim().is_empty() {
                if let Some(slot) = results.get_mut(i) {
                    *slot = Some(skipped(seg.text.clone()));
                }
                continue;
            }
            let key = CacheKey::new(&seg.text, self.from.as_ref(), &self.to, &info.id, &info.model, self.style, &self.terms_version);
            if let Some(hit) = cache.get(&key) {
                if let Some(slot) = results.get_mut(i) {
                    *slot = Some(SegmentResult { state: ReviewState::Cached, ..skipped(hit) });
                }
                continue;
            }
            pending.push((i, self.protector.mask(&seg.text), key));
        }

        let total = segments.len();
        let mut done = total - pending.len();
        let mut requests = 0usize;
        let mut chars_sent = 0u64;
        let mut start = 0usize;
        while start < pending.len() {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            // Fill one request up to the limits; one over-long text goes alone.
            let mut end = start;
            let mut chars = 0usize;
            while let Some((_, masked, _)) = pending.get(end) {
                let len = masked.text.chars().count();
                if end > start && (end - start >= max_texts || chars.saturating_add(len) > max_chars) {
                    break;
                }
                chars = chars.saturating_add(len);
                end += 1;
            }
            let group = pending.get(start..end).unwrap_or_default();
            let texts: Vec<String> = group.iter().map(|(_, m, _)| m.text.clone()).collect();
            let batch = Batch { from: self.from.as_ref(), to: &self.to, style: self.style, texts: &texts };
            let translated = self.send(provider, &batch, cancel)?;
            requests += 1;
            chars_sent = chars_sent.saturating_add(chars as u64);
            if translated.len() != texts.len() {
                return Err(Error::Mismatch { sent: texts.len(), got: translated.len() });
            }
            for ((i, masked, key), out) in group.iter().zip(translated) {
                let (restored, report) = masked.restore(&out);
                let issues = qa::check(&masked.text, &out, &masked.spans, &report, same_language);
                if issues.is_empty() {
                    cache.put(*key, restored.clone());
                }
                if let (Some(slot), Some(seg)) = (results.get_mut(*i), segments.get(*i)) {
                    *slot = Some(SegmentResult {
                        id: seg.id,
                        page: seg.page,
                        source: seg.text.clone(),
                        translation: restored,
                        state: ReviewState::Machine,
                        issues,
                    });
                }
            }
            done += end - start;
            progress(Progress { done, total, requests });
            start = end;
        }
        Ok(JobOutput { results: results.into_iter().flatten().collect(), requests, chars_sent })
    }

    fn send(&self, provider: &dyn Provider, batch: &Batch<'_>, cancel: &Cancel) -> Result<Vec<String>, Error> {
        let mut attempt = 0u32;
        loop {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            match provider.translate(batch, cancel) {
                Err(Error::Transient(why)) if attempt < self.retries => {
                    attempt += 1;
                    log::warn!("translate: attempt {attempt} failed ({why}); trying again");
                }
                other => return other,
            }
        }
    }
}
