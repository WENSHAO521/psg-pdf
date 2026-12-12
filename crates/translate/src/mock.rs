//! A deterministic provider for tests and offline demonstrations. It "translates" by tagging each
//! text with the target language, so tests can check ordering, batching, placeholders and
//! caching without a network or a paid API. It is never offered as a real translation service.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::Error;
use crate::job::Cancel;
use crate::privacy::Location;
use crate::provider::{Batch, Capabilities, Languages, Provider, ProviderInfo};

/// How the mock answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Behaviour {
    /// `[to] text`, placeholders kept.
    #[default]
    Tag,
    /// Echo the text unchanged (to test the untranslated check).
    Echo,
    /// Drop every placeholder (to test protected-span recovery).
    DropPlaceholders,
    /// Return one translation fewer than asked.
    ShortReply,
}

#[derive(Debug)]
pub struct MockProvider {
    pub location: Location,
    pub capabilities: Capabilities,
    pub behaviour: Behaviour,
    /// How many of the next calls fail with [`Error::Transient`].
    pub fail_next: AtomicUsize,
    /// Calls made so far.
    pub calls: AtomicUsize,
}

impl MockProvider {
    pub fn new(behaviour: Behaviour) -> Self {
        Self {
            location: Location::OnDevice,
            capabilities: Capabilities {
                languages: Languages::Unverified,
                detects_source: true,
                max_chars_per_request: 1_000,
                max_texts_per_request: 50,
                price: None,
            },
            behaviour,
            fail_next: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
        }
    }

    /// Use up one of the planned failures, if any is left.
    fn take_failure(&self) -> bool {
        let mut left = self.fail_next.load(Ordering::Relaxed);
        while let Some(next) = left.checked_sub(1) {
            match self.fail_next.compare_exchange(left, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return true,
                Err(now) => left = now,
            }
        }
        false
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }
}

impl Provider for MockProvider {
    fn info(&self) -> ProviderInfo {
        ProviderInfo { id: "mock".into(), name: "Mock".into(), model: "mock-1".into(), location: self.location.clone(), needs_key: false }
    }

    fn capabilities(&self) -> Capabilities {
        self.capabilities.clone()
    }

    fn translate(&self, batch: &Batch<'_>, cancel: &Cancel) -> Result<Vec<String>, Error> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if self.take_failure() {
            return Err(Error::Transient("mock: busy".into()));
        }
        let mut out: Vec<String> = batch
            .texts
            .iter()
            .map(|t| match self.behaviour {
                Behaviour::Tag | Behaviour::ShortReply => format!("[{}] {t}", batch.to),
                Behaviour::Echo => t.clone(),
                Behaviour::DropPlaceholders => {
                    let mut s = String::new();
                    let mut inside = false;
                    for c in t.chars() {
                        match c {
                            '⟦' => inside = true,
                            '⟧' if inside => inside = false,
                            _ if inside => {}
                            _ => s.push(c),
                        }
                    }
                    format!("[{}] {s}", batch.to)
                }
            })
            .collect();
        if self.behaviour == Behaviour::ShortReply {
            out.pop();
        }
        Ok(out)
    }
}
