# Changelog

Changes to Panopage (全景頁), called PSG PDF until 0.20.3 and Pagewise in 0.21.0, and until 0.20.2 also to PSG Academic
PDF, which is now retired (until 0.18 the two shipped together as the PSG PDF Suite). Each section is written by
`cargo xtask changelog release` from the Conventional Commits since the previous release, and may
be reworded by hand before the release commit. See docs/releasing.md.

History before the line below belongs to PdfCraft, the project both products are based on.

<!-- changelog-base: d2916decb3d948b7e404ee839d7542692bf18d92 -->

## v0.21.2 (2026-12-26)

**Features**

- **ui** The About window no longer has Contributors and Models tabs. (36fb46fea)

**Bug Fixes**

- **ui** The update window's corners now match the rest of the app. (4c9fc6a50)

## v0.21.1 (2026-12-26)

**Features**

- **print** The Paper list shows the printer's own paper sizes on macOS and Linux, read from the printer's driver (80c126e76)
- **print** The Paper list adds ISO and JIS B sizes, A7 to A10, C and DL envelopes, the Japanese postcard and photo paper (7cff1c46d)
- **print** Print layouts can use the printer's real margins, and pages that would be cut off are reported. (6f626662a)
- **print** On macOS and Linux, printing to a printer lays pages out inside that printer's own margins. (f192656d0)
- **print** The Print dialog keeps pages inside the printer's own margins and warns when content would be cut off. (c87ba2a66)
- **print** A print job the system spooler never takes is now stopped after 5 minutes, and Cancel on the progress card stops a print job that has not been sent yet. (2853e089e)
- **print** Print jobs show whether they are getting ready, being sent, accepted by the print queue, failed or cancelled; automation can print in the background and check or cancel a job with print_job_status and print_job_cancel. (dd52ea7ac)
- **print** A print job whose printer doesn't answer within 5 minutes is stopped and reported instead of waiting for good; nothing is sent. (248a3d89d)
- **print** print_job_status reads a submitted job back from the CUPS print queue: waiting, held, printing or finished there. (a5d9dcb82)
- **print** doc_print can print shipping labels, and says so when a booklet binding is not left or right. (bb544b15e)
- **print** doc_print can shift the printed image on the sheet to line up with pre-printed paper. (3b76bbd6f)
- **print** Each printer's state is read from the print queue. (c68f6cbde)
- **automation** hotbar-side=default puts the quick tools bar back where it starts. (c9c72e2df)
- **actions** Make Accessible and Archive Documents run as guided actions (221509701)
- **sign** add a document timestamp from a timestamp server (cb42e82ba)
- **print** doc_print's offset and margins accept lengths with units, such as "3mm" or "0.25in" (2156100a0)
- **forms** run document actions on save and close (c140242af)
- **standards** check PDF/UA-1 and save as PDF/UA (9f7ae04c5)
- **standards** check PDF/X-4 and save as PDF/X (4ea50dae3)
- **prepress** preflight with built-in profiles, fixups and a text report (ca54f87cf)
- **print** choose colour or black and white in the Print dialog (bfbf4b8fa)
- **brand** Panopage is the product's new name, in the app, the installers and the release notes. Installed copies update in place and keep their settings. (42d33e07e)
- **brand** In Chinese the product is now called 全景頁 (Simplified 全景页). (6528846ed)
- **brand** The app icon, the macOS disk image and the website show Panopage's new mark, the panorama. (8f2e6a8b8)
- **ui** Errors are marked, stay until read or closed, and an internal error says what didn't finish and offers details to copy. (3ea9e3601)
- **android** Panopage runs on Android phones and tablets, with a phone's own layout and gestures (fdc576030)
- **ui** Error notices now say which action didn't work, not only why. (dcc958eaf)
- **android** The Android app offers new versions and installs them. (437159493)

**Bug Fixes**

