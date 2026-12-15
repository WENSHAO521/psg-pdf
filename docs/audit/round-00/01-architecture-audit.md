# Round 00 · 01 Architecture audit

Part of the [Round 00 baseline](README.md). Checked against the source on 2026-12-15:
main `c7a6051a0` (v0.21.0), beta `9c6467fa2`. Every statement below was checked in the code or
the manifests; where it was not, it says so.

## 1. Branches, pull requests and issues

| Item | State on 2026-12-15 |
|---|---|
| main | `c7a6051a0`, release v0.21.0 (#93), 2026-12-12 |
| beta | `9c6467fa2`, main plus one merge-back commit (#94). No file differs between the two. |
| Open pull requests | One: #64, a draft docs PR from 2026-12-11. `docs/pagewise-roadmap.md` already calls it superseded. |
| Open issues | None. |
| Remote branches | 77, most of them finished `claude/project-thread-*` branches. Deleting them is the owner's call. |
| Release flow | PRs go into `beta`; a push to `beta` can publish a beta build; `main` changes only when `beta` is merged for a release (`AGENTS.md`, "PSG release flow"). |

## 2. Workspace shape

- One Cargo workspace, edition 2024, `rust-version = 1.95`, version 0.21.0 for every crate.
- 40 crates under `crates/`, 4 apps under `apps/` (`psg-pdf`, `pdfcraft-cli`, `pdfcraft-web`,
  `pdfcraft-ocr-worker`), `xtask`, and 15 vendored crates under `vendor/` (excluded from the
  workspace, wired in through `[patch.crates-io]` or path dependencies).
- About 830,000 lines of Rust: 180k in `ui-egui` alone, 44k in `engine`, 40k in `render`, 39k in
  `edit`, 34k in `automation`. Vendored code adds about 260k, of which winit is 60k.
- `unsafe_code = "forbid"` for the whole workspace; each crate denies `unwrap`, `expect`, `panic`,
  `todo` and `unimplemented` outside tests.

### Layers

The layering rules live in `xtask/src/layers.rs` and run as `cargo xtask layers`. A
re-implementation of those rules over every normal, build and dev edge found **no violation and no
cycle** (138 internal edges, 74 after transitive reduction).

| Layer | Crates |
|---|---|
| L0 | crypt, filters, geom, prc, psg-brand, psg-i18n |
| L1 | cos |
| L2 | content, fonts, model |
| L3 | annot, forms, js, prc-render, render, xfa |
| L4 | a11y, audit, compare, create, edit, export, measure, ocr, optimize, organize, preflight, print, redact, sign, xfdf, psg-ai, psg-translate |
| L6 | engine |
| L7 | automation, platform, ui-egui, psg-desktop-ui |
| Test support | oracle, testkit |
| Apps | psg-pdf, pdfcraft-cli, pdfcraft-web, pdfcraft-ocr-worker, xtask |

```mermaid
graph BT
  cos-->crypt; cos-->filters
  content-->cos; fonts-->cos; model-->cos
  annot-->fonts; annot-->model; forms-->content; forms-->fonts
  render-->fonts; xfa-->fonts; prc_render-->prc
  edit-->annot; edit-->content; redact-->edit; redact-->forms
  print-->content; print-->model; sign-->annot; sign-->content
  preflight-->content; preflight-->model; ocr-->fonts
  psg_translate-->psg_ai
  engine-->print; engine-->render; engine-->edit; engine-->redact; engine-->sign; engine-->ocr; engine-->preflight; engine-->export
  automation-->engine; automation-->psg_translate; automation-->platform
  ui_egui-->engine; ui_egui-->psg_ai; ui_egui-->psg_desktop_ui; ui_egui-->platform
  psg_desktop_ui-->psg_brand; psg_desktop_ui-->psg_i18n; psg_desktop_ui-->fonts
  cli-->automation; psg_pdf-->ui_egui; web-->ui_egui
```

(Abridged; every L4 crate also feeds `engine`.)

### Responsibility boundaries that hold

- The engine (`crates/engine`) owns documents, history and saving. The GUI and the automation
  interface both call it; there is no second document model in the UI.
- Printing geometry has one owner: `pdfcraft-print::layout` and `impose`. Save-as-PDF, the print
  dialog, `doc_print` and the system spooler all go through `Session::print_pdf`
  (`crates/engine/src/session/files.rs:180`).
- Every user-facing feature is meant to have an automation tool; the tool table has **212 tools**
  (`crates/automation/src/tools.rs:134`) and MCP lists all of them.

## 3. Problems found

### 3.1 Three PDF parsers and two page rasterizers

| Role | Crate | Notes |
|---|---|---|
| Our object model, parsing, saving | `crates/cos`, `crates/model` | Lazy, tolerant, copy-on-write; incremental saves |
| Renderer's parser | vendored `hayro-syntax` 0.7.2 | Also a normal dependency of `pdfcraft-content` (inline-image boundaries) |
| Inspector and demo builder | vendored `lopdf` 0.45 | Used by `pdfcraft-render`'s `inspect` module and `xtask demo-pdf` |
| Page rasterizer | vendored `hayro` + `vello_cpu` 0.0.8 | CPU only |
| UI rasterizer | `vello_cpu` 0.2.0 through epaint 0.37 | A second copy of the same library family |

Every hardening fix (cycle guards, allocation caps) is needed in up to three parsers, and the
vendor table shows parallel patches in `hayro-syntax` and `lopdf`. The documented plan is to
retire hayro and lopdf in favour of `model`, but `model` is 515 lines today. This is the largest
structural debt in the tree and it belongs to Round 02/07; it needs an ADR before any work starts.

### 3.2 The vendored renderer has drifted far from upstream

hayro-interpret carries about 91 numbered patches (numbering reaches 104), hayro about 27 and
hayro-syntax about 46 (`vendor/README.md`). Upstream hayro is at 0.10.0 while the vendored family
is 0.7.x. Each upstream release makes a rebase more expensive.

### 3.3 Five craft-libs revisions

The workspace pins craft-libs at `787a7a0f` (UI, menu, keymap, i18n, docpath), `60ede999`
(craft-cms), `b8eaa8e2` (word model and docx), `fd5e2fef` (web host) and a vendored snapshot of
`1b34eba4` (craft-update). Upstream PdfCraft has moved to one rev, `9888a585`. `AGENTS.md` rule 10
asks for one rev. Moving the rev is its own PR and also unblocks upstream UI features
(tab groups, split panes, rulers, dock) listed in `docs/upstream-integration.md`.

### 3.4 Print stack

Covered in detail in the [feature matrix](02-feature-matrix.md#l-printing) and the
[tech-debt list](03-tech-debt.md#printing). In short: the geometry is sound and well tested, but
there is no job object or job status, no printer-capability model off Windows, a fixed 18 pt
"unprintable margin" instead of the real printable area, no cancel path wired to the UI, and the
print-ready PDF (including print-as-image rasterising) is built on the GUI thread.

### 3.5 Stale entries in the layer table

`xtask/src/layers.rs` still lists crates that don't exist (arlington, color, ops, text, ml,
security, prepress, search, media, ai, viewport, tools, ui-common). Harmless, but it misleads
readers about the architecture.

### 3.6 Documents that disagree with the code

These docs are history, not facts about today's code (plan rule 13):

| Document | Claim | Code |
|---|---|---|
| `ROADMAP.md` | 423 shipped + 75 partial of 808 features | `parity/acrobat-features.toml`: 481 shipped, 124 partial, 234 planned, 23 n/a of 862 |
| `ROADMAP.md`, `docs/gaps.md` gap 23 | AI features ≈ 0%, provider interface missing | `psg-ai` has 18 remote presets plus Ollama and LM Studio; parity marks four AI features shipped |
| `docs/architecture.md:91` and others | 141 (or 123) automation tools | 212 |
| `docs/gaps.md` gap 2 | 26 / 15 / 3 / 17 hayro patches | about 91 / 27 / 17 / 46 |
| `docs/gaps.md` gap 7 | no pluggable OCR engines, no OCR in the browser | Tesseract CLI engine (12 languages) and ROVER merge exist; `ocr.ocr-web` shipped |
| `docs/pagewise-roadmap.md` PW-28 | OCR model downloads verified by SHA-256 | The fetch step verifies; the desktop runtime load (`Ocr::load`) does not |
| `docs/pagewise-roadmap.md` | translation core "in #80" | merged; `translate_pages` exists |
| `crates/print/README.md` | per-page paper and orientation on Windows | Windows takes one paper per job and the orientation of the first sheet (`vendor/craft-print/src/windows.rs:247`) |
| `docs/upstream-integration.md` | PSG production is v0.20.3 `78844391` | v0.21.0 `c7a6051a0` |
| `NOTICE` | hayro and lopdf "via crates.io" | both are vendored path patches; the vendored list omits seven crates |

Round 00 does not rewrite these documents; the roadmap lists the corrections as their own small PR.

## 4. What this audit did not check

- Runtime behaviour on real printers, macOS or Windows. This container is Linux without printers.
- The winprint git dependency's internals (completion timeout, DPI handling), which are not in this
  repository.
- Whether the vendored `unimplemented!` sites in hayro-interpret and vello can be reached (each page
  render runs under `catch_unwind`, so a hit fails one page, not the app).
