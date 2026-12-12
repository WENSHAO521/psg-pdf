# PSG Academic PDF (withdrawn)

PSG Academic PDF typeset journal-accepted articles with LaTeX. It was withdrawn in November 2026:
it is no longer built, released or updated, and its source code was removed from this repository.
Nothing in PSG PDF installs, starts or updates it.

What stays:

- **History.** Every earlier commit and every published release stays as it was; the last PSG
  Academic PDF installers are in release `v0.20.2`. The source can be read at any commit before the
  removal, for example at tag `v0.20.3`.
- **Reserved identifiers.** No future product takes over the app id
  `com.panoramascholarly.psgacademicpdf`, the asset stem and Linux package `psg-academic-pdf`, the
  MSI UpgradeCode `B43E2C11-55A0-457B-9A21-7582C52506D9`, or the Windows folder and macOS bundle
  `PSG Academic PDF` (`packaging/products.toml`).
- **Upgrades from the old suite.** Installing PSG PDF over the 0.18 suite still removes the suite's
  copy of PSG Academic PDF and keeps PSG PDF's settings (`docs/products.md`; the install tests in
  `packaging/*/test-install.*` check it).

## Your projects and files

Removing the code deletes nothing on anyone's computer. An installed copy keeps working until it
is uninstalled; it will not receive updates. Projects are ordinary folders of LaTeX sources,
bibliographies, figures and the typeset PDF, so they can be copied, backed up or opened with any
LaTeX editor.

| What | Where |
|---|---|
| Projects, recent list, settings | the data folder: `%APPDATA%\PSG Academic PDF` (Windows), `~/Library/Application Support/PSG Academic PDF` (macOS), `~/.local/share/PSG Academic PDF` (Linux), or `PSGAcademicPDFData` beside the exe in the portable zip |
| A data folder moved in Settings | the folder named in `data-location.txt` inside the default data folder above |
| Projects made with "New project in folder…" | wherever they were created |
| The app's own TeX (TinyTeX) | `%LOCALAPPDATA%\PSGAcademicTeX` or `%ProgramData%\PSGAcademicTeX` (Windows), `~/Library/PSGAcademicTeX` (macOS), `~/.local/share/psg-academic-tex` (Linux), or the folder in `PSG_ACADEMIC_TEX_DIR` |

To back up, copy the data folder (and any project folders made elsewhere). The TeX folder can be
deleted to free space once the app is uninstalled; it holds no documents.

## Licences

The removed templates, icons and translations were PSG's own work or openly licensed; their
entries left `ATTRIBUTION.toml` together with the files. The licence texts stay in the git history
with the files they covered.
