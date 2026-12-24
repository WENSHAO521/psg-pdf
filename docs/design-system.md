# PSG Desktop Design System

Panopage and PSG Academic PDF are built from one design system, so they look like one family and
behave the same way, while each keeps a workspace made for its job. The brand rules (names, logo,
colours) are in [brand.md](brand.md); this page is about the interface.

## Where it lives

| Layer | Crate | What it holds |
|---|---|---|
| Tokens | [`crates/brand`](../crates/brand/src/lib.rs) (`psg-brand`) | Colours of both themes (`surfaces`, `Product::accent`, `Tone`), radii, spacing, type sizes, control and layout sizes, motion. Plain data: no UI dependency, so packaging, the website and tests read it too. |
| egui implementation | [`crates/desktop-ui`](../crates/desktop-ui/src/lib.rs) (`psg-desktop-ui`) | The egui style of both themes, the shared fonts, and the components. |
| Panopage | `crates/ui-egui` | Installs the shared style through `theme::apply`, adds its text direction, and builds its PDF workspace. |
| PSG Academic PDF (withdrawn) | `apps/psg-academic-pdf` until v0.20.3 | Used `psg_desktop_ui::style::install` with the academic accent; removed from the workspace ([academic.md](academic.md)). |

Every colour Panopage draws with comes from these crates: `theme::Tokens` is built from
`psg_desktop_ui::Palette`. There is one egui style: `psg_desktop_ui::style::apply` writes the paper
frame for a palette, `style::install` installs it for both themes, and Panopage's `theme::apply`
calls it for the chosen theme and adds the interface's text direction. Every number that style
uses is in `psg_desktop_ui::style::metrics`, which takes the token wherever the paper frame
matches one; the values that differ are listed under [Exceptions](#exceptions).

The controls are moving into the shared components one kind at a time (the UI/UX programme,
`docs/audit/ui-00`). Shared so far: `press::Press`, how every custom-drawn control answers the
pointer (a wash that eases in, a darker wash and a one-pixel drop while held), the pill and
ghost buttons (`widgets::pill_button`, `widgets::ghost_button`), the icon pill
(`widgets::icon_pill`), the mode-bar tab and pill (`widgets::mode_tab`, `widgets::mode_pill`, its
well in `Palette::active`), the search box that opens the command palette (`widgets::search_box`),
and the checkbox and radio button (`widgets::checkbox`, `widgets::radio`, `widgets::radio_value`;
clippy.toml disallows egui's own). An app lays a button's label out itself, in the button's font
(`pill_font`, `ghost_font`, `mode_pill_font`) with `Color32::PLACEHOLDER` as its colour, so the
label keeps the app's text direction and the button picks the colour; it paints its own icons
through the closure a control takes. Panopage's controls of the same names are these, with the
label laid out in the interface's direction and its own icon set.

## Colour

- **Accent**: Panopage vermilion `#C8381F` in both themes (accent text `#A8321C` light,
  `#F2846D` dark), PSG Academic PDF academic purple `#5B2A78` (dark theme `#9A55C0`). Primary
  buttons, focus rings, the active tool, links, progress. The selected *mode* is not accent but
  ink: an ink pill in the light theme, a paper pill in the dark one, with a vermilion icon.
- **Neutrals** (`psg_brand::surfaces`): titlebar, chrome, panel, canvas, card, border, divider,
  text, muted text, faint text, icon, hover, pressed, field — identical in both products. Warm
  paper (`#F2EEE5`) and ink (`#1B1F27`) from the Panopage brand.
- **Tones** (`psg_brand::Tone`): Neutral, Info (the product accent), Success, Warning, Danger.
  Each has a text colour, a soft wash and a solid mark. Badges, banners, notifications, status
  dots and the problem list use them.
- Tests (`cargo test -p psg-brand`) hold every text colour to WCAG AA (4.5:1) on the surfaces it
  is drawn on, and solid marks to 3:1.

## Type

A Kai (楷體) face for the interface, in both products, chosen per language: LXGW WenKai TC
(霞鶩文楷 TC) for Traditional Chinese, Japanese, English, German, French, Spanish, Portuguese and
Vietnamese; LXGW WenKai Lite (霞鶩文楷 Lite) for Simplified Chinese; and Gowun Batang (고운바탕),
a soft brush-drawn Myeongjo, for Korean, which the Kai faces lack. Regular is for text, Medium
(Bold for Korean) for labels and headings. JetBrains Mono is for code, logs and TeX source.
Release builds get the faces from `packaging/fetch-psg-fonts.sh`, which
`packaging/fetch-craft-fonts.sh` runs; they are never committed (AGENTS.md §1.4). Inter (Regular,
Medium, SemiBold) and the craft-fonts CJK, Hangul and Arabic faces follow as fallbacks, and Inter
is the interface face of a build without that input (tests, the web build). Sizes: 12 small, 13 body, 15 heading, 20 title, 28 display. Each font file is
embedded once (`psg_desktop_ui::fonts`).

Interface text takes its size by role from `theme::size` in ui-egui: `BADGE` 10 (the text in a
small tag chip), `CAPTION` 11 (hints, notes and upper-case section labels; egui's `Small`),
`SMALL` 12, `BODY` 13, `HEADING` 15 (panel and section titles), `LARGE_HEADING` 17 (dialog titles
and the home page's section headings; egui's `Heading`), `TITLE` 20 (a page's own title) and
`DISPLAY` 28 (the home page's greeting). A test in `crates/ui-egui/src/theme/tests.rs` fails on a
font built with a number of its own; text drawn as a picture of the page (a stamp's face, a mark's
preview, a signature, a sample of reading colours) keeps the page's size and says so on the line.

Corners take their radius by role from `theme::radius`: `SMALL`, `CONTROL`, `CARD`, `DIALOG` and
`SHEET` from `psg_brand::radius`, plus `PAPER` 1 (a page's own corner and fields drawn on the page),
`MARK` 2 (selection outlines, handles, swatches and bars drawn on or over the page) and `PILL`
(fully round at any height; egui rounds a corner to at most half the shorter side). A test fails
on a corner given a number of its own. Status text and chips in the interface (a form's error, a
password's strength, an accessibility check's result, a signature's state, a tool that is ready)
take the tone colours through `Tokens::tone_text` or `Palette::tone`; colours that belong to the
page or its marks (search highlights, redaction marks, comparison colours, measurement ink, form
field fills) stay as they are.

## Components (`psg_desktop_ui::widgets`, `layout`, `notice`)

| Component | Use |
|---|---|
| `button` (`Primary`, `Secondary`, `Ghost`, `Danger`) | One primary action per screen. A disabled button says on hover what it is waiting for. |
| `chip`, `status_dot`, `release_badge` | Status, counts, tags; the gold release badge. |
| `card`, `selectable_card` | Grouped content; choosable items (templates, recent projects). |
| `page_header`, `section_header`, `overline`, `muted` | The type hierarchy of a page. |
| `empty_state` | What a page is for and the actions that start it, instead of a blank pane. |
| `nav_item` + `layout::nav_rail` | The workspace navigation rail: a Lucide icon and label per area, with problem counts; collapses to the icons (label as tooltip) on narrow windows. |
| `icons` | The Lucide icons the shared components draw, from `assets/icons/`, tinted per theme. Never use Unicode glyphs as icons. |
| `segmented` | Mutually exclusive views ("Editor · Split · PDF"). |
| `banner` | A message across a page in a tone, with an optional action. |
| `form_grid`, `form_label`, `text_field` | Two-column forms with the shared spacing. |
| `progress` | Determinate or running progress in the accent. |
| `layout::toolbar`, `status_bar`, `side_panel`, `split`, `pane_header` | The workspace frame: toolbar, status bar, resizable panels, a two-pane split that is dragged, double-clicked to reset, and moved with the arrow keys. |
| `notice::Notices` | Notifications in the window corner. Information and successes fade after six seconds; warnings and errors stay until dismissed. |
| `keys::command` | Shortcuts written per platform: `⌘S` on macOS, `Ctrl+S` elsewhere. |

## Panopage's window: the "paper" frame

Chosen by the owner on 2026-12-11 from three studied directions (grid, ink frame, paper). The
chrome recedes so the pages are what you see:

- **Tab strip** on top: window controls, the **main menu** (one button, the Lucide `menu` glyph,
  holding File, Edit, View, Sign, Window and Help on Windows, Linux and the web;
  `PdfCraftApp::main_menu_ui`, craft-menu's own bar in its one-title form, so Alt, the mnemonics,
  the arrows and AccessKit work as before; macOS keeps its native menu bar), Home, document tabs
  and Open; at the right end the command search field, help, theme and Preferences.
- **Mode bar**: the workspaces **centred on the window** as a row of pills with icons
  (`widgets::mode_pill`; the active one is an ink pill, a paper one in the dark theme), the
  document actions (properties, save, print) at the right, and the same room kept free at the left
  so the centre is the window's. The workspaces (`chrome::WORKSPACES`) are Read, All tools, Edit,
  Organize, Convert, E-Sign, Protect and Publish; Organize, Protect and Publish are tool panels of
  All tools named as workspaces. How they fit is chosen from the row's width alone
  (`chrome::ModeFit`): every pill named, then every pill an icon (named by its tooltip), then one
  menu; switching workspace never changes it, so no pill moves.
- **Desk**: below the bars everything lies on the canvas colour. The Tools and Inspector panels
  and the navigation rail are sheets floating on it (`side_panels::floating_sheet`: radius
  `radius::SHEET`, a soft shadow, a 10 px margin). The quick tools bar is a vertical floating pill
  beside the pages' left edge, in four groups set apart by short rules: the grip, the tools, Undo
  and Redo, and its settings. It can be dragged (its place is remembered), docked, or turned
  horizontal, when an unmoved bar runs across a strip of its own above the pages
  (`Hotbar::strip_height`) so it covers no page (`hotbar-layout` sets the layout headlessly).
  However it was moved, docked or turned, Default beside Stick to a side in its settings, a double
  click on its grip or `hotbar-side=default` puts it back where it starts (`Hotbar::reset_place`),
  so it never stays over a page.
- **Side panels** (Tools at the left, the panels at the right) share one header
  (`panels::panel_header`): a Back button when there is one, the title left-aligned at
  `text::HEADING`, then Expand and Close at the right end, every header button
  `size::CONTROL` (28). Counts beside a title are muted body text. Both use the same margins
  (`right::PANEL_MARGIN`) and paint with the sheet's radius (`side_panels::sheet_radius`), so no
  square corner shows on a rounded sheet. Defaults: Tools 272 (the narrowest Format text fits), the right panel 320.
- **Tool icons** are one neutral tint everywhere (`theme::tool_tint`; vermilion only for the tool
  in use): the catalogue's per-family hues are not drawn. The All tools list groups tools under
  the workspace they belong to (`tools::TOOL_FAMILIES`: Edit, Convert, Organize, Protect,
  Publish) in 36 pt rows, and View more is a chevron row (`tools::expander_row`).
- **Sliders** go through `widgets::slider`, which draws the rail in the outline colour: egui's
  own rail takes the field colour, white on the white cards and popups sliders sit on.
- **Buttons in panels and dialogs** are pills (`widgets::pill_button`, or `pill_button_enabled`
  for one that can be greyed), the same as a dialog's Cancel and OK: an action inline in a form
  (Set to zero, Browse…, Apply scale) is not a square egui button beside them. A row in a menu or
  a pick list is `widgets::item_button`, egui's own button flat in the shared style. clippy.toml
  disallows egui's `Ui::button` and `Ui::small_button`, so a new one picks one of the two. A row
  of buttons in a side panel wraps (`horizontal_wrapped`) rather than running past the panel's
  edge; `panel_fit` fails on any control that ends past it.
- **Planned tools** (`catalog::Availability::Planned`) are greyed rows that take no press and
  say on hover which milestone ships them; nothing that doesn't work yet can be pressed.
- **Cancel** comes before the main action wherever the two sit side by side, the main action
  ending the row, as in every dialog's footer.
- **Icon buttons** (`icons::button`) show their tooltip whether or not they are greyed: an icon
  has no words, so a greyed one still names itself. One that knows why it is greyed uses
  `icons::button_why` and shows the reason instead (Print, Save and Document properties with no
  document say "Open a document first"), one tooltip and never two stacked.
- **Selected icon buttons** use the mode pills' treatment (`Palette::active`, `theme::active_colors` in Panopage): an ink
  well in the light theme and a paper well in the dark one, with a vermilion glyph. They have no
  coloured wash and no outline, so a selected tool in the quick toolbar, a panel or a dialog
  reads the same as the current mode.
- **Status bar** at the foot (`chrome::status_bar`): one control strip on a card, centred on the
  desk, its groups (view history; page steps, page field and count; saved state; zoom; fit,
  rotation and page display) set apart by short upright rules. Every control is
  `size::CONTROL` (28) tall; the page and zoom fields, the page count and the saved state keep
  fixed widths so changing values never move the strip. Below 760 pt the history and page display
  step aside (the View menu and keys still have them). The rail keeps only the panel buttons and
  where it docks.
- **Page edges**: with Show page edge shadows on, the viewer's viewport fade is 12 pt at 22 %
  (`canvas::area::PAGE_FADE`), a hint that pages continue rather than a wash over the page.
- **No hairlines.** Areas are told apart by colour, radius and shadow, never by a thin line:
  egui's panel separators are hidden (`side_panels::hide_dividers`, which keeps their width so the
  layout doesn't move), and panels, cards and bars draw no outline. Lines stay where they mean
  something inside content (a list's rules, a field's box).
- **Settings** (Preferences): the sections listed down the left (`preferences::preferences_nav`,
  the one in view an ink pill; a click scrolls its card to the top), their cards on the right in
  the panel colour without outlines; the search stays at the top right.
- **Home**: the welcome and a headline centred over a drop zone holding Open file, a row of quick
  actions (Create, Combine, Export, Fill & Sign, Scan & OCR), then Recent, the recommended tools
  and the rest.

## Behaviour both products share

- Pages cap their width with `ui.set_max_width(ui.available_width().min(N))`: `set_max_width` alone can widen a page past the window.
- `chip` is measured before it is placed, so a wrapping row moves a chip to the next line instead of widening the card.

- **Theme**: follows the system's light or dark setting live; Light when the desktop says nothing.
  A manual choice (System, Light, Dark) is offered in Settings / Preferences.
- **Language**: follows the system language when it is one of the interface's languages, with a
  manual choice saved per product; CJK fallback faces are ordered for the chosen language.
- **Scale**: everything is sized in logical pixels, so per-monitor DPI and Ctrl/⌘ + / − / 0
  interface zoom scale the whole window.
- **Keyboard**: every control is reachable with Tab, the focused control shows the accent focus
  ring (`style::focus_ring`: `size::FOCUS_RING`, 2 pt; egui draws a focused or held stock widget
  with it, and icon buttons and tabs pass it explicitly). On the dark theme the ring is the accent
  lightened a little toward the text, so it keeps 3:1 on cards, panels and the bar. Closing a
  dialog gives the focus back to the control that had it. The main actions have shortcuts.
- **Contrast**: text 4.5:1, and a control's edge, a focus ring or an icon 3:1, on the ground it
  sits on, in both themes. Colour is never the only sign of a state: an error notice also has the
  warning icon, a selected tool its well.
- **Errors**: say which action didn't finish, why, whether the documents are affected and what to
  do, in the interface language. Never show the program's own message (a panic, an OS string) on
  its own; an internal error offers it, cleaned of quoted text and paths, under Copy details.
- **Accessibility**: components report their role, label and selection to AccessKit.
- **Never fake a feature**: a planned feature may appear only as a disabled control that says it
  is planned, never as a button that does nothing.

## Adding a component

Add it to `crates/desktop-ui`, reading colours only through `Palette` and sizes only from
`psg_brand`, give it an AccessKit role and label, and add a test in `crates/desktop-ui/src/tests.rs`.
Then use it from both products where it fits, rather than copying it into one of them.

## Adding a screen, dialog or panel

- Build it from the shared components (`psg_desktop_ui::widgets`, `layout`, and Panopage's
  `widgets` wrappers over them). Don't draw a new button, toggle, pill or notice in place.
- Read colours from `Palette` / `Tokens` and sizes from `psg_brand`; a value that is not a token
  goes in the table below in the same change.
- Every interactive control has an AccessKit role and a label (an icon-only control a tooltip as
  well), and can be reached and used with the keyboard.
- New interface strings are written in English. Panopage ships ten languages and its test
  `i18n::tests::psg_languages_are_complete` fails while one of them lacks a string, so the
  translations go into the craft-i18n fork (`WENSHAO521/craft-i18n`) and `craft-i18n.rev` is
  pinned to them in the same change. This is Panopage's own rule: AGENTS.md §16 keeps the
  upstream default, where a missing translation falls back to English and blocks nothing.
- It fits the smallest window (480 × 520) in every interface language and in both themes; the
  window-layout tests open every dialog at that size.
- A command shows the same availability everywhere it appears (menu, toolbar, shortcut, palette,
  automation), and a disabled control says why on hover.

## UI review checklist

Before a UI change merges, check:

1. **Components:** only shared components; no copied styling, no literal colours or sizes.
2. **States:** hover, pressed, focused, selected and disabled each look different, in both themes.
3. **Keyboard:** Tab reaches it, the focus ring shows, Escape closes a dialog or menu, and focus
   comes back where it was.
4. **Contrast:** text 4.5:1, edges, rings and icons 3:1; colour is not the only signal.
5. **Words:** sentence case, the action named the same everywhere, in English in the source
   (with the shipped languages' translations pinned, as above); errors say what didn't finish
   and what to do.
6. **Sizes:** fits 480 × 520, at 100–200 % scale, with the longest language; nothing clipped.
7. **Never fake a feature:** a planned feature is a disabled control that says so.
8. **Tests:** a behaviour change has a test that fails without it; a control added, removed or
   renamed on a snapshotted screen updates its snapshot (`UPDATE_SNAPSHOTS=1`, reviewed in the diff).
9. **Ledger:** a problem found and fixed gets an entry in `docs/audit/ui-00/03-issue-ledger.md`.

## Exceptions

Values in the shared egui style (`crates/desktop-ui/src/style.rs`, `metrics`) that are not a token,
kept as they shipped with the paper frame. Changing one is a design decision: update this table in
the same change. The tests in `crates/ui-egui/src/theme/tests.rs` check what the values must keep doing (a body-text
button fits `size::CONTROL`; dialogs are rounder and float higher than menus), not the values.

| Value | Style | Token | Why |
|---|---|---|---|
| Button padding, down | 5 pt | `space::XS` 4 | Centres a 13 pt label in the 28 pt control. |
| Menu margin | 6 pt | between `XS` 4 and `S` 8 | The menus were laid out to it. |
| Floating scroll bar | 3 pt | none | A slim rule over the content. |
| egui `Small` text, `theme::size::CAPTION` | 11 pt | `text::SMALL` 12 | Captions under controls, upper-case section labels. |
| egui `Heading` text, `theme::size::LARGE_HEADING` | 17 pt semibold | between `HEADING` 15 and `TITLE` 20 | Dialog titles, the home page's section headings. |
| Badge text (`theme::size::BADGE`) | 10 pt | below `text::SMALL` 12 | Keeps a tag chip the height of the row it sits in. |
| Page corner (`theme::radius::PAPER`) | 1 pt | below `radius::SMALL` | A page and fields drawn on it stay paper-sharp. |
| Mark corner (`theme::radius::MARK`) | 2 pt | below `radius::SMALL` | Selection outlines, handles and swatches over the page. |
| Pill (`theme::radius::PILL`) | fully round | none | Round ends at any height; replaces radii worked out from each pill's height. |
| Window shadow | 0, 8 down, 28 blur; black 38 light / 110 dark | `Palette::shadow` (34 / 120) | Dialogs float higher over the paper. |
| Popup shadow | 0, 4 down, 16 blur; black 30 light / 90 dark | `Palette::shadow` | Menus and popups, a step below dialogs. |
| Resting and hovered control outline | none | `border` | The paper frame has no hairlines. |
| Text selection | `accent_soft` | `selected` | Selected text reads as the accent. |