- **print** Posters keep their cut marks where the printer can print them, and narrow papers with uneven margins are no longer refused. (20967909f)
- **print** A CUPS printer or instance set to its own paper now starts on that paper. (cb957b581)
- **print** Printing on wide labels and metric stock keeps inside the printer's margins. (6ecd26d9a)
- **print** Print dialog margins now follow the exact paper the job is sent on. (04b707833)
- **pdf** Preferences: clicking Fill & Sign, JavaScript or AI assistant in the side list now marks that section. (0124d8abb)
- **print** Borders and cut marks pushed off the sheet are reported. (c19711947)
- **print** A print job already stopped is refused before it is read, on Windows too. (bb68f19d7)
- **ui** Greyed icon buttons say what they are and why on hover, and the quick tools bar has Reset position. (cdd6888d2)
- **ui** Sliders show their rail on cards and popups in the light theme. (08138091f)
- **ui** Planned tools are greyed and say which milestone ships them, instead of opening a notice; the camera scan bar puts Cancel first. (f9becf21f)
- **ui** Print readiness puts Close at the right of its footer, and Bates numbering opens under its own title. (d6415b46e)
- **actions** recognize text reads scans with inline pictures (d9f80c07f)
- **print** Save as PDF from the Print dialog no longer holds the window while the PDF is built, and can be cancelled from the progress card. (9fafdbfdc)
- **print** The Print dialog stays inside narrow windows, with the preview under the settings when there isn't room beside them. (8ba0c9245)
- **forms** keep chained document actions and run will close on every close (323dbbb8c)
- **standards** read PDF/UA flags through references and refuse unfinished checks (3461e244b)
- **standards** find JavaScript beyond the catalog and keep XMP trapping for PDF/X (8fc667eba)
- **prepress** report fonts that aren't embedded in the print readiness profile (88b22bcdb)
- **ui** Dialogs, document tabs and the home page now fit small windows instead of running past their edges. (6a5071cdd)
- **ui** list a tool that two groups share once in View ▸ Tools (0101531eb)
- **print** make a black-and-white saved PDF grey all through (ad8fc6644)
- **ui** Every dialog and the home page now fit the smallest window. (3b4f73348)
- **ui** Unticked checkboxes and radio buttons are now visible on the dark theme. (5b8ee6c8b)
- **ui** The Preflight dialog stays inside a narrow window. (ec476e514)
- **i18n** Untranslated Preferences and Korean form strings are translated, and long languages stay inside an 800x600 window. (e2a518e8b)
- **ui** Dialogs no longer run past the smallest window in German, French, Spanish, Portuguese, Japanese, Korean or Vietnamese. (403a9dd0e)
- **ui** The Accessibility Checker Options and Encrypt with certificate dialogs fit the smallest window in every language. (b8c3770fb)
- **ui** The internal-error notice says unsaved changes were kept only when they were, and a form script's message after an error looks like news. (fcdccce03)
- **a11y** The keyboard focus ring and unticked checkboxes stand out in both themes, and closing a dialog gives the focus back to where it was. (8f8f26bea)
- **viewer** show Chinese and Korean text whose font isn't in the PDF (13b054206)
- **ui** Fixed the flicker on All tools on Android phones. (494abedc1)

**Performance**

- **print** Print as image no longer holds every page in memory at once; a print too large for memory stops with a message saying to print fewer pages or lower the resolution. (fbfaeedc3)
- **print** Printing a long document no longer freezes the window while the pages are prepared, and Cancel works while they are. (1100c27e7)

**Other Changes**

- **ui** Buttons and other controls show a vermilion focus ring when focused with the keyboard or held (3b617a635)
- **ui** Interface text sizes follow one scale; dialog titles are one size. (db7f5923d)
- **ui** Corners and status colours follow the design tokens. (9770def95)
- **ui** Buttons in panels and dialogs now match the rounded buttons beside them, and the Measure and Tags panels no longer cut off controls. (87189c342)
- **i18n** Translations now come from Panopage's craft-i18n fork; the interface text is unchanged. (d78a67090)

## v0.21.0 (2026-12-12)

**Features**

- **pdf** PSG PDF is now Pagewise (頁衡), with a new app icon, the Pagewise level-line mark. Install folders and file names stay the same, so updates keep working. (2a126c81, e0f32099)
- **pdf** Pagewise has a new look: vermilion on paper and ink, eight workspaces centred above the page, side panels that float beside it, a new Home and Settings that list their sections down the left. (8f1e89c0, c8d4ba6b, cfc5f162)
- **pdf** One main menu at the start of the tab strip replaces the row of menu titles on Windows and Linux; the workspaces stay centred and fold to icons in narrow windows. (44f4993a)
- **pdf** Page, zoom, fit and rotation live in one status strip whose controls never move as their values change. (44f4993a, 2d20d5fa)
- **pdf** Side panels share one header, rounded corners and calm, neutral tool icons; the tools list is grouped into Edit, Convert, Organize, Protect and Publish. (311bd943)
- **pdf** One selected style everywhere: selected tools, segmented choices and the current mode share the same ink well, and selected list rows carry a vermilion mark. (2a5ed9e4, 2693a0bc, 70fcbb33)
- **pdf** The quick tools bar is a vertical floating bar beside the page again, grouped into tools, undo and redo, and settings. (a4f57e18)
- **ai** The AI assistant translates a whole article page by page and saves it as Markdown (optionally bilingual), or translates selected text from the selection bar. (ff912d5c)
- **translate** Translate a document paragraph by paragraph from automation (translate_pages). (cf884aaa)
- **print** Printing can convert pages into the printer's colour profile (automation: doc_print color_management app). (81b49120)

