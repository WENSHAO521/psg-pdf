<p align="center">
  <img src="assets/app-icon/hicolor/128x128/apps/com.panoramascholarly.psgpdf.png" width="112" height="112" alt="Panopage logo">
</p>

<h1 align="center">Panopage 全景頁</h1>

<p align="center">
  <b>Professional PDF workflows, on your own computer.</b><br>
  An open-source desktop application. A Panorama Scholarly Group product.
</p>

<p align="center">
  <a href="https://github.com/WENSHAO521/psg-pdf/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/WENSHAO521/psg-pdf?label=release&amp;color=c8381f&amp;style=flat-square"></a>
  <a href="https://github.com/WENSHAO521/psg-pdf/releases"><img alt="Latest beta" src="https://img.shields.io/github/v/release/WENSHAO521/psg-pdf?include_prereleases&amp;label=beta&amp;color=5b2a78&amp;style=flat-square"></a>
  <img alt="Windows, macOS and Linux" src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-desktop-c8381f?style=flat-square">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-5b2a78?style=flat-square">
</p>

<p align="center">
  <a href="https://pdf.panorama-sg.com/"><b>pdf.panorama-sg.com</b></a> ·
  <a href="#pagewise">Panopage</a> ·
  <a href="#downloads">Downloads</a> ·
  <a href="#documentation-and-support">Documentation</a> ·
  <a href="#about-and-license">About</a>
</p>

Panopage (全景頁) is a native Rust desktop application for reading, reviewing, editing, organizing and
protecting PDF documents. Core document tools run locally without an account or mandatory cloud
service. Optional network services, such as update checks and configured AI providers, are separate
from local PDF processing.

