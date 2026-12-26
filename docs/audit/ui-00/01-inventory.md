# 01 — Interface inventory

Taken from the code on `beta` `b8b31a07d`.

## Entry points

Every menu item, shortcut, palette entry and toolbar button calls `PdfCraftApp::execute`
(`crates/ui-egui/src/commands.rs:115`). `execute` asks `command_enabled` (`commands.rs:85`),
which checks the command's `Needs` gate against the active document and its permissions, then
runs the command inside `pdfcraft_engine::guard`. A panic there becomes the notice "That
didn't work: an internal error stopped it (…). Your documents are unchanged." Each frame is
also wrapped by `frame_guard.rs`, which closes the dialog and palette, keeps the active tab
valid and shows the same notice; three panicking frames in a row end the process.

So gating is already unified. What differs between entry points is only where they are drawn.

## Workspaces (8)

`chrome::WORKSPACES` (`crates/ui-egui/src/chrome.rs`): Read, All tools, Edit, Organize,
Convert, E-Sign, Protect, Publish. All tools lists 61 tool entries, each opening a side panel.

## Dialogs (57)

`Dialog` in `crates/ui-egui/src/state.rs`:

WordCount, CreateImages, Properties, About, Shortcuts, Split, NumberPages, PrinterMarks,
ConvertColours, FixHairlines, PrintReadiness, PageProps, PageTransitions, Protect,
BookmarksFromTextStyles, PageBoxes, Marks, Export, Signature, CommentProps,
AttachmentDescription, ReplacePages, FieldProps, BulkFieldProps, RedactPages, RedactSearch,
RedactProps, RedactApply, Print, Revert, OverwriteChanged, LockSignatures, LinkProps, Extract,
RotatePages, RemoveHidden, Sanitize, Recovery, SummarizeComments, Sign, Optimize,
DuplicateField, FieldTable, AccessibilityOptions, RecognizeText, EnhanceScan, JsConsole,
DocumentJs, Preferences, CompareFiles, ActionWizard, PdfA, CreateStamp, AltText, AuditSpace,
CertificateViewer, PinTool.

## Commands (226)

`pdfcraft_engine::commands::COMMANDS`. By gate: Document 56, Modification 40, Nothing 37,
Annotate 34, Assembly 18, Copying 11, a mark kind 7, HasFields 7, HasComments 3, Undo 2,
PageExtraction 2, HasRedactions 2, and one each for Redo, Unlock, TwoPageView, Security,
ProtectedSecurity, Printing and FillForms.

By menu: File 31, Pages 20, View 15, Edit 13, Help 6. The other 141 have no menu entry and
are reached from the command palette, toolbars and tool panels.