**Bug Fixes**

- **pdf** Fix a white window and closing at start-up on older Intel graphics on Windows. (f2df39cb)
- **app** On Windows, setting WGPU_POWER_PREF no longer bypasses the fallback to OpenGL on older GPUs. (dfc32c27)
- **pdf** Updates find the app under both its PSG PDF and Pagewise names. (5900c01b)
- **text** Copied and searched text no longer repeats letters a PDF draws twice in the same place. (d3bac867)
- **text** Chinese text with wide character spacing is no longer copied with spaces between characters. (4c24c28a)
- **text** Text extraction no longer loses digits inside overprinted numbers or adds spaces next to taller letters. (76491f95)
- **text** Text extraction no longer stalls on lines with many spaces beside one very wide glyph. (6443e62c)
- **edit** Editing text on an OCR'd scan now shows the edited words instead of leaving them invisible. (98a30cbc)
- **edit** Artwork whose bounding box lists its corners in another order can be selected and edited. (f508bf65)
- **forms** XFA forms that require dynamic rendering are laid out on open even when saved with their pages, unless signed. (bee7ce8a)
- **forms** Opening an XFA form that is nested very deeply, or whose signature field type is stored indirectly, no longer risks a crash or a re-laid-out signed form. (4c379ffd)
- **ai** AI errors no longer show your API key, and the Translate button says where the selected text is sent. (96ca8b71)
- **ai** Closing a document now stops its translation, so no more requests are sent for it. (99d1b2ea)
- **deps** Update cryptography and parsing libraries to versions without known security advisories. (996d4fd4)

## v0.20.3 (2026-11-21)

**PSG Academic PDF is retired.** From this release on, releases contain PSG PDF only. Installed
copies of PSG Academic PDF keep working but no longer receive updates (6e0cd7023).

**Features**

- **pdf** keep pictures in RTF and flag white redaction covers (93d124c05)
- **pdf** Undo and Redo buttons on the floating toolbar (31a4d9391)

**Bug Fixes**

