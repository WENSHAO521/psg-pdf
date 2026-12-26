# Round 00 · 04 Upstream migration matrix

Part of the [Round 00 baseline](README.md). Upstream was read on 2026-12-15 with `git ls-remote`
and a blobless clone of storytold/pdfcraft; crates.io versions from its public API. This page
continues [upstream-integration.md](../../upstream-integration.md) and
[upstream-migration-log.md](../../upstream-migration-log.md); it does not replace them.

## 1. Where the two projects stand

| Item | Value |
|---|---|
| Common ancestor | `d2916dec` (2026-11-10), also `changelog-base` in `CHANGELOG.md` |
| PSG main / beta | `c7a6051a0` v0.21.0 / `9c6467fa2`; 344 commits past the ancestor |
| Upstream main | `e56494bf`, 2026-12-14; 2,056 commits past the ancestor |
| Latest upstream stable tag | v0.23.2 (nightlies tagged `v0.23.2-nightly.*` up to 2026-12-14) |
| Upstream workspace version on main | 0.23.1 |
| Tag clash | PSG's `v0.21.0` tag and upstream's `v0.21.0` tag have the same name and different commits. Fetch upstream tags into their own namespace (`refs/tags/upstream/*`), never into `refs/tags`. |

`docs/upstream-integration.md` still names PSG production as v0.20.3 and upstream main as
`d1a2e37b`; both are out of date.

## 2. Dependency pins compared

| Dependency | PSG | Upstream main | Latest published | Action |
|---|---|---|---|---|
| hayro, hayro-interpret, -syntax, -jbig2, -cmap, -postscript | Vendored copies of 0.7.x with about 160 numbered patches | Moved into **craft-libs at `9888a585`** (one shared, patched copy) | hayro 0.10.0 (2026-12-07) | Decide by ADR whether PSG follows upstream into craft-libs (likely) or keeps its own vendor tree. Diff the two patch sets first. |
| lopdf | Vendored 0.45 | Vendored 0.45 (`vendor/lopdf`) | 0.48.0 | Same as upstream; no action now. |
| vello_cpu / vello_common | Vendored 0.0.8 | (through the craft-libs hayro) | 0.5.0 | Follows the hayro decision. |
| egui / eframe | storytold/egui fork `725a39fc` (0.37) | storytold/egui fork `f5025284` | egui 0.38.0 | Move with the craft-libs upgrade. |
| winit | storytold/winit fork `a517b384` | storytold/winit fork `0dfcec0e` | 0.30.13 / 0.31.0-beta.5 | Move with the egui fork. |
| craft-libs | Five revs (`787a7a0f`, `60ede999`, `b8eaa8e2`, `fd5e2fef`, vendored `1b34eba4`) | One rev `9888a585` for everything, including `craft-print` and a new umbrella `craft` crate | main `c2d1da78` | One-rev upgrade is its own PR (AGENTS.md rule 10); it unblocks upstream UI work. |
| craft-print | Vendored from `60ede999` to pin winprint `f084d353` | From craft-libs `9888a585` | — | Check whether `9888a585` still needs the vendor copy; if not, drop it (keep PSG's job-name patch, see §3). |
| winprint.rs | `f084d353` and `64e7afd4` (gdi) | — | main `f014b8b1`, tag v0.2.1 | Review the commits between `f084d353` and `f014b8b1` for timeout and completion fixes (debt P6). |
| craft-update | Vendored `1b34eba4` with PSG signature, app id and beta-channel patches | craft-libs | — | **Keep vendored**: the PSG update signature check is product-critical. |
| craft-docx | Vendored `b8eaa8e2` with the Jiff date patch | craft-libs | — | Re-check whether upstream has dropped chrono; if so, unvendor. |
| edit-session | Vendored 0.1.0-alpha.2 | — | 1.0.0 | Evaluate the stable release in Round 02. |

## 3. Printing changes upstream since the ancestor

The upstream history is squashed into large merge commits, so this is read from the file diff
(`git diff d2916dec e56494bf -- crates/print`) and the upstream commit subjects.

| Upstream change | In PSG? | Plan |
|---|---|---|
| App-managed print colour (`colour.rs`, #6853) | Yes, #74 | — |
| **CUPS papers from the queue's PPD**: `printer_papers` and the default paper on macOS and Linux, jobs fed the PPD's own media keyword (`cups_paper_info`, `ppd_papers_in`, `with_ppd_media`, `queue_of`, `read_ppd`) | **No** | Port in Round 03 (fixes debt P3). Keep PSG's `PSG-PDF` job-owner fallback string. |
| Print marks and bleeds (#7158) | No (parity `print.print-marks-bleeds` planned) | Port in Round 05 after reading its tests. |
| Print remembers Reverse per printer (#9031) | No | Round 04, with named presets. |
| CUPS told how marked sheets run (`doc_print` marks, #9135) | No | Round 03, small. |
| Faster preparation of large scans for Windows printing (#9161) | No | Round 03, after reading the change. |
| Image dimensions inside forms reported to print readiness (#7742) | No | Round 05. |
| Printer-marks fit checked before printing; low-resolution-only documents refuse marks | No | Round 05. |
| Print dialog: printer search, Print disabled when the range names no page | Partly (PSG has printer search) | Round 04. |

## 4. Security fixes upstream

| Advisory | Upstream | PSG |
|---|---|---|
| RUSTSEC-2026-0662 (p521, ecdsa) | #9602 | In beta (#66) |
| RUSTSEC-2026-0592 (url) | #8092 | In beta (#66) |
| RUSTSEC-2026-0620 (curve25519-dalek) | #8671 | In beta (#66) |
| RUSTSEC-2026-0650 (serde_json) | lockfile update | In beta (#66) |
| RUSTSEC-2026-0543 (chrono unmaintained) | ignored in deny.toml | chrono no longer in PSG's lock; the ignore is dead |
| RUSTSEC-2023-0071 (rsa, Marvin) | — | Still on 0.10.0-rc.18; 0.10.0 fixes it |
| RUSTSEC-2026-0386 (tokio, unsound) | — | Still on 1.53.1; 1.53.3 fixes it |

## 5. Rules for each port

Carried over from `docs/upstream-integration.md` and the plan:

1. One subsystem per PR into `beta`, with the upstream commit or PR in the description and the
   upstream author credited.
2. Never overwrite PSG identity (app id, MSI UpgradeCode, asset stem, update signing, `PSG-PDF`
   job owner, brand strings).
3. Bring the upstream tests with the code, and show they fail without it where possible.
4. Record the result in `docs/upstream-migration-log.md` (one fragment per change).