| # | Command | Label | Menu | Shortcut | Needs |
|---|---|---|---|---|---|
| 1 | `view.select_tool` | Select |  |  | Document |
| 2 | `view.hand_tool` | Hand |  |  | Document |
| 3 | `file.open` | Open… | File | cmd O | Nothing |
| 4 | `file.open_recent` | Open Recent | File |  | Nothing |
| 5 | `file.clear_recent` | Clear Recent Files |  |  | Nothing |
| 6 | `file.pin_folder` | Pin folder to Home… | File |  | Nothing |
| 7 | `create.blank` | New blank PDF | File |  | Nothing |
| 8 | `measure.distance` | Measure distance |  |  | Annotate |
| 9 | `measure.perimeter` | Measure perimeter |  |  | Annotate |
| 10 | `measure.area` | Measure area |  |  | Annotate |
| 11 | `measure.scale` | Set measurement scale |  |  | Annotate |
| 12 | `measure.info` | Measurement information |  |  | Document |
| 13 | `measure.snap` | Measurement snapping |  |  | Document |
| 14 | `measure.export` | Export measurements as CSV |  |  | Document |
| 15 | `page.copy` | Copy pages |  |  | Document |
| 16 | `page.cut` | Cut pages |  |  | Assembly |
| 17 | `page.paste` | Paste pages |  |  | Assembly |
| 18 | `create.file` | Create PDF from file… | File |  | Nothing |
| 19 | `create.multiple` | Create PDF from multiple files… | File |  | Nothing |
| 20 | `create.multiple_separate` | Create separate PDFs… | File |  | Nothing |
| 21 | `create.images` | Create PDF from images… | File |  | Nothing |
| 22 | `create.clipboard` | Create PDF from clipboard | File |  | Nothing |
| 23 | `page.combine` | Combine files… | File |  | Nothing |
| 24 | `file.save` | Save | File | cmd S | Document |
| 25 | `file.save_as` | Save as… | File | cmd_shift S | Document |
| 26 | `file.close` | Close file | File | cmd W | Document |
| 27 | `file.close_all` | Close all | File | cmd_shift W | Document |
| 28 | `file.revert` | Revert | File |  | Undo |
| 29 | `print.dialog` | Print… | File | cmd P | Printing |
| 30 | `file.properties` | Document properties… | File | cmd D | Document |
| 31 | `file.word_count` | Word count… | File |  | Copying |
| 32 | `edit.undo` | Undo | Edit | cmd Z | Undo |
| 33 | `edit.redo` | Redo | Edit | cmd_shift Z | Redo |
| 34 | `edit.find` | Find… | Edit | cmd F | Document |
| 35 | `edit.replace` | Replace… | Edit | cmd_shift H | Modification |
| 36 | `edit.advanced_search` | Advanced search… | Edit | cmd_shift F | Document |
| 37 | `view.palette` | Find tools and commands… | View | cmd K | Nothing |
| 38 | `view.layout.single` | Single page |  |  | Document |
| 39 | `view.layout.two_up` | Two-page view |  |  | Document |
| 40 | `view.continuous` | Continuous scrolling |  |  | Document |
| 41 | `view.page_gaps` | Show gaps between pages |  |  | Document |
| 42 | `view.layout.cover` | Show cover page in two-page view |  |  | TwoPageView |
| 43 | `view.fit_width_scrolling` | Fit to width scrolling |  |  | Document |
| 44 | `view.fit_one_page` | Fit one full page |  |  | Document |
| 45 | `view.fit_visible` | Fit visible |  | cmd 3 | Document |
| 46 | `view.marquee_zoom` | Marquee zoom | View |  | Document |
| 47 | `edit.copy` | Copy | Edit |  | Copying |
| 48 | `comment.copy` | Copy comments | Edit |  | Document |
| 49 | `comment.paste` | Paste comments | Edit |  | Annotate |
| 50 | `edit.column_select` | Column select | Edit |  | Document |
| 51 | `edit.snapshot` | Take a snapshot | Edit |  | Copying |
| 52 | `view.full_screen` | Full screen mode | View | cmd L | Document |
| 53 | `view.read_mode` | Read mode | View | Some(Shortcut { command: true, shift: false, mac_ctrl: true, key: "H" }) | Document |
| 54 | `view.split` | Split | View | cmd \\ | Document |
| 55 | `view.toggle_interface` | Show or hide toolbars and panels | View | Some(Shortcut { command: false, shift: false, mac_ctrl: false, key: "F8" }) | Document |
| 56 | `view.next_tab` | Next tab | View | Some(Shortcut { command: false, shift: false, mac_ctrl: true, key: "Tab" }) | Nothing |
| 57 | `view.previous_tab` | Previous tab | View | Some(Shortcut { command: false, shift: true, mac_ctrl: true, key: "Tab" }) | Nothing |
| 58 | `view.previous_view` | Previous view |  | cmd [ | Document |
| 59 | `view.next_view` | Next view |  | cmd ] | Document |
| 60 | `view.focus_page_input` | Go to page… | View | cmd_shift N | Document |
| 61 | `view.side_panel` | Show or hide the side panel | View | Some(Shortcut { command: false, shift: false, mac_ctrl: false, key: "F4" }) | Nothing |
| 62 | `view.tools_pane` | Show or hide the Tools panel | View | Some(Shortcut { command: false, shift: true, mac_ctrl: false, key: "F4" }) | Nothing |
| 63 | `ui.dock.reset` | Reset side panels | View |  | Nothing |
| 64 | `view.theme` | Switch light / dark theme |  |  | Nothing |
| 65 | `view.theme.system` | Use system setting |  |  | Nothing |
| 66 | `view.theme.light` | Light gray |  |  | Nothing |
| 67 | `view.theme.dark` | Dark gray |  |  | Nothing |
| 68 | `comment.list` | Comments panel | View |  | Document |
| 69 | `comment.note` | Add a sticky note |  |  | Annotate |
| 70 | `comment.freetext` | Add a text box |  |  | Annotate |
| 71 | `comment.highlight` | Highlight text |  |  | Annotate |
| 72 | `comment.underline` | Underline text |  |  | Annotate |
| 73 | `comment.strikeout` | Strikethrough text |  |  | Annotate |
| 74 | `comment.squiggly` | Squiggly underline text |  |  | Annotate |
| 75 | `comment.freehand_highlight` | Freehand-Highlight |  |  | Annotate |
| 76 | `comment.ink` | Draw freehand |  |  | Annotate |
| 77 | `comment.line` | Draw a line |  |  | Annotate |
| 78 | `comment.arrow` | Draw an arrow |  |  | Annotate |
| 79 | `comment.square` | Draw a rectangle |  |  | Annotate |
| 80 | `comment.circle` | Draw an oval |  |  | Annotate |
| 81 | `comment.polygon` | Draw a polygon |  |  | Annotate |
| 82 | `comment.polyline` | Draw connected lines |  |  | Annotate |
| 83 | `comment.cloud` | Draw a cloud |  |  | Annotate |
| 84 | `comment.callout` | Add a callout |  |  | Annotate |
| 85 | `comment.caret` | Insert text |  |  | Annotate |
| 86 | `comment.replace` | Replace text |  |  | Annotate |
| 87 | `comment.attach` | Attach a file |  |  | Annotate |
| 88 | `comment.eraser` | Erase drawings |  |  | Annotate |
| 89 | `form.fields` | Form fields panel | View |  | Document |
| 90 | `form.clear` | Clear form | Edit |  | FillForms |
| 91 | `comment.flatten` | Flatten comments |  |  | HasComments |
| 92 | `comment.import` | Import comments… |  |  | Modification |
| 93 | `comment.stamp` | Add a stamp |  |  | Annotate |
| 94 | `comment.export` | Export all comments to data file… |  |  | HasComments |
| 95 | `comment.hide_all` | Hide all comments |  |  | Document |
| 96 | `comment.summarize` | Summarize comments |  |  | HasComments |
| 97 | `form.import_data` | Import form data… |  |  | HasFields |
| 98 | `form.export_data` | Export form data… |  |  | HasFields |
| 99 | `standards.pdfa` | PDF/A… |  |  | Document |
| 100 | `actions.wizard` | Action Wizard… |  |  | Nothing |
| 101 | `actions.distribution` | Prepare for distribution… |  |  | Nothing |
| 102 | `actions.optimize_scans` | Optimize scanned documents… |  |  | Nothing |
| 103 | `doc.compare` | Compare files… |  |  | Document |
| 104 | `form.detect` | Detect form fields |  |  | Modification |
| 105 | `form.merge_data` | Merge data files into spreadsheet… |  |  | Nothing |
| 106 | `form.flatten` | Flatten form fields |  |  | HasFields |
| 107 | `form.prepare` | Prepare a form |  |  | Modification |
| 108 | `form.tab_order.row` | Tab order: by rows |  |  | HasFields |
| 109 | `form.tab_order.column` | Tab order: by columns |  |  | HasFields |
| 110 | `form.tab_order.structure` | Tab order: by document structure |  |  | HasFields |
| 111 | `form.calculation_order` | Calculation order |  |  | Document |
| 112 | `edit.text` | Add text |  |  | Modification |
| 113 | `edit.edit_text` | Edit text & images |  |  | Modification |
| 114 | `edit.link` | Add or edit links |  |  | Modification |
| 115 | `edit.attach` | Attach a file… | Edit |  | Modification |
| 116 | `edit.links_from_urls` | Create links from URLs |  |  | Modification |
| 117 | `edit.remove_links` | Remove all links |  |  | Modification |
| 118 | `edit.bates` | Add Bates numbering… |  |  | Modification |
| 119 | `edit.image` | Add image… |  |  | Modification |
| 120 | `redact.mark` | Redact text and images |  |  | Modification |
| 121 | `redact.pages` | Redact pages… |  |  | Modification |
| 122 | `redact.search` | Find text and redact… |  |  | Modification |
| 123 | `redact.properties` | Redaction properties… |  |  | Document |
| 124 | `redact.apply` | Apply redactions… |  |  | HasRedactions |
| 125 | `redact.clear` | Clear redaction marks |  |  | HasRedactions |
| 126 | `protect.remove_hidden` | Remove hidden information… |  |  | Modification |
| 127 | `redact.sanitize` | Sanitize document… |  |  | Modification |
| 128 | `form.field.properties` | Field properties… |  |  | HasFields |
| 129 | `form.add.text` | Add a text field |  |  | Modification |
| 130 | `form.add.text_table` | Add text field table |  |  | Modification |
| 131 | `form.add.checkbox` | Add a checkbox |  |  | Modification |
| 132 | `form.add.radio` | Add a radio button |  |  | Modification |
| 133 | `form.add.combo` | Add a drop-down list |  |  | Modification |
| 134 | `form.add.list` | Add a list box |  |  | Modification |
| 135 | `form.add.button` | Add a button |  |  | Modification |
| 136 | `form.add.image` | Add an image field |  |  | Modification |
| 137 | `form.add.date` | Add a date field |  |  | Modification |
| 138 | `form.add.signature` | Add a digital signature field |  |  | Modification |
| 139 | `sign.digital` | Digitally sign |  |  | Document |
| 140 | `sign.certify` | Certify (visible signature) |  |  | Document |
| 141 | `sign.certify_invisible` | Certify (invisible signature) |  |  | Document |
| 142 | `sign.validate` | Validate all signatures |  |  | Document |
| 143 | `sign.panel` | Signatures panel | View |  | Document |
| 144 | `sign.fill.text` | Fill & Sign: add text |  |  | Annotate |
| 145 | `sign.fill.check` | Fill & Sign: checkmark |  |  | Annotate |
| 146 | `sign.fill.cross` | Fill & Sign: cross |  |  | Annotate |
| 147 | `sign.fill.dot` | Fill & Sign: dot |  |  | Annotate |
| 148 | `sign.fill.line` | Fill & Sign: line |  |  | Annotate |
| 149 | `sign.fill.date` | Fill & Sign: date |  |  | Annotate |
| 150 | `sign.fill.signature` | Fill & Sign: sign |  |  | Annotate |
| 151 | `sign.fill.initials` | Fill & Sign: initials |  |  | Annotate |
| 152 | `sign.fill.signature.change` | Fill & Sign: change signature |  |  | Nothing |
| 153 | `sign.fill.signature.remove` | Fill & Sign: remove saved signature |  |  | Nothing |
| 154 | `sign.fill.initials.remove` | Fill & Sign: remove saved initials |  |  | Nothing |
| 155 | `sign.fill.initials.change` | Fill & Sign: change initials |  |  | Nothing |
| 156 | `export.image` | Export to image… | File |  | Copying |
| 157 | `optimize.reduce` | Reduce file size… | File |  | Document |
| 158 | `optimize.advanced` | Optimize PDF… | File |  | Document |
| 159 | `optimize.audit` | Audit space usage… |  |  | Document |
| 160 | `export.text` | Export to text… | File |  | Copying |
| 161 | `export.outline_pdf` | Export PDF with outlined text… | File |  | Copying |
| 162 | `export.docx` | Export to Word… | File |  | Copying |
| 163 | `export.pptx` | Export to PowerPoint… | File |  | Copying |
| 164 | `export.html` | Export to HTML… | File |  | Copying |
| 165 | `export.rtf` | Export to RTF… | File |  | Copying |
| 166 | `app.preferences` | Preferences… | Edit | cmd , | Nothing |
| 167 | `tools.js_console` | JavaScript console… |  | cmd J | Document |
| 168 | `tools.document_js` | Document JavaScripts… |  |  | Modification |
| 169 | `ocr.recognize` | Recognize text… |  |  | Modification |
| 170 | `ocr.enhance_camera` | Enhance camera image |  |  | Modification |
| 171 | `ocr.enhance` | Enhance scanned file… |  |  | Modification |
| 172 | `ocr.recognize_batch` | Recognize text in multiple files… |  |  | Nothing |
| 173 | `ocr.correct` | Correct recognized text… |  |  | Document |
| 174 | `a11y.check` | Check for accessibility… |  |  | Document |
| 175 | `a11y.find_untagged` | Find untagged content |  |  | Document |
| 176 | `a11y.autotag` | Automatically tag PDF |  |  | Document |
| 177 | `a11y.report` | Open accessibility report |  |  | Document |
| 178 | `a11y.reading_options` | Change reading options… |  |  | Document |
| 179 | `a11y.alt_text` | Add alternate text… |  |  | Modification |
| 180 | `a11y.autotag_fields` | Tag form fields |  |  | Modification |
| 181 | `a11y.tags` | Tags panel |  |  | Document |
| 182 | `export.all_images` | Export all images… | File |  | Copying |
| 183 | `edit.header_footer` | Add header & footer… |  |  | Modification |
| 184 | `edit.header_footer.update` | Update header & footer… |  |  | Marks(HeaderFooter) |
| 185 | `edit.header_footer.remove` | Remove header & footer |  |  | Marks(HeaderFooter) |
| 186 | `edit.watermark` | Add watermark… |  |  | Modification |
| 187 | `edit.watermark.update` | Update watermark… |  |  | Marks(Watermark) |
| 188 | `edit.watermark.remove` | Remove watermark |  |  | Marks(Watermark) |
| 189 | `edit.background` | Add background… |  |  | Modification |
| 190 | `edit.background.update` | Update background… |  |  | Marks(Background) |
| 191 | `edit.background.remove` | Remove background |  |  | Marks(Background) |
| 192 | `protect.password` | Protect using password… | File |  | Security |
| 193 | `protect.remove` | Remove security | File |  | ProtectedSecurity |
| 194 | `protect.unlock` | Enter permissions password… |  |  | Unlock |
| 195 | `protect.properties` | Security properties… | File |  | Document |
| 196 | `page.organize` | Organize pages | Pages |  | Document |
| 197 | `bookmark.add` | New bookmark | Pages | cmd B | Assembly |
| 198 | `bookmark.from_structure` | New bookmarks from structure | Pages |  | Assembly |
| 199 | `bookmark.from_text_styles` | New bookmarks from text styles… | Pages |  | Assembly |
| 200 | `page.rotate` | Rotate pages clockwise | Pages |  | Assembly |
| 201 | `page.rotate_ccw` | Rotate pages counterclockwise | Pages |  | Assembly |
| 202 | `page.delete` | Delete pages | Pages |  | Assembly |
| 203 | `page.insert_blank` | Insert blank page | Pages |  | Assembly |
| 204 | `page.rotate_dialog` | Rotate pages… | Pages |  | Assembly |
| 205 | `page.duplicate` | Duplicate pages | Pages |  | Assembly |
| 206 | `page.reverse` | Reverse pages | Pages |  | Assembly |
| 207 | `page.crop` | Crop pages | Pages |  | Assembly |
| 208 | `page.boxes` | Set page boxes… | Pages |  | Assembly |
| 209 | `page.insert` | Insert pages from file… | Pages |  | Assembly |
| 210 | `page.replace` | Replace pages… | Pages |  | Assembly |
| 211 | `page.extract` | Extract pages… | Pages |  | PageExtraction |
| 212 | `page.split` | Split document… | Pages |  | PageExtraction |
| 213 | `page.number` | Number pages… | Pages |  | Assembly |
| 214 | `prepress.marks` | Add printer marks… |  |  | Modification |
| 215 | `prepress.readiness` | Print readiness |  |  | Document |
| 216 | `prepress.marks.remove` | Remove printer marks |  |  | Marks(PrinterMarks) |
| 217 | `prepress.convert_colors` | Convert colours… |  |  | Modification |
| 218 | `prepress.hairlines` | Fix hairlines… |  |  | Modification |
| 219 | `page.properties` | Page properties… | Pages |  | Modification |
| 220 | `page.transitions` | Page transitions | Pages |  | Assembly |
| 221 | `help.shortcuts` | Keyboard shortcuts | Help |  | Nothing |
| 222 | `help.app_page` | Pagewise website | Help |  | Nothing |
| 223 | `help.publisher_page` | Panorama Scholarly Group website | Help |  | Nothing |
| 224 | `help.github` | Pagewise on GitHub | Help |  | Nothing |
| 225 | `help.check_updates` | Check for updates… | Help |  | Nothing |
| 226 | `help.about` | About Pagewise | Help |  | Nothing |

