# Round 00 · 02 Feature completion matrix

Part of the [Round 00 baseline](README.md). Source: the code and tests at main `c7a6051a0` /
beta `9c6467fa2`, plus `parity/acrobat-features.toml` after checking that its evidence exists.

## Status words

| Word | Meaning here |
|---|---|
| **Released** | In v0.21.0, works end to end, and a named test guards it. |
| **Partial** | Some of it is in v0.21.0; the row says what is missing. |
| **Library only** | The code exists in a crate but no GUI, CLI or MCP path reaches it. |
| **Missing** | No code. |
| **Refused** | The code deliberately refuses the case (fails closed) and says so. |

"Released" means a test exists and is wired to the feature. It does not mean the test was run
in this audit; the [performance and test baseline](06-performance-baseline.md) says which ran.

## Parity file at a glance

`parity/acrobat-features.toml` lists 862 features: **481 shipped, 124 partial, 234 planned,
23 n/a**. All 3,318 evidence references point to a test function that exists.

| Area | Shipped | Partial | Planned |
|---|---|---|---|
| A core | 46 | 1 | 12 |
| B view | 56 | 16 | 24 |
| C edit | 33 | 13 | 17 |
| D organize | 56 | 7 | 17 |
| E comment | 58 | 10 | 6 |
| F form | 59 | 10 | 10 |
| G protect | 26 | 2 | 15 |
| H sign | 23 | 11 | 11 |
| I OCR | 6 | 11 | 9 |
| J create/export | 12 | 6 | 17 |
| K optimize/standards | 20 | 12 | 26 |
| L print | 23 | 2 | 18 |
| M accessibility | 39 | 10 | 12 |
| N misc | 24 | 13 | 40 |

## L. Printing

| Capability | Status | Evidence / gap |
|---|---|---|
| Print-ready PDF from one geometry path (preview, save, print, `doc_print`) | Released | `print::layout`, `impose`; `Session::print_pdf` (`engine/src/session/files.rs:180`) |
| Page ranges, current, selected pages, selected area, odd/even, reverse | Released | `print/src/range.rs`; `ui-egui/tests/it/print.rs` |
| Size modes: fit, actual, shrink, custom % | Released | `print/src/sheets.rs:216` |
| Auto orientation, auto rotate per n-up cell | Released | `sheets.rs:146`, `:328` |
| Auto centre | Released (always on) | No way to turn it off |
| User margins, horizontal and vertical offsets | Missing | `Settings` has no fields for them (`settings.rs:166`); parity `print.page-setup` partial |
| Real printable area | Missing | Layout assumes a fixed 18 pt margin (`MARGIN`, `sheets.rs:125`); the Windows imageable-area query exists but the app never asks for it |
| Clip and out-of-area warnings | Missing | Actual size clips silently; the preview shows only the scale |
| Bleed in printing | Missing | parity `print.print-marks-bleeds` planned |
| Multiple pages per sheet, custom grid up to 99 × 99, order, borders | Released | `sheets.rs:257` |
| Cut and stack | Released | `sheets.rs:293`; duplex refused |
| Booklet (left/right binding, front/back subsets, creep ≤ 10 pt) | Released | `sheets.rs:343` |
| Signatures (4/8/16/32-page sections), perfect bound, case bound presets | Missing | Booklet is one saddle-stitched section |
| Poster (scale, overlap, cut marks) | Released | `sheets.rs:381`; ≤ 1,024 sheets |
| Poster tile labels | Missing | Listed under "Not yet" in `crates/print/README.md` |
| Label printing | Released | `sheets.rs:429` (GUI only; `doc_print` lacks it) |
| Paper catalogue | Partial | 23 sizes (`settings.rs:236`). No A7–A10, no ISO B, no JIS B (ISO B5 and JIS B5 are not told apart), no envelopes except #10, no photo sizes |
| Custom paper, units mm/cm/in/pt | Released (GUI and automation) | `print/src/units.rs` (`Unit`, `parse_length`), used by the preferences' unit (`ui-egui/src/persist/units.rs`) and by `doc_print`'s paper, offset and margins; layout works in points |
| Printer list and default printer | Released | `vendor/craft-print` (`lpstat` on CUPS, `EnumPrinters` on Windows) |
| Printer status (idle, stopped, offline) | Missing | `Printer` has no status field; `lpstat` status text is ignored |
| Two-sided capability | Partial | Windows from PrintCapabilities; unknown on CUPS (`two_sided: None`, `vendor/craft-print/src/lib.rs:129`) |
| Driver paper sizes | Partial | Windows only; `printer_papers` returns nothing on macOS and Linux (`print/src/spool.rs:517`) |
| Trays, media type, quality, finishing | Partial | CUPS: PPD options in Properties; Windows: only through the driver's own window |
| Vector printing, embedded fonts kept | Released | `imposition.rs`; Windows renames fonts for the spooler (`font_names.rs`) |
| Print as image, 150/300/600 dpi | Released | `engine/src/print_raster.rs`; every page's PNG is held in memory |
| Comments and forms choice | Released | `Content` enum |
| App-managed ICC colour (RGB/grey printer profiles) | Library only + automation | `doc_print color_management=app`; the dialog never sets it (`draft.rs:511`); CMYK profiles refused |
| Print permissions (forbidden, low-resolution only) | Released | `files.rs:187` |
| Job status after submission | Missing | Only "sent" or an error; no queued/printing/completed |
| Cancel a running job | Library only | `craft_print::submit_cancellable` exists; nothing calls it |
| Timeouts | Partial | `lpstat` and `lpoptions` bounded; `lp` itself and the Windows document load are not |
| Named print presets | Missing | Only per-printer memory of paper, size mode and duplex (`setups.rs`) |
| Preview | Partial | Draws the sheet geometry with source-page thumbnails, not a render of the print-ready PDF |
| macOS native print path | Missing | macOS uses the same `lp` path as Linux |
| Linux IPP / CUPS API | Missing | Command-line `lp`/`lpstat` only |

