# Round 00 · 07 — Round-by-round roadmap

Baseline: `beta` at `9c6467fa2` (same tree as `main` `c7a6051a0`, v0.21.0), 2026-12-15.
Every item below is **Planned** unless it names a PR. Status words follow the plan:
Planned / In Development / In Review / Verified / Merged / Released / Blocked.
Debt ids (P1, E2 …) refer to [03-tech-debt.md](03-tech-debt.md).

Order of work agreed in the plan: Round 00 → printing (03, 04, 05) with the core
dependencies they need → the rest. Branding (Round 01) runs alongside and never blocks
printing or core work.

## Decisions that need the owner

These stop work only on the items that depend on them. Everything else goes ahead.

| # | Decision | Kind | Options | Recommendation | Blocks |
|---|---|---|---|---|---|
| A1 | How to take upstream's patched hayro | ADR | (a) keep the vendored copy and port fixes by hand; (b) move to upstream's craft-libs rev that now carries hayro (`9888a585`), dropping `vendor/hayro*` | (b), in one PR with D7, after a render-diff run on the test corpus | Round 02 parser work, E2, part of E4 |
| A2 | One PDF object model | ADR | (a) keep cos + hayro-syntax + lopdf; (b) make `model` the one model and retire lopdf step by step | (b), crate by crate, never as one PR | E1, E3 |
| A3 | Print transport on Linux/macOS | ADR | (a) keep `lp`/`lpstat` via craft-print; (b) call libcups directly | (a) for now: (b) adds a C dependency and a licence review; revisit if job status (P4) needs it | P4, P12 |
| A4 | Colour engine for ICC/CMYK print | ADR + dependency review | (a) extend `pdfcraft-print` colour with an existing pure-Rust CMM; (b) lcms2 binding | Decide in Round 05 after a licence and maintenance review | P14, Round 05 |
| B1 | Formal rename to Pagewise and rights holder text | Owner | — | Separate Round 01 PRs; identity keys in `packaging/products.toml` stay unchanged | Round 01 |
| B2 | Merging any PR, any release, any change to update channels | Owner | — | — | all |
| B3 | Version tag clash: PSG and upstream both have `v0.21.0` | Owner | rename future PSG tags (for example `psg-v…`) or keep | Ask before the next release | release |

## Round 01 — Brand (parallel, does not block)

- Planned: one inventory PR listing every user-visible "PSG PDF" / "Pagewise" string, with the identity keys that must not change (app id, bundle id, MSI UpgradeCode, install and config folders, update channel, file associations).
- Planned: copyright/NOTICE text to Panorama Scholarly Group while keeping upstream and third-party notices (D5 in the same PR).
- Needs B1 before any rename lands.

## Round 02 — Rust core (only what printing needs first)

| PR | Content | Debt |
|---|---|---|
| 02-a | Bump `rsa` to 0.10.0 and `tokio` to ≥ 1.53.3; drop the dead chrono ignore | D1, D2, D3 |
| 02-b | Fix the `webpki-root-certs` reason in `deny.toml` | D4 |
| 02-c | Refresh the layer table names | H2 |
| 02-d | craft-libs to one rev (with A1) | D7, E2 |
| 02-e | Docs whose numbers disagree with the code | H1 |

## Round 03 — Printing core (P0)

| PR | Content | Debt | Status |
|---|---|---|---|
| 03-a | Driver papers and default paper from the CUPS queue's PPD; jobs name the PPD keyword; reject non-finite page sizes (port of upstream storytold/pdfcraft) | P3 | In Review: #95 |
| 03-b | Paper catalogue: A7–A10, ISO B0–B10, JIS B4/B5 (kept apart from ISO B5), C5/C6/DL envelopes, photo sizes; a unit type (pt/mm/in) | P9 | Planned |
| 03-c | Real printable area: read the imageable area (PPD `*ImageableArea`, Windows device caps) and use it in place of the fixed 18 pt margin; warn when Actual size clips | P1, P2 | Planned |
| 03-d | `lp` timeout and wiring the existing cancel; a job object with states (queued, sending, sent, failed, cancelled) | P4, P5, P6 | Planned |
| 03-e | Build the print-ready PDF off the GUI thread; cap print-as-image memory | P7, P8 | Planned |
| 03-f | Margins, offsets and bleed in `Settings` | P10 | Planned |
| 03-g | Windows: one paper and orientation per sheet, or say so in the docs | P11 | Planned |
| 03-h | Printer status; `doc_print` binding values; run vendored craft-print tests in CI (CI change in its own PR) | P12, P15, P16 | Planned |

Acceptance for Round 03 includes a run on at least one real printer per platform. A virtual
PDF printer or green CI is not counted as a physical print.

## Round 04 — Print Center UI (P0)

- Preview rendered from the print-ready PDF itself (P13).
- Named presets (P17), "print colours as black" (upstream `Raster.black_only`), clearer errors from the 03-d job states.
- App-managed colour in the dialog once A4 is decided (P14).

## Round 05 — Imposition, ICC, prepress

- Printer's marks and bleeds (port of upstream #7158), crop/trim/bleed boxes in the preview.
- ICC output intents and CMYK (A4), overprint preview (E4).
- Preflight for print: fonts embedded, image resolution, colour spaces.

## Rounds 06–14

Kept as in the plan; detailed planning starts once Round 05 is In Review. Known inputs from
this audit: font subsetting and CJK in stamps/watermarks (E5, C1, C2, C3) for 07; OCR model
hash check on load (D8) for 08; TSA client and LTV (D9) for 12; NOTICE (D5) for 12/14;
test gaps (H4, H5).
