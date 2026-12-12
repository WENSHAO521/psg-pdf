//! Stored translations, found by everything that shaped them.

use std::collections::{HashMap, VecDeque};

use sha2::{Digest, Sha256};

use crate::{Lang, Style};

/// The key of one stored translation: a hash of the source text, the languages, the provider and
/// model, the style and the term base version. Change any of them and the old translation is not
/// reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheKey(pub [u8; 32]);

impl CacheKey {
    pub fn new(source: &str, from: Option<&Lang>, to: &Lang, provider: &str, model: &str, style: Style, terms_version: &str) -> Self {
        let style = format!("{style:?}");
        let from = from.map_or("", Lang::as_str);
        let mut h = Sha256::new();
        for field in [source, from, to.as_str(), provider, model, style.as_str(), terms_version] {
            h.update((field.len() as u64).to_be_bytes());
            h.update(field.as_bytes());
        }
        Self(h.finalize().into())
    }
}

/// Where translations are kept between runs. The app may keep them on disk; this crate only
/// defines the interface and an in-memory store.
pub trait Cache {
    fn get(&self, key: &CacheKey) -> Option<String>;
    fn put(&mut self, key: CacheKey, translation: String);
}

/// An in-memory cache holding at most `capacity` entries; the oldest entry goes first.
#[derive(Debug, Default)]
pub struct MemoryCache {
    capacity: usize,
    map: HashMap<CacheKey, String>,
    order: VecDeque<CacheKey>,
}

impl MemoryCache {
    pub fn new(capacity: usize) -> Self {
        Self { capacity, map: HashMap::new(), order: VecDeque::new() }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

impl Cache for MemoryCache {
    fn get(&self, key: &CacheKey) -> Option<String> {
        self.map.get(key).cloned()
    }

    fn put(&mut self, key: CacheKey, translation: String) {
        if self.capacity == 0 {
            return;
        }
        if self.map.insert(key, translation).is_none() {
            self.order.push_back(key);
        }
        while self.map.len() > self.capacity {
            match self.order.pop_front() {
                Some(old) => {
                    self.map.remove(&old);
                }
                None => break,
            }
        }
    }
}