## Rendering

| Capability | Status | Evidence / gap |
|---|---|---|
| CPU page rendering with per-page crash isolation | Released | `render/src/raster.rs` |
| GPU page rendering | Missing | GPU is used only to show finished pixels |
| Tiles and tile cache | Partial | Capped at 8,192 px |
| Transparency groups, knockout, blend modes, soft masks | Released | `tests/it/knockout_backdrop.rs`, `nonseparable_gray.rs`, `radial_softmask_tests.rs` |
| Shadings 1–7 | Released | hayro-interpret `shading.rs` |
| Tiling patterns | Partial | Some TikZ fills wrong (parity) |
| ICC, CMYK, DefaultCMYK, Separation/DeviceN | Released | `default_colour_spaces.rs`, `devicen_inks.rs` |
| Overprint | **Missing** | The renderer ignores OP/op/OPM |
| Separations and ink-coverage preview | Missing | |
| JBIG2, JPX, CCITT | Partial | |

## Text and fonts

| Capability | Status | Evidence / gap |
|---|---|---|
| ToUnicode, CID fonts, bundled CMaps | Released | |
| `usecmap` pointing to an embedded CMap | Missing | hayro-interpret `font/cid.rs:807` |
| Vertical text display | Released | |
| Vertical text editing and redaction | Refused | Fails closed with a message |
| RTL order, shaping (Arabic, Hebrew, Thai) | Released | `fonts/src/shaping.rs` |
| Font subsetting when writing | Missing (by design) | Fonts are embedded whole, which makes CJK files large |
| Fallback chain and missing-font detection | Released | `fonts/src/fallback.rs`, `render/src/inspect/resources.rs` |
| Non-embedded CJK fonts | Partial | Installed fonts draw on screen only; export and print don't use them |

## Editing

| Capability | Status | Evidence / gap |
|---|---|---|
| Edit existing text, reflow in the box | Partial / Released | parity `edit.text-edit` partial, `edit.text-reflow` shipped |
| CJK editing | Partial | Real-keyboard Chinese test is `#[ignore]` (needs a private file) |
| Images: add, replace, crop, move, flip, extract | Released | |
| Multi-object select and move | Partial | Same page only |
| Rulers, guides, snapping, align/distribute | Missing | |
| Undo/redo | Released | `engine/src/history.rs`, 100 steps |
| Watermark, header, footer, background | Partial | Latin and Thai only; **CJK, Cyrillic and Greek text is refused** |

## OCR

| Capability | Status | Evidence / gap |
|---|---|---|
| Default engine (ocrs) | Released | English, unaccented Latin only |
| Tesseract engine | Released, needs Tesseract installed | 12 languages incl. zh, ja, ko |
| Searchable PDF | Released | |
| Deskew, rotation, clean-up | Partial | |
| Model SHA-256 check at load | **Partial** | Verified when fetched; not verified when the desktop app loads it |
| hOCR / ALTO | Missing | |

## Translation and AI

| Capability | Status | Evidence / gap |
|---|---|---|
| Providers: 18 remote presets, Ollama, LM Studio | Released | `ai/src/provider.rs` |
| Keys in the system keychain | Released | `ai/src/secret.rs` |
| Protected spans (DOI, URL, numbers), consent before sending | Released | `translate/src/tests.rs` |
| Glossary | Partial | Do-not-translate terms only |
| Translation memory, persistent cache | Missing | |
| Bilingual Markdown | Released | |
| Bilingual or layout-preserving PDF | Missing | |
| psg-translate in the GUI | Missing | Automation only (`translate_pages`) |

## Export and conversion

| Capability | Status |
|---|---|
| DOCX, PPTX, HTML, Markdown | Partial |
| RTF, TXT, PNG, JPEG, TIFF | Released |
| XLSX, SVG | Missing |
| PDF from images | Released |
| PDF from text | Partial (CJK refused) |
| PDF from Word, Excel, PowerPoint, HTML, Markdown | Missing |

## Security, signatures, redaction

| Capability | Status | Evidence / gap |
|---|---|---|
| Password encryption, RC4 and AES | Released | |
| Certificate encryption | Missing | |
| PAdES B-B signing (PKCS#12, macOS Keychain, Windows store) | Released | |
| Timestamps (B-T), LTV/DSS | Library only | No production TSA client, no tool or button |
| PKCS#11 | Missing | |
| Signature appearance text in CJK | Refused | Labels must be Windows-1252 |
| Redaction with verification | Released | 536 tests in `crates/redact` |
| Metadata and hidden-information removal | Released | |

## Preflight and standards

| Capability | Status |
|---|---|
| PDF/A-2b, PDF/A-3b check | Partial |
| PDF/A conversion | Partial (sRGB output intent only) |
| Print readiness check (image resolution, boxes, output intent, fonts) | Released (`print_readiness`) |
| PDF/X check or conversion | Missing |
| Configurable preflight profiles and reports | Missing |

## Gaps that matter most for PSG publishing

1. CJK text is refused in watermarks, headers, footers, Bates numbers, create-from-text and
   signature labels.
2. Overprint is ignored on screen, and there is no separations or ink-coverage view.
3. Fonts are never subset, which inflates CJK files.
4. Printing has no real printable area, no job status, no cancel and no driver papers off Windows.
5. No PDF/X anything.
