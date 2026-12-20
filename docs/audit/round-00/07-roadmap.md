# Round 00 · 07 — Round-by-round roadmap

Baseline: `beta` at `9c6467fa2` (same tree as `main` `c7a6051a0`, v0.21.0), 2026-12-15.
Every item below is **Planned** unless it names a PR. Status words follow the plan:
Planned / In Development / In Review / Verified / Merged / Released / Blocked.
Debt ids (P1, E2 …) refer to [03-tech-debt.md](03-tech-debt.md).

Order of work agreed in the plan: Round 00 → printing (03, 04, 05) with the core
dependencies they need → the rest. Branding (Round 01) runs alongside and never blocks
printing or core work.

## Decisions

On 2026-12-15 the owner handed the technical choices below to the development lead. They are
decided as follows and each gets a short ADR in `docs/adr/` when its first PR is opened. Merging
any PR, any release and any change to update channels still wait for the owner (B2).

| # | Decided |
|---|---|
| A1 | Move to upstream's craft-libs hayro (one craft-libs rev, with D7), only after a render-diff run on the test corpus shows no regressions; until then the vendored copy stays. |
| A2 | `model` becomes the one object model; lopdf and the second parser are retired crate by crate, each step its own PR. |
| A3 | Keep `lp`/`lpstat`/`lpoptions` through craft-print; no libcups binding. |
| A4 | Extend craft-cms (pure Rust, MIT OR Apache-2.0, already used by app-managed colour) for CMYK output; no lcms2 binding unless craft-cms cannot do it, which would come back as a new ADR. |
| B1 | The product is renamed **Panopage** (2026-12-15). "Pagewise" is already used by several other products (an AI product, a company at pagewise.com, and the similar-sounding PageWyze app), so users could not tell them apart and a trademark would be hard to hold. A search of app stores, GitHub and the web on 2026-12-15 found no product named Panopage; nearby names (Panoply, Panopto) are in other categories. Round 01 changes the user-facing name and the rights-holder text (Panorama Scholarly Group) and keeps every identity key in `packaging/products.toml` unchanged, so existing installs upgrade in place. Domain and trademark checks, and registering the mark, are the owner's. |
| B3 | PSG keeps its own tag format so the updater is untouched; upstream tags are never pushed to the PSG repository (fetch them under a separate ref namespace when needed). |

The table below is the analysis these choices came from.

| # | Question | Kind | Options | Recommendation | Blocks |
|---|---|---|---|---|---|
| A1 | How to take upstream's patched hayro | ADR | (a) keep the vendored copy and port fixes by hand; (b) move to upstream's craft-libs rev that now carries hayro (`9888a585`), dropping `vendor/hayro*` | (b), in one PR with D7, after a render-diff run on the test corpus | Round 02 parser work, E2, part of E4 |
| A2 | One PDF object model | ADR | (a) keep cos + hayro-syntax + lopdf; (b) make `model` the one model and retire lopdf step by step | (b), crate by crate, never as one PR | E1, E3 |
| A3 | Print transport on Linux/macOS | ADR | (a) keep `lp`/`lpstat` via craft-print; (b) call libcups directly | (a) for now: (b) adds a C dependency and a licence review; revisit if job status (P4) needs it | P4, P12 |
| A4 | Colour engine for ICC/CMYK print | ADR + dependency review | (a) extend `pdfcraft-print` colour with an existing pure-Rust CMM; (b) lcms2 binding | Decide in Round 05 after a licence and maintenance review | P14, Round 05 |
| B1 | Formal rename to Panopage and rights holder text | Owner | — | Separate Round 01 PRs; identity keys in `packaging/products.toml` stay unchanged | Round 01 |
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
| 02-f | Make `mcp` refuse to start without both automation roots, as AGENTS.md rule 18 requires. This breaks MCP client configs that pass no roots, so it ships with a clear error naming both flags, a `docs/mcp.md` change and a release note, and is offered upstream too | D10 |
| 02-b | Fix the `webpki-root-certs` reason in `deny.toml` | D4 |
| 02-c | Refresh the layer table names | H2 |
| 02-d | craft-libs to one rev (with A1) | D7, E2 |
| 02-e | Docs whose numbers disagree with the code | H1 |

## Round 03 — Printing core (P0)

| PR | Content | Debt | Status |
|---|---|---|---|
| 03-a | Driver papers and default paper from the CUPS queue's PPD; jobs name the PPD keyword; reject non-finite page sizes (port of upstream storytold/pdfcraft) | P3 | Merged: #95 |
| 03-b | Paper catalogue: A7–A10, ISO B0–B10, JIS B4/B5 (kept apart from ISO B5), C5/C6/DL envelopes, photo sizes; a unit type (pt/mm/in) | P9 | Merged: #97. In Review: this PR (`print::Unit` and `parse_length`; `doc_print` offset and margins take lengths with units) |
| 03-c | Real printable area: read the imageable area (PPD `*ImageableArea`, Windows device caps) and use it in place of the fixed 18 pt margin; warn when Actual size clips | P1, P2 | Merged: #99, #100, #101 (Windows device caps not yet) |
| 03-d | `lp` timeout and wiring the existing cancel; a job object with states (queued, sending, sent, failed, cancelled) | P4, P5, P6 | Merged: #103 (`lp` limit and Cancel), #104 (job states, `print_job_status` / `print_job_cancel`), #108 (5-minute limit on a job waiting for the printer's driver; Windows, not tried on a real printer), #111 (reading a submitted job back from the CUPS queue in `print_job_status`). Not yet: reading the Windows queue back (winsafe 0.0.29 doesn't wrap EnumJobs or GetJob, and winprint returns no job id, so it needs unsafe code, a new dependency or a PowerShell call matched by title, each tried on a real Windows printer; held for a decision rather than done untested); the Print Center showing the queue's state (UI-07) |
| 03-e | Build the print-ready PDF off the GUI thread; cap print-as-image memory | P7, P8 | Merged: #112 (print as image built one page at a time, with a 1 GB limit, P8); #113 (a print sent to a printer is built on its job's thread, and Cancel stops the build, P7). Not yet: Save as PDF from the print dialog still builds in the window |
| 03-f | Margins, offsets and bleed in `Settings` | P10 | Margins: merged in #99–#101 (the printer's own unprintable edges). Merged (#115: an image shift, `Settings::offset`, through `doc_print`). Not yet: the image shift in the Print dialog (UI-07). Bleed moves to Round 05 with the port of upstream #7158 (marks and bleeds), so the two don't become separate implementations of one job |
| 03-g | Windows: one paper and orientation per sheet, or say so in the docs | P11 | Docs: the craft-print README says so (one ticket per job: one paper and orientation; sheets of the other orientation are turned; exact size refuses mixed sizes). Not yet: splitting a mixed-size job into one job per paper, which needs a Windows printer to test on |
| 03-h | Printer status; `doc_print` binding values; run vendored craft-print tests in CI (CI change in its own PR) | P12, P15, P16 | Merged (#114: `doc_print` refuses an unknown binding and prints labels with the Print dialog's cut, P15). Merged (#116: printer status on CUPS through `printers` and `print_job_status`, P12; Windows and the Print dialog not yet). In Review: this PR (`cargo xtask vendored-tests` runs the vendored craft-print's tests in `xtask ci` and on the gate's Windows leg, P16) |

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
