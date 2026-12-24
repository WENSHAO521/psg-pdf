# Panopage and PSG Academic PDF app icons

<img src="psg-pdf.svg" alt="Panopage app icon: a paper page with a folded corner on an ink tile, crossed by a vermilion level line with a bubble at its centre" width="128">
<img src="../app-icon-academic/psg-academic-pdf.svg" alt="PSG Academic PDF app icon: a cream P whose stem is a fountain pen and whose bowl is a curling page, in a gold keyline with corner ornaments, on academic purple" width="128">

Both icons are rendered from one editable master, [`assets/brand/psg-logo-master.svg`](../brand/README.md).
The files keep the product id `psg-pdf` (and the app id `com.panoramascholarly.psgpdf`), which installs and
updates still use; the product is called Panopage (全景頁) since December 2026.

- **Panopage** (衡線, the level line): a paper page with its corner folded, on an ink tile, crossed by one
  vermilion level line with a bubble at its centre: the page held true.
- **PSG Academic PDF** (retired; academic purple): a P monogram whose stem is a fountain pen (gold ring and
  nib) and whose bowl is a curling page, inside a fine gold keyline with corner scrollwork and a faint
  open-book watermark.

At 48 px and below the generator uses each product's compact variant (`class="compact"` in the master): a
heavier line and larger bubble for Panopage, and the P without the ornament for PSG Academic PDF, so small
icons stay legible.

| Colour | Hex | Used for |
|---|---|---|
| Ink | `#1b1f27` | Panopage tile |
| Paper | `#f2eee5` (fold `#c9c1b1`) | Panopage page and bubble |
| Vermilion | `#d9432b` | Panopage level line |
| Cream | `#f5efe1` | the P monogram |
| Gold | `#d8ae5c` | Academic line work, the pen's ring and nib, ornament |
| Academic purple | `#5b2a78` → `#26103a` | PSG Academic PDF field |

**Provenance:** contributor-original artwork drawn as SVG for this project (the Panopage mark was chosen by
the owner from four original studies in December 2026; the Academic monogram follows the general style the
owner chose: gold line art on a dark tile, a book-and-pen monogram); nothing was traced or copied,
and no fonts or third-party graphics are used. Licence: [LICENSE.txt](LICENSE.txt) (`MIT OR Apache-2.0`,
like the repo).

## Files

| File | What it is |
|---|---|
| `psg-pdf.svg` | the product's icon, cut from the brand master |
| `psg-pdf-1024.png`, `psg-pdf-256.png` | rasters; the 256 px one is the runtime window icon |
| `psg-pdf.icns` | macOS icon |
| `psg-pdf.ico` | Windows icon (16–256 px) |
| `hicolor/<n>x<n>/apps/com.panoramascholarly.psgpdf.png` | Linux hicolor theme, 16–512 px |
| `hicolor/scalable/apps/com.panoramascholarly.psgpdf.svg` | Linux scalable icon (copy of `psg-pdf.svg`) |
| `pdfcraft-document.svg`, `pdfcraft-document.ico` | Windows PDF file icon (see below) |

`assets/app-icon-academic/` holds the same set for PSG Academic PDF (`psg-academic-pdf.*`,
`com.panoramascholarly.psgacademicpdf`).

Windows PDF files use resource 2 when the app is chosen as the default reader. That document outline is
adapted from Lucide `file-text` 1.49.0 (ISC); its badge and outlined lettering are original
(`MIT OR Apache-2.0`), covered by [LICENSE-document.txt](LICENSE-document.txt).

## Regenerate

```sh
python3 packaging/psg-icons.py psg-pdf    # needs resvg on PATH and Pillow; edit the master, never the outputs
python3 packaging/macos/dmg/generate.py   # the DMG backgrounds use the icons
cargo xtask assets                        # then update the sha256 values in ATTRIBUTION.toml and run with --write
```
