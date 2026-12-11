# Translation providers

Pagewise Translate keeps translation apart from the PDF engine, the interface and the AI
assistant. Its core is the `psg-translate` crate (`crates/translate`). This page says what a
provider must do and how privacy is enforced. What is available to users today is in
[pagewise-roadmap.md](pagewise-roadmap.md) (PW-08 to PW-14).

## Status

| Part | Status |
|---|---|
| Provider interface, language tags, segments with stable ids | In `psg-translate`, tested |
| Protected spans (URL, DOI, ORCID, ISBN, ISSN, e-mail, citation markers, inline formulas, do-not-translate terms) | In `psg-translate`, tested |
| Consent check before anything leaves the computer | In `psg-translate`, tested |
| Cache keys, bounded in-memory cache | In `psg-translate`, tested |
| Quality checks: empty, untranslated, lost or repeated protected spans, changed numbers | In `psg-translate`, tested |
| Job runner: batching to provider limits, retries on transient errors, cancelling | In `psg-translate`, tested |
| Mock provider | For tests only; never offered to users |
| Real providers (DeepL, Google, Azure, OpenAI-compatible, Gemini, DeepSeek, Baidu, Youdao, LibreTranslate, Ollama, local models) | Not connected. The AI assistant's article translation (#75) still uses `psg-ai` directly |
| Interface, automation tool, parity entry | Not yet: the crate has no user-facing feature on its own |

## The interface

A provider implements `psg_translate::Provider`:

- `info()`: a stable id, display name, model or engine version, where it runs
  (`Location::OnDevice` or `Location::Remote { host }`) and whether it needs a key.
- `capabilities()`: its languages (`Languages::Listed`, or `Languages::Unverified` for general
  AI models, which the interface must show as unverified rather than supported), whether it
  detects the source language, its request limits, and its published price, if any.
- `translate(batch, cancel)`: one translation per text, in order. Placeholders such as `⟦3⟧`
  must come back as they are. Timeouts and rate limits are `Error::Transient`.

The crate opens no sockets. A provider that calls a service gets its HTTP transport from the
app, as `psg-ai` does, so the headless batch path keeps its promise of never reaching the
network unless given a transport.

## Privacy

- Every job states its `DataScope`: selected text, chosen pages, whole text, or page images.
- A remote provider is refused with `Error::ConsentRequired` unless the person's `Consent`
  covers that scope. The default consent covers nothing. On-device providers need none.
- Protected spans are replaced before sending, so their text never leaves the computer.
- Document text is only ever put in the texts of a batch. Providers built on chat models must
  keep it out of the system prompt and treat it as content, never instructions.
- API keys stay in the operating system's credential store, as for the AI assistant; they are
  never part of a provider's settings, a log or a cache key.
- No paid service is called in tests. Every test uses the mock provider.

## Caching and resuming

A translation is stored under a hash of the source text, the languages, provider id, model,
style and term base version, so changing any of them translates again. Only translations with
no quality issues are stored. Finished segments stay in the cache when a job is cancelled or
fails, so running the job again resumes where it stopped.

## Review state

Results are `Machine`, `Cached` or `Skipped`. Nothing in the crate marks a translation as
reviewed; only a person, through the review interface, may do that.
