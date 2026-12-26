# 03 — Issue ledger

Fields follow the programme's template. "Source" is where the issue was found: code reading,
an automated test, or a user report. Platform is where it applies. Every entry was checked
against `beta` `b8b31a07d` (version 0.21.0 line).

Priorities: P0 stops work or loses data; P1 visible to most users; P2 inconsistency or
maintenance cost; P3 tidy-up.

| ID | P | Module | Status | Round |
|---|---|---|---|---|
| UI-001 | P2 | theme | Merged (#110, #118) | UI-01, UI-02 |
| UI-002 | P2 | theme, all screens | Merged (#122) | UI-01, UI-03 |
| UI-003 | P3 | all screens | Merged (#123) | UI-01, UI-03 |
| UI-004 | P2 | widgets | Merged (#118, #120, #121) | UI-02 |
| UI-005 | P3 | docs | Merged (#110) | UI-01 |
| UI-006 | P2 | theme | Merged (#110) | UI-01 |
| UI-007 | P2 | theme, accessibility | Verified (UI-02, UI-13) | UI-13 |
| UI-008 | P0 if confirmed | interaction | Blocked (needs the report's details) | UI-05 |
| UI-009 | — | gating | Verified, test merged (#105) | UI-05 |
| UI-010 | — | dialog lifecycle | Verified, test merged (#105) | UI-05 |
| UI-011 | P3 | tests | Reproduced | UI-14 |
| UI-012 | — | brand | Owned by Round 01 | UI-11 |
| UI-013 | P2 | tests | Planned | UI-05 |
| UI-014 | P2 | frame, widgets | Merged (#125) | UI-04 |
| UI-015 | P2 | quick tools bar | Merged (#125) | UI-04 |
| UI-016 | P2 | sliders | Fixed in UI-04 (in review) | UI-04 |
| UI-017 | P3 | tab strip | Reproduced | UI-08 |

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
- **Status:** Merged in #123. Every interface corner takes `theme::radius` (138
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
- **Result (UI-13):** reproduced in part. UI-02 gave controls the shared 2-point focus ring in
  the accent (`style::focus_ring`), but on the dark theme the vermilion is 2.84:1 on a card, under
  3:1, and icon buttons and document tabs drew their own 1-point accent ring. Now the dark theme's
  ring is the vermilion lightened a little toward the text (3:1 or more on cards, panels and the
  bar), and icon buttons and tabs use the shared ring. Pinned by `desktop-ui`
  `an_unticked_toggles_outline_stands_out_in_both_themes`, which fails on the old dark ring.
  Closing a dialog now also gives the focus back to the control it came from (UI-042).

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
- **Status:** partly closed in the UI-05 extension (`tests/it/click_sweep.rs`), with no internal
  error found in any of these:
  - right-click menus on a document tab, the theme button, a page, a page thumbnail, the
    organize grid, a comment and a bookmark, every item pressed;
  - every command shortcut pressed as keys with no document, one and two documents open;
  - every command and every control with a password-protected document waiting for its
    password, and with a damaged document that was repaired when it opened;
  - every control in the windows of the long tasks (OCR, export, optimize, the action wizard,
    word count, printing), each pressed and followed at once by switching tabs and closing the
    document while the work may still run.
- **Still open:** files dropped on the window, and anything that needs a real GPU, a system file
  dialog or a printer.

## UI-014 — A greyed icon button says nothing on hover

- **Source:** UI-04 audit (a kittest sweep of the frame's greyed controls). **Platform:** all.
- **Actual:** with no document, the top bar's Print, Save and Document properties are greyed and
  show no tooltip at all, so an icon with no words gives no name and no reason. The status bar's
  Previous view and Next view do the same while there is no view history.
- **Expected:** the design system's rule: a disabled control says on hover what it is waiting for.
- **Root cause:** `icons::button` added its tooltip with `on_hover_text`, which egui shows only
  while the widget is enabled.
- **Fix:** an icon button shows its tooltip in both states; `icons::button_why` shows a reason
  in place of it when greyed (one tooltip, never two stacked). Print, Save and Document
  properties say "Open a document first", as running them does.
- **Test:** `frame_controls::every_greyed_control_says_something_on_hover` hovers every greyed
  control in the window with no document and with one;
  `the_document_buttons_say_a_document_is_needed`; `a_greyed_undo_shows_its_reason_once`.

## UI-015 — A moved quick tools bar has no way back

- **Source:** UI-04 audit. **Platform:** all.
- **Actual:** once the quick tools bar was dragged over the pages, docked or turned, the only way
  back to its starting place beside the pages was to drag it there by eye.
- **Expected:** the bar can always be taken off the pages and returned to where it starts.
- **Fix:** Default beside Stick to a side in the bar's settings (greyed while the bar is in its
  place), a double click on its grip and `hotbar-side=default` put it back; its tools and size
  stay. It reuses an interface string every language already has.
- **Test:** `frame_controls::picking_default_puts_a_moved_toolbar_back`,
  `a_double_click_on_the_grip_puts_a_docked_toolbar_back`, `automation_puts_a_moved_toolbar_back`.

## UI-016 — A slider on a card shows only its knob

- **Source:** UI-04 screenshots of the quick tools bar's settings. **Platform:** all; light theme.
- **Actual:** the Toolbar size slider showed a knob and no rail. egui paints the rail in the
  resting widget fill, which the shared style makes the field colour, white like the cards and
  popups the sliders sit on. The Pages panel had worked around it for its own slider; the comment
  style popups, the Fill & Sign font size popup and others had not.
- **Fix:** `widgets::slider` adds a slider with its rail in the outline colour, which stands off
  cards, popups and panels in both themes; every slider in the app goes through it.
- **Test:** `frame_controls::the_toolbar_size_slider_shows_its_rail` compares the rendered rail
  with the card in both themes; `theme::tests::sliders_draw_their_rail_through_the_shared_slider`
  fails on a slider added any other way.

## UI-017 — A scrolled tab strip cuts the first tab's name

- **Source:** UI-04 screenshots. **Platform:** all; narrow windows.
- **Actual:** at about 600 pt wide with two documents open, the strip scrolls the active tab to
  its centre, so the tab before it shows the end of its name only ("…cument…").
- **Expected:** the strip scrolls a whole tab at a time, so a name is never cut at its start.
- **Fix (UI-08):** once the strip scrolls, every tab is the same narrowest width (a short name
  too), the visible strip is a whole number of tabs wide, and the arrows and the active tab move
  it a whole tab at a time. A strip narrower than one tab narrows the tab to it, its name ending
  in "…". Mirrored strips use the same widths.
- **Test:** `window_layout::scrolled_tabs_are_never_cut_at_the_strip_edges` (700, 800 and 1000
  points, five long names; fails with the fix taken out).

## UI-018 — Square egui buttons beside the pills

- **Source:** UI-06 screenshots of the business screens. **Platform:** all.
- **Actual:** about 70 action buttons in panels and dialogs were egui's own square button (or a
  hand-made copy of the pill), beside the pill buttons of the same screen: New Action… beside
  Close and Start in the Action Wizard, Set to zero in Set Page Boxes, Calibrate and Apply scale
  in Measure objects, the signature, tag, form, protection, OCR review and print-dialog actions.
- **Fix:** every action in a panel or dialog is a `widgets::pill_button`
  (`pill_button_enabled` when it can be greyed); menu and list rows are `widgets::item_button`.
  clippy.toml disallows egui's `Ui::button` and `Ui::small_button`, so a new square button can't
  come back unnoticed.
- **Test:** clippy (`-D warnings`) on the workspace; the click sweeps press every one.

## UI-019 — Measure objects cuts off its common scales

- **Source:** UI-06 screenshots. **Platform:** all.
- **Actual:** in the Measure objects panel the Common scales list sat after the scale field on
  one line, past the panel's edge, which cut it off.
- **Fix:** the line wraps, so the list goes under the field when the panel is too narrow.
- **Test:** `panel_fit::every_side_panel_keeps_its_controls_inside_the_panel` opens every side
  panel a command opens and fails on a control that ends past the panel; it fails with this fix
  taken out.

## UI-020 — Mark as artifact runs past the Tags panel

- **Source:** the full test run with UI-018's pills. **Platform:** all.
- **Actual:** a pill that could be greyed was drawn in a child of its row, so a wrapping row
  could not move it to the next line; in the Tags panel Mark as artifact ran past the panel, over
  the right-hand rail, where a press missed it.
- **Fix:** `pill_button_enabled` draws in the row itself; the tag and compare panels' rows wrap.
- **Test:** `accessibility::tags_panel_marks_a_leaf_tag_as_an_artifact` presses it and failed
  before the fix.

## UI-021 — A planned tool can be pressed into a notice

- **Source:** UI-06 review of the tool panels. **Platform:** all.
- **Actual:** a tool that ships in a later milestone (Spreadsheet (.xlsx), PostScript / EPS,
  Timestamp, Preflight, Save as PDF/X and others) showed its milestone chip but could be pressed
  like a working tool; pressing it put up a notice naming the internal command, such as
  "`export.xlsx` ships in milestone M10". The Edit panel's planned rows did the same.
- **Fix:** a planned row is greyed, takes no press and no pointing hand, and says on hover which
  milestone ships it. The group panels and the Edit panel draw it so.
- **Test:** `screen_layout::a_planned_tool_is_greyed_and_does_nothing_when_pressed` checks every
  planned item of every group panel; it fails with the fix taken out.
- **Next:** Huayang asked (Dec 19) to look for each planned tool upstream and otherwise build it.

## UI-022 — The camera scan bar puts Cancel after its action

- **Source:** UI-06 footer audit. **Platform:** all.
- **Actual:** every dialog's footer puts Cancel before the main action (40 of them, checked); the
  camera scan bar over the page had Enhance page first and Cancel after it.
- **Fix:** Cancel first, Enhance page at the end of the row.
- **Test:** `screen_layout::cancel_comes_before_the_action_it_sits_beside` runs every command and
  fails where a button sits just before Cancel; it fails with the fix taken out.

## UI-023 — Print readiness put Close at the bottom left

- **Source:** UI-06 review of every dialog, light and dark. **Platform:** all.
- **Actual:** the print readiness report's only button, Close, sat under the left of the report,
  where every other dialog keeps its buttons at the right of its footer.
- **Fix:** Close sits at the right of a footer under the report.
- **Test:** `screen_layout::print_readiness_puts_close_at_the_right_of_its_footer`; it fails with
  the fix taken out.

## UI-024 — Bates numbering opened titled Add Header and Footer

- **Source:** UI-06 review of every dialog. **Platform:** all.
- **Actual:** Bates numbering shares the header and footer dialog and opened under its title, so
  the dialog did not say what it was for.
- **Fix:** opened as Bates numbering, the dialog is titled Bates numbering (an existing string);
  opened as Header and Footer it keeps its title.
- **Test:** `screen_layout::bates_numbering_is_called_bates_numbering`; it fails with the fix
  taken out.
- **Seen and left:** About still shows the Pagewise name (the Panopage rename, UI-11); section
  headings and label colons are not written the same way in every dialog, and making them so
  needs new strings and translations.

## UI-025 — Print ▸ Save as PDF built its PDF in the window

- **Source:** UI-07 review of the print dialog (left from print round 03-e). **Platform:** desktop.
- **Actual:** a print to a printer builds its print-ready PDF on a job of its own, with the
  progress card and Cancel; Save as PDF built it on the window's thread, so a long document,
  or one printed as images, held the window until the file was written, with no way to stop it.
- **Fix:** Save as PDF runs as a print job too: the card reads "Getting the print to Save as PDF
  ready…", Cancel stops the build and nothing is written, and the file is written once the job
  is done ("Saved the print-ready PDF to …"). A folder that isn't there is said at once, so the
  dialog stays open with its settings. Tests that ask for inline work still save at once. A
  Cancel accepted just as the build ends still writes nothing, and closing the window or Quit
  while a save is being built waits for it (the card's Cancel stops it), then goes ahead.
- **Test:** `print_ui::tests::save_as_pdf_is_built_away_from_the_window_and_cancel_writes_nothing`
  and `save_as_pdf_writes_the_file_when_its_job_is_done`; both fail with the build put back on
  the window's thread. `a_cancel_accepted_as_the_save_finishes_writes_nothing` and
  `quitting_waits_for_a_save_as_pdf_being_built` fail with their parts taken out. The integration tests that save through the dialog now wait for the job.

## UI-026 — The Print dialog ran past the window's edges

- **Source:** UI-07 renders of the print dialog at 1400, 900, 640 and 480 points wide, light and
  dark. **Platform:** all.
- **Actual:** with no printer installed, the note saying so sat on one line and widened the
  dialog from 820 to about 1040 points; on a window narrower than that, the dialog was centred
  off both edges, its title and labels cut off on the left. The settings and the preview stayed
  side by side however narrow the window was.
- **Fix:** the note wraps within the settings column. The dialog is 820 points wide, or the
  window's width less a margin; where that leaves no room for the preview beside the settings,
  the preview goes under them, inside the dialog's scrolling area.
- **Test:** `print::the_no_printers_note_keeps_to_the_settings_column` and
  `print::the_print_dialog_fits_a_narrow_window`; both fail with the fix taken out.
- **Left for UI-08:** at the 480-point minimum window the printer row (picker and Properties…)
  is still wider than the dialog; the settings rows need a narrow layout of their own, and the
  other wide dialogs (About, Preferences) the same width rule.

## UI-027 — Eight dialogs ran past an 800×600 window

- **Source:** UI-08 measurements of every dialog's card at 800×600 and 480×520, and renders at
  480, 800 and 1280 points wide, 100 % and 200 %. **Platform:** all.
- **Actual:** at 800×600, About, Preferences, Add Header and Footer, Bates numbering, Redaction
  properties, Watermark, Accessibility options and Document Properties (Advanced) ran past the
  window's edges: some were fixed at 780–900 points wide, and the tall ones were taller than the
  window with their buttons below its bottom edge.
- **Fix:** a dialog is as wide as it asks or the window's width less a margin, whichever is less;
  one taller than the window scrolls its body and buttons inside it. Preferences hides its
  section list where the cards would have less than their own width beside it, and the cards
  take the room. Redaction properties stacks its two columns, and Add Header and Footer puts
  its font and margin rows and its page-number rows one under the other, where the window is
  narrow. At 1400×900 these dialogs are pixel for pixel as before.
- **Test:** `window_layout::every_dialog_fits_an_800_by_600_window` (every command that opens a
  dialog) and `window_layout::a_dialog_taller_than_the_window_scrolls_and_keeps_its_buttons`;
  both fail with the fix taken out.
- **Fixed in UI-08 part 2:** at the 480×520 minimum window the 28 dialogs that still ran past
  it fit (UI-030).

## UI-028 — Document Properties cut its Advanced tab's last row

- **Source:** UI-08 renders at 1400×900. **Platform:** all.
- **Actual:** the rows scrolled in a box 460 points tall whatever the window's size, so the
  Advanced tab's last row (Repairs) was cut in half on a window with room to show it all.
- **Fix:** the box is as tall as the window leaves under the title, the tabs and Close.
- **Test:** `window_layout::the_properties_advanced_tab_shows_its_last_row_when_the_window_has_room`
  (fails with the fix taken out).

## UI-029 — The home page's quick actions ran past the window

- **Source:** UI-08 renders at 800 points wide. **Platform:** all.
- **Actual:** the five quick-action buttons under "Open file" stayed on one centred row, so at
  800 points the last ones ran past the right edge of the window.
- **Fix:** they wrap into centred rows as wide as the page allows; on a wide window they are one
  row as before.
- **Test:** `window_layout::the_home_page_quick_actions_stay_in_the_window` (800 and 1280
  points; fails with the fix taken out).
- **Fixed in UI-08 part 2:** the narrow home column beside the tool list (UI-031).

## UI-030 — 28 dialogs ran past the minimum window

- **Source:** UI-08 measurements of every dialog's card at 480×520, the minimum window.
  **Platform:** all.
- **Actual:** 28 dialogs ran past the window's edges, by 10 to 140 points a side. Many set a
  width of their own (440 to 720 points) after the dialog had narrowed to the window; others had
  a row too wide for it: the page range with its subset (Export, header and footer, watermark,
  background), the header and footer's font, margin and page-number rows, the redaction codes
  four to a row, the 460-point signature pad, the text-style pickers, the shortcut list's two
  columns, the Print dialog's printer and paper pickers, the page-box preview, and in Preferences
  the language with the interface size, the two panel sides, the five reading-colour choices and
  each setting's label beside its choices.
- **Fix:** a dialog's own width is held to the window's room (`widgets::fit_width`), with a
  thinner margin beside the card below 640 points. Each wide row goes onto two rows, or narrows
  (the pickers, the pad at its own shape, the preview), only where the dialog is narrower than
  the row; Preferences puts a setting's choices under its label. At 1400×900 and 800×600 the
  changed dialogs are pixel for pixel as before, except Keyboard Shortcuts at 800×600, whose list
  is now short enough to leave Close clear of the dialog's edge.
- **Test:** `window_layout::every_dialog_fits_the_smallest_window` and
  `window_layout::a_dialog_with_a_list_of_its_own_keeps_its_button_in_the_dialog`; both fail
  with the fix taken out.

## UI-031 — The home page cut Open file off beside the tool list

- **Source:** UI-08 renders at 480×520. **Platform:** all.
- **Actual:** with the tool list open the home page is about 200 points wide; the drop zone's
  prompt and Open file stayed on one row and ran past the window, Open file cut off.
- **Fix:** where the page is narrower than the prompt and the button side by side, the button
  goes under the prompt, which wraps. The row's width is now measured from the button's own font
  and padding, so on a wide page the row is centred (it sat about 15 points left of centre).
- **Test:** `window_layout::the_home_page_open_button_stays_in_a_narrow_page` (fails with the
  fix taken out).
- **Left:** at 480 points the tab strip has room for one tab with its icon and close button
  only, its name shown as "…".

## UI-032 — On the dark theme unticked checkboxes and radio buttons were all but invisible

- **Source:** UI-09 renders of all 58 dialogs in the light and dark themes. **Platform:** all.
- **Actual:** on the dark theme an unticked checkbox's box and a radio button's circle were drawn
  in the hairline border colour, about 1.3:1 on a dialog card, so only their labels showed (Word
  count, Extract pages, Recognize text, Protect, Convert colours and others).
- **Fix:** on the dark theme the shared checkbox and radio drawing mixes that outline toward the
  muted text, 3.4:1 or more on the card. Ticked controls, hover, the light theme and every other
  control are unchanged.
- **Test:** `theme::unticked_checkboxes_and_radio_buttons_show_their_outline_on_the_dark_theme`
  (fails with the fix taken out).
- **Left:** on the light theme the same outline is about 1.5:1 on a white card; it is visible
  but under 3:1, recorded for UI-13 (accessibility) rather than changed here.

## UI-033 — Strings craft-i18n carried untranslated showed English in translated interfaces

- **Source:** UI-10 renders of every dialog in the ten languages, built with the craft-i18n
  catalogs and the craft-fonts faces as releases are. **Platform:** all.
- **Actual:** Preferences ▸ "Recent files to keep" and its note were English in all nine
  translated languages, and 45 more strings were English in Korean (the form calculation order,
  the thumbnail size, list styles, the printer's default), with "Standard Business" in
  Vietnamese. craft-i18n has rows for them whose translation is the English repeated, and the
  completeness check counted any row as translated.
- **Fix:** the rows are translated in `i18n/psg/<code>.tsv`, and a PSG row now replaces
  craft-i18n's row of the same key (appended alone it was skipped, a catalog keeping the first
  of two rows). The check counts a row that repeats a sentence of two or more words unchanged
  as missing; file format names (Microsoft Word, PostScript / EPS, Rich Text Format) stay as
  written.
- **Test:** `i18n::tests::psg_languages_are_complete` (fails without the rows: 80 missing).
- **Left:** Print readiness' report and the About window's credits line are written by the
  engine or are attributions, and are English in every language.

## UI-034 — Keyboard Shortcuts and Preferences ran past an 800×600 window in long languages

- **Source:** UI-10 renders at 800×600. **Platform:** all.
- **Actual:** in German, Keyboard Shortcuts' keys and descriptions side by side were wider than
  the window; in Spanish, Preferences' two panel sides and its workspace mode choices were. The
  layouts switched at widths measured for English.
- **Fix:** Keyboard Shortcuts puts each key above what it does where the two columns, measured
  in the language shown, don't fit; Preferences' paired settings share a row only where their
  widths in that language fit, and a setting's choices go on to a second line where they don't.
  In English every dialog is pixel for pixel as before.
- **Test:** `window_layout::every_dialog_fits_an_800_by_600_window_in_*`, one per translated
  language (German and Spanish fail with the fixes taken out).
- **Left:** at the 480-point minimum window, 11 dialogs still run past it in one or more
  translated languages (Optimize advanced, Redaction properties, Bates, Header and footer,
  Watermark, Background, Print, Printer marks, Convert colours, Accessibility check), for UI-10's
  second part.

## UI-035 — A scrolled tab strip cut a few points off the tab at its edge

- **Source:** UI-10, with the release faces. **Platform:** all.
- **Actual:** bringing the active tab into view scrolled the strip a few points past a whole tab
  (egui's margin), so that much of the tab at the strip's edge was clipped, and the arrows then
  stepped from there.
- **Fix:** once bringing the active tab into view has settled, the strip comes to rest on a whole
  tab, and the arrows step to the next whole tab. A wheel or trackpad still moves it freely.
- **Test:** `window_layout::scrolled_tabs_are_never_cut_at_the_strip_edges` now checks the tabs
  against the strip's own edges (fails with the fix taken out);
  `window_layout::a_small_wheel_turn_moves_the_scrolling_tabs` (fails if the strip snaps after
  every scroll).

## UI-036 — With the release faces, one pixel of text keeps its light shading after a switch

- **Source:** UI-10, running the UI-09 theme tests with the craft-fonts faces. **Platform:** all.
- **Actual:** after switching light to dark with no dialog open, one antialiased pixel of the
  status bar's zoom text is one level off in one channel from starting in dark, on beta too.
  egui rasterizes glyphs into its atlas with a coverage curve that differs between the light and
  dark styles, which points to a glyph kept from the light theme.
- **Left:** `theme::switching_theme_with_a_dialog_open_matches_starting_in_that_theme` keeps its
  exact comparison and fails in a build with the release faces until the atlas is rebuilt on a
  theme switch; CI builds without those faces pass it. For UI-14.

## UI-037 — Ten dialogs ran past the smallest window in translated languages

- **Source:** UI-10 part 2, every dialog opened at 480×520 in each translated language.
  **Platform:** all.
- **Actual:** 45 cases across 10 dialogs ran past the window, by up to about 120 points (Redaction
  Tool Properties in Spanish, French and Portuguese; Header and Footer and Bates in Spanish and
  Portuguese). Rows of a label, controls and more text kept one line however long the words, and
  the dialog then kept the width it had grown to.
- **Fix:** `widgets::row_or_wrap` lays a row out on one line as before, and wraps it from the
  next frame where that line would push the dialog out of the window, remembered for the language
  and the window size; the dialog then measures its width again. Inside Print's settings grid,
  whose rows keep the height of the frame before, the part that doesn't fit (Properties…, Color,
  the paper's buttons) moves to a row of its own instead (`widgets::ran_wide`, `check_row`).
  Redaction Tool Properties puts each label above its control where the labels and swatches don't
  fit side by side; Header and Footer's box names wrap over their boxes; the marks dialogs put the
  preview's page steps under the preview; Encrypt with certificate puts its labels above its two
  choices; a row inside a framed group counts the frame's margin too. A dialog's contents are no wider than the window's room
  for them, so wrapped rows wrap inside it. In English, and in Japanese and German at 800×600 and
  1400×900, every dialog is pixel for pixel as before (540 renders compared).
- **Test:** `window_layout::every_dialog_fits_the_smallest_window_in_*`, one per translated
  language (six fail with the fixes taken out; Korean is skipped where the build has no Hangul
  face).

## UI-09 audit: checked and found working

- Text: on both themes every dialog's labels, values, hints and buttons are readable; the low
  readings an automatic scan gave were empty fields, disabled rows and colour swatches.
- Live switching: with no dialog, Preferences, Document Properties, Print, Watermark, Fill and
  Sign or Recognize Text open, switching light to dark and dark to light draws exactly what
  starting in that theme draws, so no old colour is left
  (`theme::switching_theme_with_a_dialog_open_matches_starting_in_that_theme`).
- The document: switching through dark, system and light leaves the saved document's bytes,
  its comments and what Print ▸ Save as PDF writes byte for byte the same
  (`theme::switching_theme_changes_neither_the_document_nor_what_is_printed`). Reading colours
  stay their own setting (`reading_colors::reading_presets_follow_appearance_and_do_not_change_the_interface_theme`).

## UI-04 audit: checked and found working

Checked with kittest at 1400×900, 800×600 and the minimum window (480×520), with and without a
document: every in-window menu and submenu stays inside the window (a long submenu scrolls);
Escape and a click outside close the main menu, the tab, theme, page display and workspace
menus; the arrow keys move through the main menu and into and out of submenus; the status bar's
controls keep their places as the page number and zoom change (page 1 to 200, 10 % to 1600 %).
Shortcuts are written the same way across the menus and tooltips; Rotate view clockwise reads
"Ctrl+Shift++" as Zoom in reads "Ctrl++", the keys it answers to.

## UI-038: the product still says Pagewise

- **Module:** brand, everywhere a user reads the product name
- **Status:** In Review (UI-11)
- **Found:** the round 00 roadmap (B1) renamed the product Panopage on 2026-12-15, but the window
  title, About window, home page, about 600 interface strings and comments, the installers'
  display names, the Linux menu entry, the release titles and the docs still said Pagewise.
- **Fix:** every name a user reads says Panopage (`psg_brand::Product::name`). The Chinese name is
  全景頁 / 全景页 (chosen 2026-12-23 in place of 頁衡 / 页衡). Catalog rows written for the product under its 0.21 names (Pagewise, 頁衡) read as the new names at build
  time (`crates/ui-egui/build.rs`, `FORMER_NAMES`). The updater and the MSI still recognise
  installs registered as Pagewise or PSG PDF (`Product::earlier_names`, the `Pagewise.lnk` desktop
  shortcut search). Identity keys (app id, bundle id, UpgradeCode, install, settings and data
  folders, file associations, release stems, automation names) are unchanged.
- **Left:** none. The macOS disk image's volume, window background and Finder layout, and the
  website's social preview image, were redrawn for Panopage with the new mark (UI-039).
- **Test:** `i18n::tests::the_catalogs_name_panopage_in_each_language`,
  `platform::updates::tests::the_rename_keeps_the_install_footprint`,
  `the_updater_knows_the_msis_own_uninstall_record`.

## UI-039: the mark still drew Pagewise's level line

- **Module:** brand, app icons, macOS disk image, website
- **Status:** In Review (UI-11 follow-up)
- **Found:** after the rename to Panopage (UI-038) the icon still drew Pagewise's level line (衡線,
  a page crossed by a line with a bubble), which stood for 頁衡; the disk image's volume and window
  still said Pagewise, and the website's social preview still showed Pagewise 頁衡.
- **Fix:** a new mark for the name, chosen by the owner on 2026-12-24 from four original studies:
  全景, the panorama, three paper panels round a vermilion horizon with the sun rising in the middle
  panel. Drawn in the master (`assets/brand/psg-logo-master.svg`, with a compact variant for 48 px
  and below), every platform icon regenerated with `packaging/psg-icons.py`, the disk image's
  background and layout regenerated for the volume `Panopage` (`packaging/macos/dmg/generate.py`,
  `products.toml`, `package.sh`), and the website's mark and social preview redrawn
  (`docs/images/panopage/`). Brand colours are unchanged.
- **Test:** `cargo xtask assets` (every regenerated file's hash re-recorded),
  `cargo xtask products check` (the volume name agrees with `package.sh` and `generate.py`), and
  the icon checked at 16, 24, 32 and 48 px.

## UI-040: errors read like news, and an internal error showed the program's own message

- **Module:** notices (`widgets::toast`, `notice.rs`), command and frame guards
- **Status:** In Review (UI-12)
- **Found:** every notice looked and behaved the same: an error was drawn like news and went after
  3.5 seconds with no way to keep or close it. When a caught panic stopped a command, a frame or the
  use of picked or received files, the notice read "That didn't work: an internal error stopped it
  (…)" with the program's own panic message in the brackets, which can quote document text.
- **Fix:** a notice has a kind (`NoticeKind`). An error is marked with the warning sign and the
  danger edge, stays 8 seconds, stays while the pointer is over it and has a Close button. An
  internal error says in plain words which action didn't finish and whether the documents are
  unchanged or unsaved changes were kept for recovery; it stays 15 seconds and offers Copy details:
  product, version, build, system, the module (the command id), an error code that matches the same
  failure across documents, and the program's message with quoted text and paths left out.
- **Left:** the 68 other error notices still show the engine's own reason after the action, not
  "Couldn't {action}: {reason}"; giving each its action is the next part of UI-12.
- **Test:** `notice::tests::*`, `notices::*` (Copy details copies the details, an error outlasts
  news and closes, news has no Close), `frame_guard::tests`, `pickers::tests::a_panicking_follow_up_is_reported_and_the_next_pick_still_runs`,
  and the click sweep now spots an internal error by its kind.
## UI-041: on the light theme an unticked checkbox's outline was too faint

- **Module:** shared checkbox and radio drawing (`psg-desktop-ui`, `widgets::toggle`)
- **Status:** In Review (UI-13)
- **Found:** UI-032 left the light theme's outline of an unticked checkbox or radio button at about
  1.5:1 on a white card, under the 3:1 a control's edge needs (WCAG 1.4.11).
- **Fix:** both themes now mix the plain hairline outline toward the muted text, 3:1 or more on
  cards and panels. An outline the caller chose is kept; ticked controls and hover are unchanged.
- **Test:** `desktop-ui` `an_unticked_toggles_outline_stands_out_in_both_themes` (fails with the
  light theme left out), and the dark-theme render test from UI-032.

## UI-042: closing a dialog dropped the keyboard focus

- **Module:** dialogs (`PdfCraftApp::keep_focus_across_dialogs`)
- **Status:** In Review (UI-13)
- **Found:** a keyboard user who opened a dialog from a control and closed it with Escape or a
  button ended with nothing focused, so the next Tab started again from the top of the window.
- **Fix:** the control that had the focus while no dialog was open gets it back one frame after
  the dialog closes (in the frame it closes, the dialog's modal layer still drops a focus asked
  for outside it). A control that is gone by then is not focused.
- **Test:** `keyboard_focus::closing_a_dialog_gives_the_focus_back_to_the_control_it_was_opened_from`
  (fails with the fix taken out).
## UI-043: only the side panels had a snapshot of their controls

- **Module:** UI tests (`tests/it/dialog_snapshots.rs`)
- **Status:** In Review (UI-14)
- **Found:** the AccessKit snapshots (`panel_snapshots`) covered the eleven side panels. The home
  page and the dialogs reached most had none, so a control dropped, renamed or greyed out there
  showed in no test unless one happened to use it.
- **Fix:** snapshots of the home page and of Preferences, Word count, Extract pages and Protect
  Using Password, in the same text form as the panels' (roles, labels, values, states; no
  positions). Print is left out because its printer list is the host's, and the window's top bar
  because its menu differs on macOS.
- **Test:** `dialog_snapshots::*`; a changed label in a snapshot makes it fail.
  `UPDATE_SNAPSHOTS=1` rewrites the files after a deliberate change.
## UI-044: no written rules kept new screens from starting their own look

- **Module:** docs (`docs/design-system.md`), cleanup review (UI-15)
- **Status:** In Review (UI-15)
- **Found:** the design system documented its tokens and components but not how a new screen,
  dialog or panel joins them, nor what a UI change is checked for before it merges, so each
  round's fixes (contrast, focus, errors, small windows, translations) depended on the reviewer
  remembering them.
- **Fix:** `docs/design-system.md` gains "Adding a screen, dialog or panel" and a nine-point UI
  review checklist, and its shared-behaviour list now states the contrast, focus-return and
  error-message rules that UI-12 and UI-13 put in code.
- **Cleanup review:** 18 public components of `psg-desktop-ui` (`status_dot`, `release_badge`,
  `selectable_card`, `form_grid`, `nav_rail` and others) have no caller in Panopage today. They are
  kept: they are the documented component set of the shared PSG Desktop Design System crate, with
  their own tests, and removing them is a change to that crate's public API, not a Panopage cleanup.
  The `allow(dead_code)` attributes left in `ui-egui` are each tied to a platform (`wasm32`,
  macOS or Windows only) and stay. Nothing else unreachable was found by the compiler or clippy.
- **Test:** documentation only.

## UI-045: most error notices gave the reason but not the action that failed

- **Module:** ui-egui notices (UI-12, part 2)
- **Status:** In Review
- **Found:** 67 places reported an error with only its reason ("the printer is offline", "the page is gone"), so a notice that arrived after a background job (a print, a recognition run, a comparison) did not say which action it was about.
- **Fix:** `notify_failed(action, reason)` and `notify_command_failed(command, reason)` write "“{action}” didn't work: {reason}", the action named as its command is in the menus, in the interface language. 63 places now name their action (Print, Recognize text, Correct recognized text, Compare files, Save, Revert, Copy, Paste, Cut, the exports, Encrypt with certificate, Add a document timestamp, Take a snapshot, Insert pages, Detect form fields, Check for accessibility, Undo, Redo, Lock now, Lock and save, Reveal in Finder / File Explorer). Four stay as they were, because they are not an action the user took: messages from a document's own scripts (three) and a page-menu change the document refuses. The new sentence is translated in the nine languages (craft-i18n pin updated).
- **Test:** `notices::a_command_that_did_not_work_is_named_in_its_notice`, `notices::a_failed_command_is_named_in_the_interface_language` and `notices::a_timestamp_that_cannot_start_says_which_command_did_not_work` (presses Add timestamp… with a server address that lacks https://); the last fails with its call site reverted. Four existing tests now expect the action in the notice.

## UI-046: leftovers after v0.21.1 (cleanup)

- **About window**: the Contributors and Models tabs are removed with the list they read
  (`contributors/`) and the build step that turned it into code. About keeps the version, licence,
  credits and community links.
- **Update window**: craft-update drew its cards, alert, buttons and badge with square corners.
  They now take Panopage's radii (dialog 10, control 6, small 4), like every other dialog.
- **Retired PSG Academic PDF**: its generated icons, README section, comparison table, website
  screenshot and their attribution rows are gone. Kept on purpose: the Academic group in the brand
  master, `docs/academic.md` (where Academic projects are), its reserved ids in `products.toml`,
  and every upgrade and migration path.
- **psg-desktop-ui**: the components only Academic used (navigation rail, segmented views, cards,
  banners, form grid, notification stack, shortcut text, workspace split and the icon set behind
  them) are removed; Panopage draws those itself. Their tests went with them.
