# 02 — Interface state checklist

Every screen has to behave in each of these states. "Covered" means an automated test drives
the app in that state today; "Not covered" is a gap, not a known defect.

| State | Covered by | Notes |
|---|---|---|
| No document open | `click_sweep` (#105), all commands and every Home control | |
| One document, with an edit | `click_sweep` | |
| Two documents open | `click_sweep` | |
| Unsaved changes, then close or quit | existing `it` tests (`recovery`, `reload`, `ui`, …) | Quit is not pressed by the sweep |
| Document closed while its dialog is open | `click_sweep::closing_the_document_under_an_open_dialog…` | |
| Encrypted, opened with the user password, printing only | `click_sweep::no_command_changes_a_document_whose_security_forbids_it` | No command marked it changed |
| Password-protected, not yet unlocked | Not covered | UI-05 follow-up |
| Damaged or truncated PDF | Engine fuzz and repair tests; not the UI | UI-05 follow-up |
| Very large document (thousands of pages) | Not covered | UI-06 |
| A long task running (OCR, export, print) when the user clicks elsewhere | Partly: print job states in #103/#104 | UI-05 follow-up |
| A dialog open, then the command palette | `frame_guard` closes both on a panic; no test of the normal path | UI-05 |
| Dark theme | `it::theme`, `it::theme_button`, `it::ui` | The sweep runs in the light theme only; UI-09 |
| Right-to-left language | `bidi` and `i18n` tests | UI-10 |
| Display scale 100 / 125 / 150 / 200 % | Not covered | UI-08 |
| Keyboard only (Tab, Enter, Escape, shortcuts) | Escape is pressed after every sweep step; no Tab-order test | UI-13 |
| Screen reader names | The sweep reads AccessKit roles and labels, and skips unnamed controls | UI-13 lists unnamed controls |
| Right-click context menus | Not covered | UI-05 follow-up |
| Drag and drop (files, pages, thumbnails) | `it::organize_drag` for page thumbnails | Files dropped on the window are not covered; UI-05 follow-up |
| Real GPU, real system file dialog, real printer | Not covered here; headless Linux only | Needs a manual pass per platform |
