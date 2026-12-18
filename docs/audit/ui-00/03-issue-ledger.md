# 03 — Issue ledger

Fields follow the programme's template. "Source" is where the issue was found: code reading,
an automated test, or a user report. Platform is where it applies. Every entry was checked
against `beta` `b8b31a07d` (version 0.21.0 line).

Priorities: P0 stops work or loses data; P1 visible to most users; P2 inconsistency or
maintenance cost; P3 tidy-up.

| ID | P | Module | Status | Round |
|---|---|---|---|---|
| UI-001 | P2 | theme | Reproduced | UI-01 |
| UI-002 | P2 | theme, all screens | Fixed in UI-03 (in review) | UI-01, UI-03 |
| UI-003 | P3 | all screens | Fixed in UI-03 (in review) | UI-01, UI-03 |
| UI-004 | P2 | widgets | Reproduced | UI-02 |
| UI-005 | P3 | docs | Reproduced | UI-01 |
| UI-006 | P2 | theme | Reproduced | UI-01 |
| UI-007 | P2 | theme, accessibility | Planned (not reproduced) | UI-13 |
| UI-008 | P0 if confirmed | interaction | Blocked (needs the report's details) | UI-05 |
| UI-009 | — | gating | Verified, In Review #105 | UI-05 |
| UI-010 | — | dialog lifecycle | Verified, In Review #105 | UI-05 |
| UI-011 | P3 | tests | Reproduced | UI-14 |
| UI-012 | — | brand | Owned by Round 01 | UI-11 |
| UI-013 | P2 | tests | Planned | UI-05 |

## UI-001 — Two egui styles that disagree

- **Source:** code reading. **Platform:** all.
- **Actual:** `ui-egui` builds its own egui style in `theme::apply`
  (`crates/ui-egui/src/theme.rs:464`) with literal values. `psg-desktop-ui` has a second one,
  `style::apply` (`crates/desktop-ui/src/style.rs:96`), built from the `psg-brand` tokens.
  The shipping app calls only the first; the second is now used by no product.
- **Expected:** one style, built from the tokens, used by every product.
- **Root cause:** the shared style was written for the academic app; the PDF app kept its
  older style when the shared one arrived.
- **Fix:** make `theme::apply` take every value from the tokens (adding a named token where
  the Paper look needs one) and delete or forward the second implementation. Keep the
  rendered result the same; pin it with a test that compares the egui style to the tokens.

## UI-002 — Type sizes off the scale

- **Source:** code reading. **Platform:** all.
- **Actual:** the token scale is 12 / 13 / 15 / 20 / 28 (`psg_brand::text`). `theme::apply`
  sets Small 11 and Heading 17. Outside the theme there are 340 literal text sizes; besides
  13 (69) and 12 (49) there are 12.5 (37), 11.5 (26), 11 (26), 13.5 (9), 10.5 (8) and 9.5
  (6), none of which are on the scale. 18 (52) is mostly icon glyph size.
- **Expected:** text uses the named scale; icons use a named icon size.
- **Fix:** UI-01 adds the missing named sizes the Paper look really uses (for example a
  caption size), UI-03 moves the call sites over, screen by screen, checking each by eye.
- **Done (UI-03):** 297 call sites take a role from `theme::size`. Half sizes went towards body
  text (11.5 → 12, 12.5 → 13, 13.5 → 13, 10.5 → 11, 9.5 → 10, 15.5 → 15). Dialog titles were 16,
  17 or 18 (most were 18, not icon glyphs as read above) and are now all 17, egui's Heading;
  14 → 15, 22 → 20, 30 → 28. Text drawn as a picture of the page keeps the page's size. The
  print dialog's own file is left to the print work (UI-07). A test now fails on a font built with
  a number of its own. 40 screens were rendered before and after in both themes.

## UI-003 — Literal radii and colours outside the theme

- **Source:** code reading. **Platform:** all.
- **Actual:** 147 `CornerRadius::same(N)` and 136 `Color32::from_rgb` outside `theme.rs`.
  Largest: `widgets.rs` 13 radii, `tools/forms_ui.rs` 10 radii and 7 colours,
  `dialogs/preferences.rs` 9 and 9, `canvas/page_input.rs` 8 and 8.
- **Expected:** chrome uses tokens. Some colours are content, not chrome (annotation colour
  swatches, form field highlight, measurement ink) and stay, listed as exceptions.
- **Fix:** UI-01 lists the exceptions; UI-03 moves the rest.
- **Status:** Fixed in UI-03 (in review). Every interface corner takes `theme::radius` (138
  places), and status text and chips take the tone colours. Colours that belong to the page or
  its marks stay, as listed in the design system.

## UI-004 — Two widget libraries

- **Source:** code reading. **Platform:** all.
- **Actual:** `psg-desktop-ui` has button, chip, card, banner, segmented, progress, nav item,
  toolbar, status bar and notice. `ui-egui` uses one of them (`button_large`, in
  `home.rs:118`) and draws everything else with its own `widgets.rs` (35 public functions:
  modal, mode pill, pill button, ghost button, search box, checkbox, radio, toast, progress
  notice, …).
- **Expected:** one component per concept, in the shared crate, with the states the spec asks
  for (normal, hover, pressed, focus, disabled, loading, error).
- **Fix:** UI-02, one component at a time, each with a kittest test of its states.

## UI-005 — The design-system doc describes a state that does not exist

- **Source:** code reading. **Platform:** docs.
- **Actual:** `docs/design-system.md:16` says "Nothing visual is maintained twice" and that
  both products draw through `psg-desktop-ui`. See UI-001 and UI-004.
- **Fix:** rewrite the doc in UI-01 to say what is true, and keep it true after UI-02.

## UI-006 — Stroke, shadow and spacing values differ from the tokens

- **Source:** code reading. **Platform:** all.
- **Actual:** compared with `style::apply`, `theme::apply` uses window shadow (0, 8, 28)
  against (0, 6, 24); popup shadow (0, 4, 16) against (0, 3, 12); button padding (10, 5)
  against (10, 4); no stroke on resting or hovered controls against a border and an accent
  stroke; `accent_soft` for text selection against `selected`; radii 10 and 8 as literals.
- **Expected:** these are deliberate parts of the Paper look and should stay, but as named
  tokens, so the two cannot drift again.
- **Fix:** UI-01. The visible result must not change; a style-equality test pins it.

## UI-007 — Keyboard focus may be hard to see (risk, not reproduced)

- **Source:** code reading. **Platform:** all.
- **Actual:** `style::apply` gives the `active` state a 2 px accent stroke, which is how egui
  draws keyboard focus. `theme::apply` leaves `active.bg_stroke` at egui's default and sets
  resting and hovered strokes to none. Whether focus is visible enough has not been checked on
  screen.
- **Next step:** UI-13 checks Tab through each screen and measures contrast. Not counted as a
  defect until then.

## UI-008 — The click error the user reported

- **Source:** user report ("点击后发生内部错误"). **Platform:** unknown.
- **Actual:** not reproduced. See [04-click-sweep.md](04-click-sweep.md): every command in
  three states, every control on Home, in each workspace, in every dialog and in every tool
  panel, and the file-picking commands with real files. No internal error and no panic.
- **Needs:** which feature was clicked, on which platform (Windows, macOS, Linux), and the
  exact text of the message. With that, the sweep is extended to that path and the fix lands
  with a regression test.
- **Status:** Blocked on those details. The sweep is in PR #105 so any regression that a
  headless run can reach fails CI.

## UI-009 — Permissions are enforced at every entry point

- **Source:** automated test. **Platform:** all.
- **Actual:** on an AES-256 document that allows only printing, opened with the empty user
  password, none of the 226 commands marked the document changed. With every permission
  allowed, the same test finds 10 commands that change it, so the test is live.
- **Status:** Verified; kept as a test in #105.

## UI-010 — Closing a document under an open dialog

- **Source:** automated test. **Platform:** all.
- **Actual:** for every command that opens a dialog with two documents open, closing the
  document under it caused no internal error.
- **Status:** Verified; kept as a test in #105.

## UI-011 — GPU tests fail without a graphics adapter

- **Source:** test run. **Platform:** headless Linux.
- **Actual:** tests that render through wgpu fail with no adapter. Round 00 recorded this
  (`docs/audit/round-00/06-performance-baseline.md`). The click sweep does not need a GPU.
- **Fix:** UI-14 decides between a software adapter in CI and marking those tests as needing
  a GPU in the test name, without skipping them silently.

## UI-012 — The interface still says Pagewise

- Owned by the Round 01 rename to Panopage in the printing and platform thread. UI-11 only
  checks that the interface picks up the new name everywhere once that lands.

## UI-013 — What the sweep cannot reach yet

- **Source:** gap analysis. **Platform:** all.
- Not covered: right-click context menus, files dropped on the window, shortcuts pressed as
  keys (the sweep calls the command directly), a password-protected document before it is
  unlocked, a damaged PDF opened from the UI, long tasks running while the user clicks, and
  anything that needs a real GPU, a system file dialog or a printer.
- **Fix:** extend the sweep in UI-05, one gap per test.
