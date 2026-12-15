# 04 — Click error sweep

The user reported that clicking in the app sometimes shows an internal error. Before fixing
anything, this round tried to reproduce it by pressing everything the app offers.

## How

`crates/ui-egui/tests/it/click_sweep.rs` (PR #105) runs the real `PdfCraftApp` in an
`egui_kittest` harness at 1400 × 900, in English, with the file picker and save dialog
answered by the test. A press counts as failed when it leaves the notice "…an internal
error stopped it…" or when a panic is recorded, even one the guard caught.

After each press the test runs up to four frames, presses Escape and runs two more, so a
failure that only shows on the next frame, or when a dialog closes, is still caught.

Not pressed: controls whose label starts with Print, Send to printer, Check for updates,
Download, Install, Restart, Quit or Exit, because they leave the process or reach the network
or a printer. `create.clipboard` is skipped because it needs the system clipboard.

## What was pressed

Counts marked "not counted" were not logged on the final run.

| Test | Scope | Presses | Internal errors |
|---|---|---|---|
| Every command | 226 commands × no document, one edited document, two documents | 678 | 0 |
| Close under a dialog | every command that opens a dialog, then File › Close | one per dialog | 0 |
| Home and workspaces | every enabled control on Home and in the 8 workspaces | not counted | 0 |
| Dialogs | every enabled control in each of ~54 dialogs | ~3,700 | 0 |
| Tool panels | 61 tools in All tools, and every control each panel adds | 61 + ~650 | 0 |
| Commands that pick files | 18 commands given a real PDF and PNG, with and without a document, then their dialogs | not counted | 0 |
| Restricted document | 226 commands, then Enter, on a print-only encrypted document | 226 | 0, and no change |

Run time: about 4 minutes on Linux, no GPU, `cargo test -p pdfcraft-ui-egui --test it click_sweep::`.

## Does it catch anything?

Two throwaway edits, reverted before committing:

- A `panic!` when the Word count dialog's "Current page only" box is ticked. The dialog test
  failed with `file.word_count: CheckBox "Current page only" #0: That didn't work: an internal
  error stopped it (sweep probe)`.
- The restricted document given every permission. The restricted test listed ten commands
  that changed it, among them page.cut, page.rotate, bookmark.add, protect.remove and
  a11y.autotag.

## What it means

No click that a headless run can reach ends in an internal error on this commit. The reported
error is likely on a path this run does not reach (see UI-013 in the ledger): a platform file
dialog, the GPU renderer, a damaged or very large file, a right-click menu, a drop, or a task
still running. It needs the feature, the platform and the message text to go further.
