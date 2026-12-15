# Upstream migration log

A record of every upstream pdfcraft change reviewed for PSG PDF, and what happened to it. The
plan and its gates are in [upstream-integration.md](upstream-integration.md) (#64). This log
records results. Add a row when a change is reviewed, and update it when its pull request merges.

Upstream is [storytold/pdfcraft](https://github.com/storytold/pdfcraft). To review a change,
fetch it with `git fetch upstream <tag>` or `git fetch upstream pull/<n>/head`.

## Baseline (checked 2026-12-11)

| | Commit |
|---|---|
| PSG main | `78844391` (v0.20.3) |
| PSG beta | `cbfd3431` |
| Merge base with upstream | `d2916dec` (2026-11-10) |
| Upstream v0.21.0 / v0.22.0 / v0.23.0 / v0.23.1 / v0.23.2 | `0ca2c549` / `ac140f80` / `1a9af03b` / `b4ac3696` / `1955e563` |
| Upstream main | `d1a2e37b` |

Upstream v0.23.2 is 5,654 commits past the merge base. A wholesale merge is not practical, so
changes are reviewed and ported subsystem by subsystem.

Status values:

- **in beta**: already present on beta, from an earlier sync (#24, #38, #46) or under another SHA.
- **ported**: taken in the named pull request, with the upstream author kept.
- **not affected**: the bug comes from upstream code that PSG PDF does not have. Where useful,
  the upstream regression test is ported to confirm this.
- **not needed**: the upstream test passes on PSG PDF without the change.
- **pending**: reviewed, not taken yet. The reason is noted.

## Dependencies and advisories

| Upstream | Change | Status |
|---|---|---|
| #9602 `deb20c39` | p521 0.14.1, ecdsa 0.17.1, elliptic-curve 0.14.3, serde 1.0.230 (RUSTSEC-2026-0662, yanked serde) | in beta (#66, merged 2026-12-11) |
| upstream main lockfile | serde_json 1.0.157, url 2.5.9, curve25519-dalek 5.1.0, crypto-bigint 0.7.11, ctutils 0.4.8 and three yanked crates (RUSTSEC-2026-0592, -0620, -0649, -0650, -0659) | in beta (#66, merged 2026-12-11). Every version and checksum matches upstream main |

## v0.23.0 → v0.23.2 (P0 review)

| Upstream | Author | Change | Status |
|---|---|---|---|
| `561823dbc` | Terra854 | Form text kept across consecutive fields (upstream #8953) | not affected. Tests ported in #67 |
| `82abf52b1` | FredApps | Field draft kept when the background is clicked | not affected. Test adapted in #67 |
| `ffad2d845` | (Codex) | Edited paragraph committed on a blank-page press | not affected. Test ported in #67 |
| `dbfb847f0` `548d0c005` `3cc8358c3` `afc03de2e` | austin62jake | Windows: GPUs that wgpu reaches only through OpenGL start with eframe's OpenGL renderer (upstream #4134) | ported: #68 |
| `a9653efb7` | (Codex) | GL recovery when `WGPU_POWER_PREF` is set | ported: #68 (Windows backend part; the first-UI-pass timing is left out, PSG has no start-up timer) |
| `3c5cde9c5` | (Codex) | Native window framing for OpenGL on Windows 10 (input offset under a borderless window) | not affected: PSG PDF keeps the native Windows frame (`native_options`, `integrated` is macOS only) |
| `68ae16d39` | Martin Ball | Installer: drop the PowerShell association-notify action that Defender flags | not affected: PSG's MSI has no custom actions |
| `bd4121219` | quincy-jc | Form artwork whose BBox names other corners (upstream #8903) | ported: #69 |
| `13bea010c` | Dylan M. Taylor | Tolerant Extended XMP scanner for JPEG import (upstream #7953) | not needed: its tests pass on beta unchanged |
| `00890079c` `d247df59c` | (Codex) | Font resources scoped to their page; bidi and subset-font fixes for added text in a chosen PDF font | not affected: both fix upstream's "selected PDF font" for added text (`draw_selected_shaped`), which PSG PDF does not have |
| `79e74cf87` | (Codex) | Drawn signature keeps its orientation and proportions in PDF ink | not affected: upstream's signature pad changed to screen coordinates first. PSG PDF's pad still stores y-up points scaled by the pad width, which is what `signature_at` reads |
| `bde98cec5` | (Codex) | Zoom anchoring and floating scrollbars | not taken: the fix is a craft-libs framework revision bump (3837e0b6, 30 crates); PSG pins its own craft-libs revisions and egui fork, so it would come only with a planned craft-libs upgrade |
| `071165878` | (Codex) | Organize thumbnails refresh after a change | not affected: fixes `canvas/pictures.rs`, which PSG PDF does not have |
| `dfda6973e` | FredApps | Add Text draft kept when the selected font refuses it | not affected: depends on custom fonts for added text (`e2c480a16`), which PSG PDF does not have |

The other commits in `v0.23.0..v0.23.2` are mostly UI layout, tests and CI. They will be reviewed
with the UI and CI phases.

## Print and colour

| Upstream | Author | Change | Status |
|---|---|---|---|
| #7031 `72c607fc4` | Ken Mantle | An RGB colour in an isolated DeviceCMYK group blends in CMYK, as its ink | in beta (#24) |
| #6853 `d749fd806` | Ken Mantle | App-managed print colour: printed pictures converted into a printer's RGB or grey ICC profile; `print_color_profiles` | ported: #74 (adds `craft-cms`, two CC0 profiles recorded as bundled assets and mapped to `licenses/CC0-1.0.txt`) |
| #2672 `e317ccae4`, as revised on upstream main `e56494bf` | MaxFairwinds; later upstream revisions | CUPS: the printer's own papers and default paper read from the queue's PPD; a job on one of them, or on a standard size the PPD lists, names the PPD's media keyword; a non-finite or non-positive page size is refused when laying out | in review (Round 03-a; PSG keeps its `PSG-PDF` job-owner fallback) |

## Fixes listed on 2026-11-20 (after upstream `efd26556`)

Rechecked against beta on 2026-12-11:

- **in beta:** `febd6dc2b` `d5bcb4109` (as `4d1ba421d`) `6da8fa27e` `5aae9dbae` `b50a17f71`
  `f8197e29c` `0bb5fcca9` `9892160ed` `cc0edc29d` `351650858` `2251a75cc` `79b76e609` `7895411b0`
  `f435c182d` `df3f58d8b` `c4e174675` `006e79b5a` `8ad5f0d02`.
- **not needed:** `13bea010c` (see above).

## Not taken without a separate decision

- Upstream release, nightly and Flatpak OCI publishing (for example #9626), upstream CI, brand
  assets and trademarks.
- craft-libs cutover refactors, unless a fix depends on one.
- Upstream website links. PSG PDF links only PSG's own sites.

### Phase 04: engine fidelity (2026-12-11)

| Upstream | Author | What | Status |
|---|---|---|---|
| #3243 `885978a7b` | FredApps (merger) | Text extraction drops a glyph a later pass redraws at the same place (#3173) | ported: #76 |
| #3722 `3e31bdede` | FredApps (merger) | Character spacing is not a word gap in Chinese (#3713) | ported: #76 |
| #3242 `bd65e37b7` | FredApps (merger) | Blank glyphs in overprinted numbers; gaps beside taller glyphs (#3172) | ported: #76 |
| #4538 `d492d8890` | FredApps (merger) | XFA form saved with its pages is laid out when it requires dynamic rendering, unless signed | ported: #76 (`crate::xml` alias replaced by `roxmltree`) |
