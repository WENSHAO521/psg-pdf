# UI-00 — Interface audit of Panopage (Pagewise)

Audit of the desktop interface (`crates/ui-egui`, `crates/desktop-ui`, `crates/brand`) as it
is on `beta` `b8b31a07d`, taken on 2026-12-15. It opens the UI/UX unification and interaction
reliability programme (rounds UI-00 to UI-15). Every claim points at a file, a line, a command
or a test. Where the docs and the code disagree, the code wins.

| File | What it holds |
|---|---|
| [01-inventory.md](01-inventory.md) | Workspaces, dialogs, the 226 registered commands and how each entry point reaches them |
| [02-state-checklist.md](02-state-checklist.md) | The states every screen has to survive, and which are covered by an automated test |
| [03-issue-ledger.md](03-issue-ledger.md) | Every issue found, with priority, status, root cause and the round that takes it |
| [04-click-sweep.md](04-click-sweep.md) | How the click errors were hunted, what was pressed and what was found |

This round changes no shipping code. The click sweep it ran is kept as a regression test in
its own PR (#105).

Status words: Planned / Reproduced / In Development / In Review / Verified / Merged /
Released / Blocked. A risk that was not reproduced is never listed as a confirmed defect.

## Summary

1. **Click errors.** More than 5,000 presses across every command, workspace, dialog, tool panel
   and file-picking command, in three document states, produced no internal error and no
   panic on Linux without a GPU. The user-reported click error is therefore not reproduced
   yet; it needs the function, platform and message text (UI-008).
2. **Permissions.** On a document that allows only printing, none of the 226 commands marked
   the document changed. Command gating is already one function for every entry point.
3. **Design system.** The tokens exist (`psg-brand`) but the shipping app does not use them:
   `ui-egui` keeps its own egui style with values that differ from the tokens, its own widget
   set, and about 620 literal sizes, radii and colours. The design-system doc says the
   opposite. This is the main work of UI-01 to UI-03.
