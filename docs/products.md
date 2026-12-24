# PSG products

Panopage (全景頁), a Panorama Scholarly Group product, is built from this Rust workspace on the
PdfCraft engine in `crates/`, with its own installers, identity, updates and uninstaller. It was
called **PSG PDF** until December 2026 (see [renamed products](#renamed-products)). Until 0.18 it
shipped together with PSG Academic PDF as the **PSG PDF Suite**, one package per platform; from
0.19.0 on the two shipped separately.

**PSG Academic PDF is retired** (2026-11). It is no longer built, packaged, install-tested or
released, and copies already installed get no more updates: its in-app updater finds no newer
`psg-academic-pdf-*` files. Its identities below stay reserved, so no future product reuses them.

## Where each product's identity lives

[`packaging/products.toml`](../packaging/products.toml) holds every identity value: names, app
ids, Windows upgrade codes, install folders and ProgIDs, Linux package names, release file stems,
icons, brand colours, file associations and update channels. Packaging scripts and installer
sources use those values, and `cargo xtask products check` (part of `cargo xtask ci`, and the
first job of the release workflow) fails when any file disagrees with the manifest or when two
products share a value that must be unique.

```sh
cargo xtask products check                      # every packaging file agrees with the manifest
cargo xtask products matrix                     # the build workflow's platform matrix (every product per leg)
cargo xtask products ids                        # every product id
cargo xtask products get psg-pdf nfpm           # one value, for scripts
```

Changing an identity value breaks upgrades of installed copies: an MSI with a new UpgradeCode
installs beside the old one instead of replacing it, a renamed Linux package doesn't upgrade the
old one, and the in-app updater stops finding releases under a new stem. Don't, unless the change
comes with a migration like the one below.

| | Panopage (product id `psg-pdf`) | PSG Academic PDF (retired, reserved) |
|---|---|---|
| Programs | `psg-pdf`, `pdfcraft-cli` | `psg-academic-pdf` |
| App id (Linux, macOS bundle id) | `com.panoramascholarly.psgpdf` | `com.panoramascholarly.psgacademicpdf` |
| Windows UpgradeCode | `C984AB08-…` (the suite's, continued) | `B43E2C11-…` (its own) |
| Windows install folder | `Panorama Scholarly Group\PSG PDF` | `Panorama Scholarly Group\PSG Academic PDF` |
| Windows ProgID | `PSGPDF.Document` (`.pdf`) | `PSGAcademicPDF.Manuscript` (`.tex`, `.docx`) |
| macOS | `PSG PDF.app` | `PSG Academic PDF.app` |
| Linux package | `psg-pdf` (the suite's name, continued) | `psg-academic-pdf` |
| Release files | `psg-pdf-<version>-<os>-<arch>.<ext>` | `psg-academic-pdf-<version>-<os>-<arch>.<ext>` |
| Data | its own settings, logs and recovery folders | its own window state and projects folder |

File associations are offered, never forced: each installer registers its product under "Open
with" and leaves the default program alone.

## Installers

| Platform | Built by | Panopage gets |
|---|---|---|
| Windows | `packaging/windows/package.ps1 -Product <id>` | a dual-scope MSI (per user or per machine) and a portable zip |
| macOS | `packaging/macos/package.sh --product <id>` | a DMG with the one app and an Applications link |
| Linux | `packaging/linux/package.sh --product <id>` | deb, rpm, AppImage (with zsync delta updates) and tar.gz |

The portable zip keeps everything beside the program (`portable.txt` switches portable mode on),
in `PSGPDFData`.

## Updates

Panopage publishes GitHub releases (stable `vX.Y.Z` from `main`, beta `vX.Y.Z-beta.N` from `beta`;
see [releasing.md](releasing.md)). The in-app updater (craft-update) only takes files whose name
starts with its product's stem followed by a version (`psg-pdf-*`), and the AppImage carries the
same zsync update pattern. Older releases also hold PSG Academic PDF's files under their own stem.
Each release lists its files' checksums in `SHA256SUMS.txt` (which the updaters read) and per product in
`SHA256SUMS-<product>.txt`.

## Renamed products

A product can take a new name without moving its installs. The name people read changes; every
value an installed copy or its updater looks for keeps the old name. PSG PDF became Pagewise this
way (0.21.0, December 2026), and Pagewise became Panopage the same way after it:

| Says **Panopage** | Keeps **PSG PDF** / `psg-pdf` |
|---|---|
| window title, menus, About window, the interface's own text (全景頁 / 全景页 in Chinese) | settings, logs, recovery and cache folders (`PSG PDF`, `psgpdf`, `PSGPDFData`), the keychain entry for AI keys |
| Windows: Programs and Features entry, Start menu and desktop shortcuts, "Open with", Default apps, Explorer menus | Windows: UpgradeCode, install folder `Panorama Scholarly Group\PSG PDF`, registry key `Software\PSG PDF`, ProgIDs `PSGPDF.*`, `psg-pdf.exe` |
| macOS: menu bar and Dock name (`CFBundleName`, `CFBundleDisplayName`) | macOS: bundle id, the bundle's file name `PSG PDF.app` and its executable |
| Linux: menu entry and AppStream name | Linux: package `psg-pdf`, app id, binaries |
| release titles and notes, the website | release files `psg-pdf-*` (the update channel), the repository |

How each platform takes the rename:

- **Windows.** The MSI keeps its UpgradeCode, so an update is an ordinary major upgrade: the
  `PSG PDF` or `Pagewise` entry, shortcuts and menus are removed and the `Panopage` ones installed,
  in the same folder. The desktop shortcut is kept or left out as before: the installer also looks
  for the old `PSG PDF.lnk` and `Pagewise.lnk`. The in-app updater (craft-update's `install_name`, a
  PSG patch) still finds the install by its folder and registry key, and accepts all three names in
  Programs and Features (`psg_brand::Product::earlier_names`).
- **macOS.** The bundle keeps its file name, so the in-app updater replaces `PSG PDF.app` in place
  and Launch Services sees the same app; the Dock and menu bar read Panopage from `Info.plist`. The
  disk image's volume is still called `Pagewise` until its window background is drawn again
  (`packaging/macos/dmg`).
- **Linux.** Nothing moves: the package, desktop file id and binaries are the same.

### Finishing the rename

The kept names can move too, in two steps, because a copy only finds an update it knows the name
of:

1. **This release** (the first called Panopage) teaches the updater the new names: it accepts
   release files named `panopage-<version>-…` (and 0.21's `pagewise-<version>-…`) as well as
   `psg-pdf-…`, and finds the macOS app as `Panopage.app` as well as `PSG PDF.app`, inside a
   downloaded disk image and in Applications.
2. **A later release**, once installed copies have had time to reach step 1, publishes its files
   under both stems (copies still on 0.20.x only know `psg-pdf-`) and ships the bundle as
   `Panopage.app`. Updating replaces the installed bundle where it is; moving it to the new file
   name, and the Windows install folder, are part of that release's migration.

## Migrating from the suite

Every suite release is below 0.19.0 (`legacy_suite.split_version`); every independent release is
at or above it, so packaging rules can tell them apart by version.

**Windows.** The Panopage (then PSG PDF) MSI keeps the suite's UpgradeCode, so installing it, or updating from
the suite's own updater, replaces the suite like any upgrade: settings stay, and the suite's copy of
PSG Academic PDF is removed with it.

**Linux.** The suite's deb and rpm were named `psg-pdf` and also installed PSG Academic PDF's files.
The new `psg-pdf` package upgrades it in place and removes those files.

**macOS.** The suite DMG held PSG PDF.app under the same bundle name and id the new DMG uses, so
dragging the new app to Applications replaces the suite's copy. There is nothing else to migrate.

**Data.** Projects, settings and logs are per product and were already separate in the suite, so
they are kept.

## What the release workflow checks

`.github/workflows/build.yaml` ([ci.md](ci.md)), in every full run (pushes to `beta` and `main`,
pull requests with the `full-ci` label or packaging changes, manual `full` and `release-check`):

- the plan job: the identity check (`cargo xtask products check`) and the build matrix, one job
  per platform that builds every product in turn;
- each build: the products' programs start, every file is named after exactly one product and goes
  into that product's own artifact, signatures verify (Authenticode on Windows; codesign, and
  Gatekeeper with a Developer ID, on macOS), and a SHA-256 list travels with the files;
- on the same runner: PSG PDF installed, run and uninstalled (`packaging/<os>/test-install.*`: deb
  on Ubuntu, rpm in a Fedora container, MSI, DMG); on Windows and Linux also a migration from the last suite release
  (`LEGACY_SUITE_TAG`). The artifacts are uploaded only once this passed;
- the release: only after the gate and the Linux and Windows install tests (and, for a stable
  release, macOS) pass.

A beta publishes what built when the macOS runners don't start; a stable release needs every
platform.
