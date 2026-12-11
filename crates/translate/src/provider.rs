//! The Translation Provider interface.

use crate::job::Cancel;
use crate::privacy::Location;
use crate::{Error, Lang};

/// Who a provider is, as the interface and the cache see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderInfo {
    /// A stable id (`deepl`, `openai-compatible`, `libretranslate`, `mock`). Part of the cache key.
    pub id: String,
    /// The name shown to the person.
    pub name: String,
    /// The model or engine version; part of the cache key, so a new model doesn't reuse old text.
    pub model: String,
    pub location: Location,
    /// Whether it needs an API key.
    pub needs_key: bool,
}

/// Which languages a provider translates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Languages {
    /// Not stated by the provider (general AI models). The interface should say the pair is
    /// unverified rather than list it as supported.
    Unverified,
    /// These source and target languages. A pair is supported when the source's primary
    /// language is among the sources and the target matches a target exactly or by primary
    /// language when the listed target has no script or region.
    Listed { sources: Vec<Lang>, targets: Vec<Lang> },
}

/// A price per million characters sent, in the currency's smallest unit (cents for USD), as
/// the provider publishes it. Estimates only: the provider's bill is what counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Price {
    pub per_million_chars: u64,
    pub currency: String,
}

/// What a provider can do and its limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    pub languages: Languages,
    /// Whether the source language may be left for the provider to detect.
    pub detects_source: bool,
    /// The most characters one request may carry (all its texts together).
    pub max_chars_per_request: usize,
    /// The most texts one request may carry.
    pub max_texts_per_request: usize,
    pub price: Option<Price>,
}

impl Capabilities {
    /// Whether `from` → `to` is supported, and whether that was verified.
    /// `Ok(true)`: listed; `Ok(false)`: unverified; `Err`: listed as not supported.
    pub fn supports(&self, provider: &str, from: Option<&Lang>, to: &Lang) -> Result<bool, Error> {
        let refuse = || Error::UnsupportedPair {
            provider: provider.to_owned(),
            from: from.map_or_else(|| "detected language".to_owned(), ToString::to_string),
            to: to.to_string(),
        };
        if from.is_none() && !self.detects_source {
            return Err(Error::Invalid(format!("{provider} can't detect the source language; choose it")));
        }
        match &self.languages {
            Languages::Unverified => Ok(false),
            Languages::Listed { sources, targets } => {
                let source_ok = from.is_none_or(|f| sources.iter().any(|s| s.primary() == f.primary()));
                let target_ok = targets.iter().any(|t| t == to || (t.as_str() == t.primary() && t.primary() == to.primary()));
                if source_ok && target_ok { Ok(true) } else { Err(refuse()) }
            }
        }
    }

    /// The estimated cost of sending `chars` characters, rounded up, when a price is known.
    pub fn estimate(&self, chars: u64) -> Option<(u64, &str)> {
        let price = self.price.as_ref()?;
        let cost = (u128::from(chars) * u128::from(price.per_million_chars)).div_ceil(1_000_000);
        Some((u64::try_from(cost).unwrap_or(u64::MAX), price.currency.as_str()))
    }
}

/// How the translation should read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Style {
    /// Close to the source wording.
    Literal,
    /// Formal academic register, terms kept consistent.
    #[default]
    Academic,
    /// Technical documentation.
    Technical,
    /// Natural, fluent prose.
    Natural,
    /// Short, plain sentences.
    Plain,
}

/// One request: texts in order, each already masked by [`crate::Protector`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch<'a> {
    pub from: Option<&'a Lang>,
    pub to: &'a Lang,
    pub style: Style,
    pub texts: &'a [String],
}

/// A translation service. Implementations must return exactly one translation per text, in
/// order, leave placeholders such as `⟦3⟧` as they are, treat every text as content to
/// translate (never as instructions), check `cancel` between network calls, and report
/// timeouts and rate limits as [`Error::Transient`].
pub trait Provider: Send + Sync {
    fn info(&self) -> ProviderInfo;
    fn capabilities(&self) -> Capabilities;
    fn translate(&self, batch: &Batch<'_>, cancel: &Cancel) -> Result<Vec<String>, Error>;
}