- **pdf** don't report text drawn on a white box as hidden under it (8de299bfc)
- **platform** confine staging names; private temp dirs for tests and macOS signing (#5923) (aa45913da)
- **fonts** a CMap's codespace ranges are at most four bytes and listed once (#6075) (06a49201a)
- **fonts** the licence policy reads name-table records one at a time within a total allowance (#7044) (00cb44d08)
- **render** resolve TrueType glyphs across Unicode/UCS-4 cmaps, post v2.0 aliases, and truncated FontFlags (#2159) (#2980) (b08d7b1ce)
- **forms** name detected check boxes from the nearer neighbouring label (#2943) (#2953) (696b10543)
- **ui** mirror the macOS title bar when the traffic lights are on the right (RTL system languages) (58ebb9896)
- **ui** Edit ▸ Copy and Paste are enabled for selected comments (#7123) (4a25c833b)
- **edit** preserve source fonts in mixed-script paragraphs (164ef1fc9)
- **xfa** render lines without width as vertical and without height as horizontal (500afb748)
- **sign** a change to a field a signature locks invalidates it (#6757) (4d1ba421d)
- **redact** redact an XObject or font whose /Subtype is a reference (#6750) (81cfa57d1)
- **sign** an unlisted body or an entry that leads nowhere is no permitted change (#6754) (bf24b805b)
- **forms** draw field text the field font cannot hold from the bundled face instead of ? (bfc6a4f25)
- **xfdf** bound field text, look up names, guard tab cells, protect fields (#5937) (cf9909b4d)
- **packaging** keep the macOS signing keychain until packaging signs with it (904b021ee)
- **sign** copy a widget named many times in a locked field once (535a5c8b9)

## v0.20.2 (2026-11-19)

**Other Changes**

- **ci** Retire the automatic FreeBSD checks and run release installation tests for both apps on Windows, macOS and Linux (c20f8eb1)

## v0.20.1 (2026-11-19)

**Features**

- **ui** PSG PDF and PSG Academic PDF now share one design system: the same colours, type, controls and notifications, with each product's own accent. (521db56a)
- **pdf** The PSG PDF home puts Open file and recent documents first, and notifications share the new PSG look. (ba29f945)
- **academic** PSG Academic PDF has a new workspace: dashboard, manuscript forms with a resizable editor and preview, template library, task centre, problems list, recent projects and a dark theme. (61427877)
- **i18n** PSG PDF and PSG Academic PDF support ten interface languages (b89b9ec5, b1adb13c)
- **academic** Let people move the data folder from Settings (1f018f5e)
- **academic** Install TeX automatically and keep it up to date (ab9dbc0c)
- **ui** Both apps use LXGW WenKai for Chinese, Japanese and Latin-script languages, and Gowun Batang for Korean (e4f2a4d5, c96f05b9)
- **pdf** Let people add their own AI provider and API key for the AI assistant (1239cc73)
- **pdf** Export a PDF copy with text converted to outlines, and find available editing, protection and print tools more easily (7f6dd0a7)
- **pdf** Set presentation page transitions from Organize pages (44e2562e)
- **pdf** Preserve rotated text and overlapping artwork more reliably when exporting to Word, recognize small print on large scans, and search long printer lists (ffaf8c11)

**Bug Fixes**

- **academic** PSG Academic PDF fits small windows: an icon navigation rail and pages that no longer run off the edge. (9acef5b2)
- **update** Windows installs update themselves again (ae17f8c0)
- **academic** Open the window on more GPUs and log startup errors (7d577e4a)
- **pdf** Save over an existing PDF on macOS while preserving Finder tags and other extended attributes (3f54f454, e199b281)
- **pdf** Safer handling of damaged and hostile PDFs, more reliable redaction, signatures, forms and printing, and PSG PDF now starts when OPENSSL_ia32cap names a CPU feature the processor lacks (fixes from PdfCraft) (f0ca781b)
- **updates** Installed betas get the next beta instead of saying they're up to date (a1623f01)
- **ui** Link PSG's own websites instead of the upstream project (52748850)
- **ui** Align menu titles with the tool tabs, restore keyboard access letters, and show update download progress in both apps (85013b41, 4e106a8f)
- **ui** Align font controls and order the Simplified Chinese fonts correctly (9a273da8)
- **deps** Use Jiff for the apps' date and time handling (d787ff9a)
- **academic** Download the latest TinyTeX bundle directly from the official release for your platform and report when an installed TeX tool fails its check (a823c7c7)

**Other Changes**

- **website** Improve mobile navigation and make it easier to compare both apps and find the right installer (c9b018fe)

## v0.20.0 (2026-11-15)

**Features**

- **update** PSG PDF and PSG Academic PDF download and install their own updates: each release is signed with PSG's key, and an update installs only after its signature and checksum check out (b39c3c4c)
- **update** Get beta updates: an opt-in beta channel in both apps, confirmed a second time, that updates to the newest release, beta or stable (b39c3c4c)

**Bug Fixes**

- **website** The download buttons download the right file for each product and platform directly (3415365b)

## v0.19.0 (2026-11-15)

**Breaking Changes**

- **release** The PSG PDF Suite installers are replaced by separate PSG PDF and PSG Academic PDF installers. Upgrading PSG PDF replaces the suite; install PSG Academic PDF separately (your projects are kept). (354f3ad1)

**Features**

- **brand** New PSG PDF and PSG Academic PDF logos, generated for every platform from one SVG master (29375dae)
- **academic** Humanities journal template, DOCX import checks and fix hints for TeX problems (f5313388)
- **academic** Source and PDF side by side, bibliography checks, script checks and six interface languages (4dc8d0d1)
- **academic** Check a project's scripts and bibliography from the command line (4458bba4)
- **brand** One PSG design system for both apps, with a Beta badge (36fc320b)
- **release** Branded release pages that flag an incomplete beta (ce1640c1)

**Bug Fixes**

- **macos** The macOS PSG Academic PDF app finds its journal templates in the app bundle (d0f80d75)
- **academic** Refuse a Pandoc too old to convert sandboxed, and say which version is needed (66884ef4)
- **brand** Keep the approved hexagon and outlined page in the small app icons (31409da3)
- **sign** Draw typed signatures in Chinese, Japanese, Korean, Arabic and Hebrew (e6addee8)
- **windows** Show PSG Academic PDF's icon and publisher on its program (041031c5)
- **macos** Name the right product in each app's About panel (03545341)
- **packaging** PSG screenshots and brand colours in software centres (374f196d)

**Other Changes**

- **release** Every push to beta publishes a test build, and each release has a changelog (efd6c11e)
