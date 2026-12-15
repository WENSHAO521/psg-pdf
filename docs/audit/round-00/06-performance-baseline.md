# Round 00 · 06 — Build and test baseline

Commit: `beta` `9c6467fa2` (tree identical to `main` `c7a6051a0`, v0.21.0), 2026-12-15.
Machine: Linux container, 4 cores, 15 GiB RAM, rustc 1.97 (workspace minimum 1.95), cold
cargo registry and git caches, debug profile. No GPU, no CUPS, no CJK fonts installed, run as
root, and `CRAFT_I18N_DIR` not set. CI differs on each of those points, so the results below
are a baseline for this kind of machine, not a replacement for CI.

## Build

| Command | Result | Wall time |
|---|---|---|
| `cargo test --workspace --no-run` (cold) | ok | 1,111 s (about 18.5 min) |
| `cargo test --workspace --no-fail-fast` (after the build) | 143 test binaries ran | 219 s |
| `target/` after both | 17 GiB | |

Build warnings: three unused `[patch]` entries for the storytold egui fork (`egui_demo_lib`,
`egui_inspection`, `egui_system_font_provider`) and one unused import in vendored
`hayro-interpret` (`src/font/mod.rs:27`).

## Tests

**10,219 passed, 47 failed, 18 ignored.** Every failure traces to the machine, not the code:

| Cause on this machine | Failing tests | Where |
|---|---|---|
| No GPU adapter, so `egui_kittest` cannot create a wgpu render state for snapshot tests (44 panics), and no CJK font installed, so typing Japanese stops at `No glyph for "か"` (3 panics) | 45 | `pdfcraft-ui-egui`: `tests/it` (canvas, comments, content, editing, view, fill & sign…), `page_shadows`, `play`, one lib test |
| Running as root, so a read-only folder still accepts a file (the test says so itself) | 1 | `pdfcraft-automation` `tests/it/batch_failures.rs:75` |
| Built without the craft-i18n catalogs, so only English is offered | 1 | `pdfcraft-ui-egui` `src/i18n.rs:783` |

Failing binaries: `pdfcraft-automation --test it` (452 passed, 1 failed),
`pdfcraft-ui-egui --lib` (1,045 / 2), `--test it` (1,881 / 42), `--test page_shadows` (6 / 1),
`--test play` (0 / 1). Full log: `logs/test-run.log` in the Round 00 output folder.

One small test-hygiene point: `picker_lists_english_first_then_names_alphabetically` fails
outright without the catalogs, while the module next to it prints a "skipped" notice in the same
situation. Making it skip the same way is a candidate for a small PR; it does not change
behaviour.

## Gates

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | ok |
| `cargo xtask layers` | ok: 45 crates, no layering violations |
| `cargo xtask assets` | ok: 253 repository assets, 9 bundled by dependencies, 22 fetched at build time |
| `cargo xtask parity` | ok; 103 shipped features have no automation tool yet |
| `cargo deny --locked check` | ok (see [05](05-security-licence-audit.md)) |
| `cargo audit` | 1 vulnerability (rsa), 5 warnings (see [05](05-security-licence-audit.md)) |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | ok (120 s after the test build) |

## Not measured yet

- Render, open and print timings on a document corpus (`cargo xtask check` needs the corpus
  and the oracle tools). Planned with Round 03-e, which moves print building off the GUI
  thread and needs a before/after number.
- Memory use of print-as-image on a long document (debt P8).
- Any test on Windows or macOS, and any print on a real printer.
