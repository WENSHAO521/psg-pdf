# Round 00 · 03 Technical debt list

Part of the [Round 00 baseline](README.md). Each item names where it is in the code, why it
matters and which round takes it. Severity: **S1** risks lost work, wrong output or a security
problem; **S2** blocks planned features; **S3** maintenance cost.

## Printing

| # | Debt | Where | Sev | Round |
|---|---|---|---|---|
| P1 | No real printable area: Fit, Multiple and Booklet assume an 18 pt margin on every printer | `crates/print/src/sheets.rs:125` | S1 | 03 |
| P2 | Actual size (100%) clips oversize pages with no warning | `sheets.rs:216-238`; preview shows only the scale | S1 | 03 |
| P3 | No driver paper list, default paper or imageable area on macOS and Linux | `crates/print/src/spool.rs:517` returns an empty list. Upstream PdfCraft has since added PPD paper reading (port candidate) | S2 | 03 |
| P4 | No job object or job status; the GUI shows "sent" or an error | `ui-egui/src/workflows/print_ui.rs:565` | S2 | 03 |
| P5 | Cancel exists in craft-print but nothing calls it; progress card not cancellable | `vendor/craft-print/src/lib.rs:744-818` | S2 | 03 |
| P6 | `lp` has no timeout; the Windows document load has none either (per `docs/windows-printing.md`) | `vendor/craft-print/src/lib.rs:826-871` | S1 | 03 |
| P7 | The print-ready PDF, including print-as-image rasters, is built on the GUI thread | `print_ui.rs:646` | S1 | 03 |
| P8 | Print as image keeps every page's PNG in memory with no total cap | `engine/src/print_raster.rs:40` | S1 | 03 |
| P9 | Paper catalogue lacks A7–A10, ISO B, JIS B, envelopes, photo sizes (fixed in #97); the crate has no unit type (in review: `print::Unit`) | `print/src/settings.rs:236-260` | S2 | 03 |
| P10 | No margins, offsets or bleed in `Settings` | `settings.rs:166` | S2 | 03 |
| P11 | Windows prints one paper per job and takes orientation from the first sheet (the crate README now says so; see 03-g) | `vendor/craft-print/src/windows.rs:247` | S2 | 03 |
| P12 | Printer status (stopped, offline) is not read | `vendor/craft-print/src/lib.rs:122-141` | S3 | 03 |
| P13 | The preview is not a render of the print-ready PDF, so Comments & Forms and print-as-image don't show in it | `ui-egui/.../print_ui/body.rs:651-750` | S2 | 04 |
| P14 | App-managed colour is reachable only from automation and refuses CMYK profiles | `print_ui/draft.rs:511`; `print/src/colour.rs:32` | S2 | 04/05 |
| P15 | `doc_print` turns any binding other than "right" into left without saying so, and has no label layout | `automation/src/printing.rs:293` | S3 | 03 |
| P16 | The vendored craft-print's own tests are not run by the workspace test command (in review: `cargo xtask vendored-tests`, in `xtask ci` and the Windows leg) | `vendor/` is excluded from the workspace | S3 | 03 |
| P17 | No named print presets | `print_ui/setups.rs` | S2 | 04 |

## Engine and parsing

| # | Debt | Where | Sev | Round |
|---|---|---|---|---|
| E1 | Three parsers (cos, hayro-syntax, lopdf) each need the same hardening | see [architecture audit §3.1](01-architecture-audit.md#31-three-pdf-parsers-and-two-page-rasterizers) | S2 | 02 (ADR) |
| E2 | Vendored hayro is three minor versions behind with about 160 patches | `vendor/README.md` | S2 | 02/07 (ADR) |
| E3 | `model` crate is 515 lines; the planned replacement of hayro/lopdf has barely started | `crates/model` | S2 | 02 |
| E4 | Overprint ignored by the renderer | hayro-interpret `interpret/state.rs:321-408` | S2 | 05/07 |
| E5 | Fonts are never subset when written | `crates/fonts/src/embedding.rs:122` | S2 | 07 |
| E6 | `usecmap` to an embedded CMap unsupported | hayro-interpret `font/cid.rs:807` | S3 | 07 |
| E7 | Small text bug: a `Why` note contains a run of about 18 spaces (missing line continuation) | `crates/fonts/src/fallback.rs:115` | S3 | 07 |

## Security and dependencies

| # | Debt | Where | Sev | Round |
|---|---|---|---|---|
| D1 | `rsa` 0.10.0-rc.18 carries RUSTSEC-2023-0071; 0.10.0 is out | `Cargo.lock`, used by `pdfcraft-sign` (verification only) | S1 | 02 (own PR) |
| D2 | `tokio` 1.53.1 carries RUSTSEC-2026-0386 (unsound); fixed in 1.53.3 | `Cargo.lock`, through `wasm-bindgen-futures` | S1 | 02 (own PR) |
| D3 | `deny.toml` ignores chrono's advisory though chrono is no longer in the lock | `deny.toml` | S3 | 02 |
| D4 | `deny.toml` reason for the `webpki-root-certs` licence exception names reqwest; the crate actually comes from `ureq` → `rustls-platform-verifier` and may ship in the binary | `deny.toml` | S2 | 12 |
| D5 | `NOTICE` lists only hayro and hayro-interpret as vendored; lopdf, vello, the other hayro crates, craft-update and craft-print are missing | `NOTICE` | S2 | 12 |
| D6 | `multiple-versions = "allow"` hides 52 duplicated crates (61 extra versions) | `deny.toml`, `Cargo.lock` | S3 | 02 |
| D7 | Five craft-libs revisions plus a vendored sixth | `Cargo.toml` | S2 | 02 |
| D8 | OCR models are hash-checked when fetched but not when the desktop app loads them | `crates/ocr/src/ocrs.rs:140` | S1 | 08 |
| D9 | Timestamps and LTV are library-only; no TSA client | `crates/sign/src/timestamp.rs:94` | S2 | 12 |
| D10 | `pdfcraft-cli mcp` starts without `--automation-read-root`/`--automation-write-root` and then has no file confinement, against AGENTS.md rule 18 (MUST). The code, `docs/mcp.md` ("Without either flag nothing changes") and the test `no_flags_means_no_confinement` all pin today's behaviour, and upstream main (e56494bf) is the same, so this is a rule-versus-design mismatch rather than a slip | `apps/pdfcraft-cli/src/run.rs:164`, `crates/automation/src/file_access.rs:70`, `apps/pdfcraft-cli/tests/it/automation_roots.rs:106` | S1 | 02-f |

## Text, CJK and publishing

| # | Debt | Where | Sev | Round |
|---|---|---|---|---|
| C1 | CJK, Cyrillic and Greek refused in watermark, header/footer and Bates | `crates/fonts/src/shaped_text.rs:380` | S2 | 07 |
| C2 | CJK refused in create-from-text and signature labels | `crates/create/src/text_font.rs`; `automation/src/tools.rs:1092` | S2 | 07/12 |
| C3 | Installed CJK fonts are used on screen but not in export or print, so the printout can differ from the screen | `crates/render/src/system_font.rs` | S2 | 03/07 (asset policy decides) |

## Documentation and repository hygiene

| # | Debt | Where | Sev | Round |
|---|---|---|---|---|
| H1 | Stale numbers in `ROADMAP.md`, `docs/gaps.md`, `docs/architecture.md`, `docs/pagewise-roadmap.md` (see [architecture audit §3.6](01-architecture-audit.md#36-documents-that-disagree-with-the-code)) | docs | S3 | 00 follow-up |
| H2 | Stale crate names in the layer table | `xtask/src/layers.rs` | S3 | 02 |
| H3 | 77 remote branches, most of them merged work | origin | S3 | owner |
| H4 | `xfa` has 51 tests for 23,700 lines | `crates/xfa` | S3 | 07 |
| H5 | `pdfcraft-ocr-worker` has no tests | `apps/pdfcraft-ocr-worker` | S3 | 08 |