Panopage was called **PSG PDF** until December 2026. Installed copies of PSG PDF update to Panopage
like any other release and keep their settings; the installers, the macOS app's file name and the
install folders still carry the old `psg-pdf` / `PSG PDF` name so that those upgrades keep working
([renamed products](docs/products.md#renamed-products)).

## Panopage

<img src="assets/app-icon/hicolor/64x64/apps/com.panoramascholarly.psgpdf.png" width="40" height="40" align="left" alt="">

**Reading, organizing and protecting PDFs.** A fast desktop app for the PDF work of every day.

<br clear="left">

<p align="center">
  <img src="docs/images/psg/psg-pdf.png" alt="Panopage with a sample article open, the All tools panel on the left and the article's bookmarks on the right" width="100%">
</p>

- **Read** with sharp rendering at any zoom, continuous, single-page and two-up layouts, full
  screen, light and dark themes, search, bookmarks, thumbnails and layers.
- **Comment** with highlights, sticky notes, shapes, drawings and stamps, in threaded comments.
- **Fill and sign** forms, author form fields, and add typed signatures in Latin, Chinese,
  Japanese, Korean, Arabic and Hebrew scripts, or a certificate signature.
- **Organize** pages like cards: reorder, rotate, insert, delete, crop; combine files and split
  documents.
- **Protect** documents with passwords and permissions, redaction and removal of hidden
  information.
- **Edit** text and images on the page, add headers, footers, watermarks and backgrounds.
- **Convert and export** pages to images and documents to Word, RTF, HTML and Markdown, and
  print.
- **Scan and OCR**: recognise the text of scanned pages and review it before it is applied.
- **Automate** with the `pdfcraft-cli` command-line tool, which ships with Panopage.

Some areas are still maturing, and we say so: editing existing text works best on Latin-script
documents, the built-in OCR reads Latin script, Word export does not yet keep the original layout, and there
is no import of Office documents to PDF yet. The [engine's status](docs/gaps.md) lists what is
missing.

## PSG Academic PDF

<img src="assets/app-icon-academic/hicolor/64x64/apps/com.panoramascholarly.psgacademicpdf.png" width="40" height="40" align="left" alt="">

**Typesetting accepted articles with pdfLaTeX.** From manuscript to the journal's final PDF.

<br clear="left">

<p align="center">
  <img src="docs/images/psg/psg-academic-pdf.png" alt="PSG Academic PDF with a sample article: publication metadata on the left, the LaTeX source in the middle and the typeset PDF on the right" width="100%">
</p>

- **Journal templates**: start from the PSG Research Article (numbered citations) or the PSG
  Humanities and Social Sciences Article (author-year citations and footnotes) template.
- **Manuscripts**: import a LaTeX manuscript, or a Word manuscript (experimental, through
  Pandoc), with its bibliography and figures.
- **Publication metadata**: journal, volume, issue, pages, DOI, authors, affiliations, ORCID
  iDs, abstract, keywords, dates, licence and copyright, checked as you type (DOI, ISSN and ORCID
  check digits, dates).
- **References**: BibLaTeX with Biber, with checks for duplicate keys, missing fields, malformed
  DOIs, citations without an entry and entries nothing cites.
- **Typesetting**: pdfLaTeX through latexmk, using the TeX installation on your computer, in a
  sandbox with shell escape off and a time limit you can cancel.
- **Source and PDF side by side**, with problems marked on their lines and plain-language hints
  for common TeX errors.
- **Interface languages**: English, Simplified Chinese, Traditional Chinese, Japanese, Korean
  and German.

PSG Academic PDF needs a TeX installation (TeX Live or MacTeX with latexmk and Biber). It
typesets Latin-script articles with pdfLaTeX; XeLaTeX and LuaLaTeX, and with them Chinese,
Japanese and Korean manuscripts, are not supported yet. It has no submission or peer-review
workflow. PSG Academic PDF has been withdrawn; see [docs/academic.md](docs/academic.md).

## Which one do I need?

| | Panopage | PSG Academic PDF |
|---|---|---|
| **For** | Anyone who reads, reviews, fills in, signs or prepares PDFs | Journal editors, production editors and authors preparing accepted articles |
| **Starts from** | An existing PDF | A manuscript (`.tex`, experimental `.docx`) and a journal template |
| **Produces** | The same PDF, commented, filled, signed, reorganized or protected | A new, typeset article PDF with its publication metadata |
| **Main tools** | Viewer, comments, forms, signatures, page organizer, redaction, OCR, export | Templates, metadata form, bibliography checks, source editor, pdfLaTeX preview |
| **Needs** | Nothing else | A local TeX installation (pdfLaTeX, latexmk, Biber) |
| **Opens** | `.pdf` | `.tex` and `.docx` manuscripts, PSG Academic PDF projects |
| **Colour** | Deep blue | Academic purple |

They work well together: PSG Academic PDF's **Open in Panopage** hands the finished article to
Panopage for review, when both are installed.

## Downloads

From version 0.20.3, the [releases page](https://github.com/WENSHAO521/psg-pdf/releases) publishes
this one product only, with SHA-256 checksums (Panopage's files keep the `psg-pdf-` prefix). Stable releases are marked **Latest**; betas are marked
**Pre-release**. Older releases may contain the retired Academic application.

| Platform | Panopage |
|---|---|
| **Windows** 10 and 11, x64 | `psg-pdf-<version>-windows-x64.msi`, portable `.zip` |
| **macOS** 11 or later, Apple silicon and Intel | `psg-pdf-<version>-macos-universal.dmg` |
| **Linux** x86_64 | `.deb`, `.rpm`, `.AppImage`, `.tar.gz` |

<p align="center">
  <a href="https://github.com/WENSHAO521/psg-pdf/releases/latest"><b>Download the latest release</b></a> ·
  <a href="https://github.com/WENSHAO521/psg-pdf/releases">All releases and betas</a>
</p>

Upgrading from the old combined **PSG PDF Suite** (0.18)? Panopage replaces it and keeps your
settings; see [migrating from the suite](docs/products.md#migrating-from-the-suite).

**PSG Academic PDF was retired in November 2026.** Existing standalone installations may continue
to work, but no new installers or updates are published. Keep backups of Academic projects before
migrating an older combined suite installation. Scholarly typesetting is planned as a separate
product, not a feature promised by Panopage.

## Documentation and support

- **[Website](https://pdf.panorama-sg.com/)**: the product site, with downloads for every platform.
- **[Panorama Scholarly Group](https://panorama-sg.com/)**: the publisher's website.
- **[Documentation](docs/README.md)**: user guides, the products and their installers,
  building from source, and the engine's technical notes.
- **[PSG Academic PDF (withdrawn)](docs/academic.md)**: what stays, and where your projects are.
- **[Report a problem or suggest an improvement](https://github.com/WENSHAO521/psg-pdf/issues/new/choose)**:
  please include your Panopage version and operating system.
- **[Release history](https://github.com/WENSHAO521/psg-pdf/releases)** and the
  **[changelog](CHANGELOG.md)**.

## About and license

Panopage is a **Panorama Scholarly Group** product, made with its contributors. The
[brand guide](docs/brand.md) describes the names, logos and colours.

The code is licensed under the [MIT License](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option. Panopage is built on the
PdfCraft PDF engine by the ArtCraft team (MIT OR
Apache-2.0); as PdfCraft's terms require of modified versions, it uses its own product identity.
Third-party notices are in [NOTICE](NOTICE), and every bundled asset and its licence is listed in
[ATTRIBUTION.md](ATTRIBUTION.md).
