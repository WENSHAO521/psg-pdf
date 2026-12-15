# Round 00 · 05 Security and licence audit

Part of the [Round 00 baseline](README.md). Run on 2026-12-15 against `Cargo.lock` at beta
`9c6467fa2`, with cargo-deny 0.22.3 and cargo-audit 0.23.0 and the RustSec database of that day.
No private security advisory exists on the repository; this page contains nothing that needs one
(every item is a public RustSec advisory or a documentation gap).

## 1. What ran

| Check | Result |
|---|---|
| `cargo deny --locked check` | Exit 0: advisories ok, bans ok, licences ok, sources ok. Five "advisory not detected" warnings for ignores that no longer match. |
| `cargo audit -f Cargo.lock` | Exit 1: **one vulnerability**, five warnings (below). cargo-audit does not read `deny.toml`. |
| `cargo xtask assets`, `cargo xtask license-check` | See the [test baseline](06-performance-baseline.md). |

## 2. Advisories

| Advisory | Crate | Kind | Reach | Fix | Proposed action |
|---|---|---|---|---|---|
| RUSTSEC-2023-0071 | rsa 0.10.0-rc.18 | Timing side channel (Marvin) | `pdfcraft-sign`, signature **verification** only (ADR-0009), so private-key timing is not exposed | rsa 0.10.0 (stable, released 2026-11) | Upgrade and drop the ignore: own PR, signature tests must pass |
| RUSTSEC-2026-0386 | tokio 1.53.1 | Unsound (`AsyncFd::new`) | Through `wasm-bindgen-futures`; not flagged by cargo-deny | tokio ≥ 1.53.3 (1.54.2 current) | `cargo update -p tokio`: own PR |
| RUSTSEC-2024-0370 | proc-macro-error 1.0.4 | Unmaintained | Windows build only, compile time (winprint's `fmt-derive`) | None | Keep the ignore |
| RUSTSEC-2026-0370/0371/0372 | zvariant, zbus_names, zvariant_derive | Unmaintained | Linux accessibility stack (accesskit) | zbus 6 absorbs them, once accesskit moves | Keep the ignores; revisit with accesskit |
| RUSTSEC-2026-0543 | chrono | Unmaintained | **chrono is no longer in the lock** | — | Delete the dead ignore |

Why cargo-deny passes while cargo-audit fails: the rsa advisory is ignored on purpose in
`deny.toml`, and cargo-deny did not report the tokio advisory at all (likely its default scope for
unsound advisories; not confirmed). Round 14's acceptance should run both tools.

## 3. Licences

- `cargo deny` licence check passes against the allow-list in `deny.toml`.
- **`webpki-root-certs` (CDLA-Permissive-2.0)**: the exception's reason names reqwest, which is not
  in the lock. The crate comes from `ureq` → `rustls-platform-verifier`, used at run time by the
  updater and the UI, so the data may ship in the binary. Check per target and, if it ships, add
  its notice to `NOTICE`.
- **`NOTICE`** lists hayro and hayro-interpret as the only vendored code and calls hayro and lopdf
  "via crates.io". Seven vendored crates are missing from it: hayro-syntax, hayro-jbig2,
  hayro-cmap, hayro-postscript, lopdf (MIT; its copyright line is not reproduced), vello_common,
  vello_cpu, plus craft-update and craft-print. Each `vendor/*` directory does carry its upstream
  licence file, so the gap is in the notice, not the source.
- `ATTRIBUTION.toml` records 253 assets, 22 fetched assets, 9 bundled and 5 build inputs.
- Asset policy (`AGENTS.md` §1) is enforced by `cargo xtask assets`; no asset was added in Round 00.

## 4. Supply chain

- Every git dependency is pinned to a commit and on `deny.toml`'s allow-git list.
- **Name collision on crates.io**: `craft-ui`, `craft-quit`, `craft-cms` and `craft-print` exist on
  crates.io at 1.4.7 from an unrelated project. PSG's specs use `git = …, version = "0.1.0"`, which
  cannot resolve to those. Never drop the `git` key or publish these names.
- **CI runs a third-party workflow at a moving ref**: the Check job calls
  `storytold/craft-common-actions/.github/workflows/gate.yml@main`
  (`.github/workflows/build.yaml:124`). Any change upstream lands in PSG's CI without a PR here.
  Pinning it to a commit is a workflow change, so it needs its own PR and the owner's review.
- 52 crates appear in more than one version (61 extra versions), hidden by
  `multiple-versions = "allow"`. The largest: three skrifa/read-fonts versions (renderer vs the rest
  of the app, so glyph lookup can differ), three vello versions, four hashbrown.

## 5. Application security observations

These come from reading the code, not from a penetration test.

| Area | Observation |
|---|---|
| Hostile PDFs | Workspace forbids `unsafe`; panicking shortcuts are denied by clippy; page rendering runs under `catch_unwind`; the renderer and parsers carry allocation and recursion limits. Five `unimplemented!` sites remain in vendored hayro/vello code. |
| Automation / MCP | Opt-in only; control channel on loopback with a per-launch token in an owner-only file. AGENTS.md rule 18 says `mcp` MUST refuse to start without `--automation-read-root` and `--automation-write-root`, but the code does not enforce it: `AutomationRoots::new` returns no roots when both are omitted (`crates/automation/src/file_access.rs:70`) and `mcp` then serves without confinement (`apps/pdfcraft-cli/src/run.rs:164`). Tracked as D10. |
| AI keys | Stored in the system keychain; errors that echo a key are scrubbed (#79). Consent is asked before text leaves the computer (`translate/src/tests.rs`). |
| OCR models | Hash checked when fetched, **not** when loaded by the desktop app (`crates/ocr/src/ocrs.rs:140`), including a model found through `$PDFCRAFT_MODELS`. |
| Updates | The vendored craft-update verifies an Ed25519 signature over `SHA256SUMS.txt` (PSG patch). |
| Redaction | Removes content and verifies the result (75 verification tests); vertical text is refused rather than half-redacted. |
| Printing | CUPS queue names are validated before use as `lpoptions` arguments; `lp` is fed through stdin (no temp file). Windows writes the job to a private temp folder removed after the job. |

## 6. Follow-up PRs (each its own branch)

1. `fix(deps)`: rsa 0.10.0 and tokio ≥ 1.53.3; remove the rsa and chrono ignores.
2. `docs(licences)`: `NOTICE` vendored list and the `webpki-root-certs` reason.
3. Round 12: OCR model hash check at load time.
