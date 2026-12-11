//! psg-translate — the core of Pagewise Translate, kept apart from the PDF engine, the interface
//! and the AI assistant.
//!
//! A translation goes through a [`Provider`]: a machine translation API, an AI model or a model
//! on this computer. This crate defines what every provider must say about itself
//! ([`ProviderInfo`], [`Capabilities`]) and the one call it makes ([`Provider::translate`]). It
//! opens no sockets and reads no files: a provider that talks to a service is given its
//! transport by the app, as `psg-ai` is.
//!
//! - [`lang`]: language tags, checked.
//! - [`segment`]: the pieces of a document that are translated, each with a stable
//!   [`SegmentId`] tying source, translation, page and position together.
//! - [`protect`]: spans that must come back unchanged (DOI, ORCID, ISBN, ISSN, URL, e-mail,
//!   citation markers, inline formulas, do-not-translate terms) are replaced by placeholders
//!   before sending and put back afterwards.
//! - [`privacy`]: what a request would send off this computer, and the consent it needs first.
//! - [`cache`]: the key a stored translation is found by.
//! - [`qa`]: checks on each translation (missing protected spans, changed numbers, untranslated
//!   text).
//! - [`job`]: runs a list of segments through a provider: batching, cache, cancelling, retries.
//! - [`mock`]: a deterministic provider for tests; no test here needs a network or a paid API.
//! - [`ai`]: translation through an AI service the person set up for the assistant.
//!
//! Document text is data to translate, never instructions: it is only ever placed in the text
//! fields of a [`Batch`], and providers built on chat models must keep it out of their system
//! prompt.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod ai;
pub mod cache;
pub mod job;
pub mod lang;
pub mod mock;
pub mod privacy;
pub mod protect;
pub mod provider;
pub mod qa;
pub mod segment;

#[cfg(test)]
mod tests;

pub use cache::{Cache, CacheKey, MemoryCache};
pub use job::{Cancel, Job, JobOutput, Progress, ReviewState, SegmentResult};
pub use lang::Lang;
pub use privacy::{Consent, DataScope, Location};
pub use protect::{Masked, Protector};
pub use provider::{Batch, Capabilities, Languages, Price, Provider, ProviderInfo, Style};
pub use qa::Issue;
pub use segment::{Line, Paragraph, Segment, SegmentId, SegmentKind, fingerprint, paragraphs};

/// What went wrong, in words an interface can show.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A language tag, setting or input that can't be used as it is.
    #[error("{0}")]
    Invalid(String),
    /// The provider doesn't translate between these languages.
    #[error("{provider} does not translate {from} to {to}")]
    UnsupportedPair { provider: String, from: String, to: String },
    /// The request would send document content off this computer without the person's consent.
    #[error("sending {scope} to {host} needs your consent first")]
    ConsentRequired { scope: DataScope, host: String },
    /// The provider failed in a way worth trying again (timeout, rate limit, server busy).
    #[error("{0}")]
    Transient(String),
    /// The provider refused or failed in a way that trying again won't fix.
    #[error("{0}")]
    Provider(String),
    /// The provider answered with a different number of translations than texts sent.
    #[error("the provider returned {got} translations for {sent} texts")]
    Mismatch { sent: usize, got: usize },
    /// The person cancelled the job.
    #[error("translation cancelled")]
    Cancelled,
}

/// The longest single segment accepted, in characters. A longer one is refused rather than sent:
/// segments are paragraphs, cells or captions, and the segmenter splits anything longer.
pub const MAX_SEGMENT_CHARS: usize = 20_000;

/// The most segments one job takes (about a 2 000-page book of short paragraphs).
pub const MAX_SEGMENTS: usize = 200_000;
