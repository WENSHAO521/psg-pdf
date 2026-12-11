# Pagewise roadmap and feature matrix

Pagewise (頁衡 / 页衡) is the Panorama Scholarly Group PDF workspace built on the PdfCraft engine.
This page is the product roadmap: the phases, where each one stands, and what exists today. The
engine's own history stays in [ROADMAP.md](../ROADMAP.md), the per-feature evidence in
[`parity/acrobat-features.toml`](../parity/acrobat-features.toml), and the upstream work in
[upstream-integration.md](upstream-integration.md) (plan) and
[upstream-migration-log.md](upstream-migration-log.md) (per-commit record).

Checked against beta `cbd48c66`, main `78844391` (v0.20.3) and upstream v0.23.2 `1955e563`
(still the latest stable tag) on 2026-12-11.

Status words on this page are strict:

- **shipped**: in beta, works end to end, and the parity entry cites a passing test.
- **partial**: some of it is in beta; the parity notes say what is missing.
- **in PR**: written and tested on a branch, not merged.
- **planned**: not started. A design or mockup does not count as started.

## Phases

| Phase | Priority | Scope | Status |
|---|---|---|---|
| 00 Integrate open pull requests | P0 | Security, rename, icon, Academic clean-up, migration record | Mostly done. Merged: #65 website, #66 advisories, #72 rename, #73 icon. Open drafts: #67–#71, #74–#77 (see [Open pull requests](#open-pull-requests)). #64 is superseded by this change. |
| 01 Core safety and reliability | P0 | Dependencies, parsing safety, saving, crash recovery, signature checks, start-up, installers | Advisories clean on beta (#66). Autosave and crash recovery shipped (parity `core.autosave`, `core.crash-recovery`). Windows OpenGL start-up in #68. Install/upgrade tests run in `build.yaml`. |
| 02 Upstream core features | P0 | v0.23.2 rendering, fonts, editing, forms, pages | In progress: #67, #69, #76, #77 in PR; 7 v0.23.x changes judged not affecting Pagewise ([log](upstream-migration-log.md)). Larger upstream features (tab groups, split panes, rulers, dock) wait on the craft-libs upgrade. |
| 03 Pagewise design system | P0 | Brand palette, workspace, themes, components, spacing | Partial. Tokens and components exist (`psg-brand`, `psg-desktop-ui`, [design-system.md](design-system.md)) but still use the old deep-blue accent. The C 紙面 framework is being implemented in its own thread. |
| 04 Professional editing and reading | P0 | Text editing, font fidelity, CJK, multi-object, rulers, split view, comments, bookmarks, search | Mostly shipped from the engine; rulers, guides and multiple windows planned. |
| 05 OCR and scanning | P1 | Multilingual OCR, scan clean-up, tables, OCR resources, proofreading | Partial (see matrix). |
| 06 Translation engine | P1 | Translation Provider, official APIs, custom APIs, selection and paragraph translation, credentials, local models | Started: #75 (page-by-page article translation over the AI provider). Provider foundation (PW-08) next. |
| 07 Full-document translation and bilingual workspace | P1 | Structure analysis, jobs, cache, term base, translation memory | Planned. |
| 08 Layout-preserving and academic translation | P1 | Original-layout output, formula and citation protection, QA, bilingual PDF | Planned. |
| 09 Conversion centre | P1 | Office in and out, Markdown, HTML, tables, batch | Partial: DOCX, PPTX, HTML, RTF export partial; Office import planned. |
| 10 Research workspace | P1 | Library, full-text index, metadata, references, Zotero, POSI | Planned. |
| 11 Compare and heritage texts | P1 | Version compare, scanned compare, vertical text, collation | Compare partial (text, visual, side-by-side, report shipped); heritage planned. |
| 12 Print colour management | P1 | #74, print colour GUI, ICC, CMYK, separations, soft proof | In PR (#74, engine and automation; GUI not yet). |
| 13 Publishing and preflight | P1 | Preflight, PDF/A, PDF/X, bleed, spot colours, finishing plates, imposition | Booklet printing shipped; PDF/A partial; preflight and PDF/X planned. |
| 14 Security and certificates | P1 | Anonymisation, redaction, signatures, certificates, timestamps | Redaction and sanitise shipped; PAdES B-T/LTV partial; PKCS #11 planned. |
| 15 Automation | P1 | Visual batch flows, queues, folder watch, reports | CLI and MCP shipped; Action Wizard and batch partial; visual flows planned. |
| 16 AI and local models | P2 | Document Q&A, RAG, providers, local models, citations, privacy | Partial: bring-your-own provider (#30) in beta; privacy review in progress. |
| 17 Accessibility and preservation | P2 | PDF/UA, tagging, reading order, read aloud, PDF/A, linearisation | Accessibility checker partial; PDF/UA validation planned. |
| 18 PSG ecosystem | P2 | 全景印務, POSI, shared fonts, ICC, metadata | Planned. |
| 19 Release acceptance | P0 | Full review, tests, cross-platform installs, signing, licences | Runs for every release; stable releases need the owner's go-ahead. |

Phases may run in parallel. None of them skips the security work or the acceptance gates.

## Feature matrix

What exists in beta today, by work area. Counts come from `parity/acrobat-features.toml`
(shipped / partial / planned). PW codes are the internal task codes from the product brief, not
pull request numbers.

| Area | Code | In beta now | Missing or partial | Next |
|---|---|---|---|---|
| Brand and design system | PW-01 | Name, icon, website; tokens and components | Pagewise palette (Ink `#1B1F27`, Paper `#F2EEE5`, Vermilion `#D9432B`) not applied; 12 workspace modes not built | UI framework thread |
| Saving and recovery | PW-02 | Incremental save, autosave, crash recovery, encrypted autosave | File-lock and external-change conflict detection unverified | Audit against brief §23 |
| Core engine and upstream | PW-03 | Core area 46 / 1 / 12 | v0.23.x fixes in #67, #69, #76, #77; craft-libs upgrade not planned yet | Merge drafts, then next upstream batch |
| Text editing and fonts | PW-04 | Edit area 33 / 13 / 17: in-place editing, source fonts kept, CJK, reflow | Vertical and RTL editing partial; regex replace in content planned | #77 |
| Reading and navigation | PW-05 | View area 56 / 16 / 24: tabs, split window, full screen, bookmarks, page labels | Rulers, guides, multiple windows, reading-mode reflow planned | Upstream rulers with craft-libs |
| OCR | PW-06 | OCR area 6 / 11 / 9: ONNX OCR, page ranges, searchable image | More languages, editable-text output, ALTO/hOCR, proofreading view | Phase 05 |
| Scan enhancement | PW-07 | Enhance scanned file (background, shadow, despeckle), deskew partial | Perspective, curve flattening, scanner input | Phase 05 |
| Translation Provider | PW-08 | AI providers (`psg-ai`) can translate; #75 in PR | Provider interface independent of AI chat, offline mode, mock provider | This thread, next PR |
| Selection translation | PW-09 | #75 adds Translate on the selection bar | Floating panel, side-panel mode | After PW-08 |
| Full-document translation | PW-10 | #75: page-by-page into a card, Markdown export | Structured pipeline, stable segment ids | Phase 07 |
| Bilingual workspace | PW-11 | — | Everything | Phase 07 |
| Term base and translation memory | PW-12 | — | Everything | Phase 07 |
| Original-layout translation | PW-13 | — | Everything | Phase 08 |
| Academic translation and output | PW-14 | — | Everything | Phase 08 |
| Conversion centre | PW-15 | Create area 12 / 5 / 18: images to PDF, combine; DOCX/PPTX/HTML export partial | Office to PDF, XLSX export, Markdown | Phase 09 |
| Full-text index | PW-16 | Search within one document | Folder search and a persistent local index (both planned) | Phase 10 |
| Research library | PW-17 | Metadata editing shipped | Library, BibTeX/RIS/CSL, Crossref | Phase 10 |
| Compare | PW-18 | Text, visual, side-by-side, report | Page ranges, scanned documents, filters partial | Phase 11 |
| Heritage texts | PW-19 | — | Everything | Phase 11 |
| Print ICC GUI | PW-20 | Convert colours shipped | #74 printer profile (engine and tool); GUI | Phase 12 |
| CMYK and separations | PW-21 | — | Output preview, separations, overprint | Phase 12 |
| Preflight | PW-22 | — | Preflight profiles and fixes | Phase 13 |
| Finishing plates | PW-23 | — | Everything | Phase 13 |
| PDF/A, PDF/X | PW-24 | PDF/A validate and convert partial | PDF/X | Phase 13 |
| Anonymisation | PW-25 | Redaction (text, area, regex, patterns), sanitise | Double-blind review report | Phase 14 |
| Signatures | PW-26 | CAdES/PAdES B-B, trust store, certificate viewer | B-T, LTV, timestamps partial; PKCS #11 planned | Phase 14 |
| Visual automation | PW-27 | CLI, MCP, scripts; Action Wizard partial | Visual flows, queues, folder watch | Phase 15 |
| Resource centre | PW-28 | OCR model downloads verified by SHA-256 | Shared registry for fonts, models, ICC, term bases | Phase 05–07 |
| AI assistant | PW-29 | Bring-your-own provider, keys in the OS keychain | Citations to page and paragraph, local RAG | Phase 16 |
| Accessibility | PW-30 | Accessibility area 39 / 10 / 12 | PDF/UA validation, reading-order editing | Phase 17 |
| PSG ecosystem | PW-31 | — | Everything | Phase 18 |
| Release acceptance | PW-32 | Install tests on three platforms, signed updates | — | Every release |

## Open pull requests

Checked 2026-12-11. All target beta and are drafts. "Merges cleanly" means a trial merge of every
open pull request together onto beta, not each one alone.

| PR | What | CI | With the others |
|---|---|---|---|
| #64 | Upstream plan and README | Failed `deny` (fixed by #66) | Superseded: the plan moves into this change; the README part is covered by #70 and the rename. Close after this merges. |
| #67 | Form and paragraph focus tests | Pass | Merges cleanly |
| #68 | Windows OpenGL start-up | Pass | Merges cleanly |
| #69 | Form artwork BBox | Pass | Merges cleanly |
| #70 | Remove PSG Academic PDF sources | Pass | Conflicts with beta in `ATTRIBUTION.md` only (generated; `cargo xtask assets --write` resolves it) |
| #71 | Upstream migration log | Pass | Merges cleanly. Its link to `upstream-integration.md` needs this change (or #64). |
| #74 | Printer ICC profile | Pass | Merges cleanly |
| #75 | Article translation | Pass | Merges cleanly |
| #76 | Text extraction and XFA fixes | Pass | Merges cleanly |
| #77 | Visible font for glyphless OCR text | Pass | Merges cleanly |

Suggested merge order: this change and #71 (documents), then #67, #68, #69, #76, #77 (small
fixes), then #74 and #75 (features with new tools and strings), then #70 last, because it deletes
the most and touches the shared generated files. Re-run the full checks on beta after each group.
Every merge needs the owner's go-ahead.

## Product identity

The rename to Pagewise changed display names only. App id, MSI UpgradeCode, bundle id, Linux
package name, settings folders, update channel, release file stems and file associations are
unchanged, as [products.md](products.md) ("Renamed products", "Finishing the rename") records.
Moving any of them needs a transition release that existing installs can update through.
PSG Academic PDF stays retired.
