//! Every registered command, chosen from a menu, the palette, a toolbar or a shortcut, in the states
//! a user can be in when they choose it: it must never stop with an internal error, neither when it
//! runs nor in the frames that draw what it opened, nor when that is closed again.
//!
//! The guards in `execute` and `frame_guard` keep a panic from ending the app, but the user still
//! sees a notice that an internal problem stopped it and loses the dialog they were in. This
//! sweep finds those paths, so each one is fixed at its cause.

use std::cell::RefCell;
use std::sync::Once;

use egui::Key;
use egui_kittest::Harness;
use pdfcraft_engine::commands::COMMANDS;
use pdfcraft_ui_egui::PdfCraftApp;

use crate::support::fixtures::pdf_pages;

thread_local! {
    /// Panics raised on this test's thread, caught or not, with where they happened.
    static PANICS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record_panics() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
            let what = info
                .payload()
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_default();
            PANICS.with(|p| p.borrow_mut().push(format!("{what} at {at}")));
            previous(info);
        }));
    });
}

fn take_panics() -> Vec<String> {
    PANICS.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

/// What is open when the command is chosen.
#[derive(Clone, Copy, Debug)]
enum State {
    /// Home, nothing open.
    NoDocument,
    /// One three-page document with an edit to undo.
    OneDocument,
    /// Two documents, the second active.
    TwoDocuments,
    /// A password-protected document, its password not yet given: the prompt is open (UI-013).
    Locked,
    /// A damaged document, repaired when it opened (UI-013).
    Damaged,
}

/// [`pdf_pages`] protected with an open password, so it opens to the password prompt.
fn locked_pdf() -> Vec<u8> {
    let mut doc = pdfcraft_cos::Document::open(std::sync::Arc::new(pdf_pages(3))).unwrap();
    doc.set_encryption(&pdfcraft_cos::NewEncryption {
        algorithm: pdfcraft_cos::Algorithm::Aes256,
        user_password: "pw",
        owner_password: "owner",
        permissions: -1,
        encrypt_metadata: true,
        seed: [4; 32],
    })
    .unwrap();
    pdfcraft_cos::write_full(&doc, &Default::default()).unwrap()
}

/// [`pdf_pages`] with its cross-reference table cut off, so it is rebuilt when it opens.
fn damaged_pdf() -> Vec<u8> {
    let mut bytes = pdf_pages(3);
    let xref = bytes.windows(5).rposition(|w| w == b"xref\n").unwrap();
    bytes.truncate(xref);
    bytes.extend_from_slice(b"trailer << /Root 1 0 R >>\n%%EOF\n");
    bytes
}

fn harness(state: State) -> Harness<'static, PdfCraftApp> {
    let dir = std::env::temp_dir().join(format!("pdfcraft-click-sweep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out.pdf").to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        // Help ▸ Check for updates is one of the commands swept: answer it here, never from the network.
        app.set_update_source(std::sync::Arc::new(|| Ok(None)));
        // A picked file is prepared on the frame that asks for it, not on a worker thread the
        // sweep might not wait for.
        app.run_inline = true;
        match state {
            State::NoDocument => {}
            State::OneDocument => {
                app.open_bytes("doc.pdf", None, pdf_pages(3)).unwrap();
                app.apply_edit(pdfcraft_engine::Edit::RotatePages { pages: vec![0], degrees: 90 });
            }
            State::TwoDocuments => {
                app.open_bytes("a.pdf", None, pdf_pages(2)).unwrap();
                app.open_bytes("b.pdf", None, pdf_pages(3)).unwrap();
            }
            State::Locked => {
                app.open_bytes("locked.pdf", None, locked_pdf()).unwrap();
            }
            State::Damaged => {
                app.open_bytes("damaged.pdf", None, damaged_pdf()).unwrap();
            }
        }
        // A command that asks for a file gets a cancelled picker; one that saves writes here.
        app.pick_override = Some(Vec::new());
        app.save_override = Some(out.clone());
        app
    });
    h.run_steps(3);
    h
}

/// Commands this sweep leaves out, each with why.
const SKIP: &[(&str, &str)] = &[
    // Reads the system clipboard, which a headless test has none of.
    ("create.clipboard", "system clipboard"),
];

/// The toast the user sees, with its details, if it reports an internal error.
fn internal_error(h: &Harness<'static, PdfCraftApp>) -> Option<String> {
    let app = h.state();
    (app.toast_kind == pdfcraft_ui_egui::NoticeKind::Internal)
        .then(|| format!("{} {}", app.toast.as_ref().map(|t| t.0.as_str()).unwrap_or_default(), app.toast_details.as_deref().unwrap_or_default()))
}

/// Run `id` in `state`, draw what it opened, then close it with Escape: what went wrong, if anything.
fn sweep_one(id: &str, state: State) -> Option<String> {
    let mut h = harness(state);
    take_panics();
    h.state_mut().execute(id);
    let mut seen = internal_error(&h);
    for _ in 0..4 {
        if seen.is_some() {
            break;
        }
        h.step();
        seen = internal_error(&h);
    }
    if seen.is_none() {
        h.key_press(Key::Escape);
        h.run_steps(2);
        seen = internal_error(&h);
    }
    let panics = take_panics();
    match (seen, panics.is_empty()) {
        (None, true) => None,
        (toast, _) => Some(format!("{id} in {state:?}: {} | panics: {}", toast.unwrap_or_default(), panics.join(" ; "))),
    }
}

#[test]
fn no_command_stops_with_an_internal_error_in_any_state() {
    record_panics();
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if SKIP.iter().any(|(id, _)| *id == spec.id) {
            continue;
        }
        for state in [State::NoDocument, State::OneDocument, State::TwoDocuments] {
            if let Some(f) = sweep_one(spec.id, state) {
                failures.push(f);
            }
        }
    }
    assert!(failures.is_empty(), "{} command runs stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}

/// A command that opens a dialog, then the document closes under it (Close file from the menu bar,
/// which stays reachable): the dialog must not act on, or draw from, a tab that is gone.
#[test]
fn closing_the_document_under_an_open_dialog_is_not_an_internal_error() {
    record_panics();
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if SKIP.iter().any(|(id, _)| *id == spec.id) || spec.id.starts_with("file.close") {
            continue;
        }
        let mut h = harness(State::TwoDocuments);
        take_panics();
        h.state_mut().execute(spec.id);
        h.run_steps(2);
        if h.state().dialog.is_none() {
            continue;
        }
        // Close the tab the dialog was opened for, as a background close (a file deleted on disk,
        // a script) would, then keep drawing.
        h.state_mut().execute("file.close");
        h.run_steps(3);
        let seen = internal_error(&h);
        let panics = take_panics();
        if seen.is_some() || !panics.is_empty() {
            failures.push(format!("{}: {} | panics: {}", spec.id, seen.unwrap_or_default(), panics.join(" ; ")));
        }
    }
    assert!(failures.is_empty(), "{} dialogs failed after their document closed:\n{}", failures.len(), failures.join("\n"));
}

/// Roles a person clicks.
fn clickable(role: egui::accesskit::Role) -> bool {
    use egui::accesskit::Role;
    matches!(role, Role::Button | Role::CheckBox | Role::RadioButton | Role::ComboBox | Role::Link | Role::MenuItem | Role::Tab | Role::Switch)
}

/// Controls this sweep doesn't press, by the start of their label: they hand the job to the
/// world outside the test (a printer, the network, an installer), which a sweep must not do.
const NOT_PRESSED: &[&str] = &["Print", "Send to printer", "Check for updates", "Download", "Install", "Restart", "Quit", "Exit"];

/// Controls of one window this sweep doesn't press: (the window's name, the start of the
/// control's label). The Print dialog's Page Setup… and Properties… open the printer driver's own
/// window, which on Windows waits for a person on the test's thread (the test runner's virtual
/// printers have one), so the sweep never ends there.
const NOT_PRESSED_IN: &[(&str, &str)] = &[("print.dialog", "Page Setup"), ("print.dialog", "Properties")];

/// The controls a person can press in the window as `setup` leaves it: role, label, and which of
/// the controls with that role and label it is.
fn controls(h: &Harness<'static, PdfCraftApp>) -> Vec<(egui::accesskit::Role, String, usize)> {
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut seen: Vec<(egui::accesskit::Role, String, usize)> = Vec::new();
    for node in h.query_all_by(|n| clickable(n.role()) && !n.is_disabled()) {
        let ak = node.accesskit_node();
        let (role, label) = (ak.role(), ak.label().unwrap_or_default());
        if label.is_empty() || NOT_PRESSED.iter().any(|p| label.starts_with(p)) {
            continue;
        }
        let nth = seen.iter().filter(|(r, l, _)| *r == role && *l == label).count();
        seen.push((role, label, nth));
    }
    seen
}

/// Press each control `setup` leaves showing, each in a fresh window, and draw what follows.
fn press_every_control(name: &str, setup: &dyn Fn() -> Option<Harness<'static, PdfCraftApp>>) -> Vec<String> {
    press_new_controls(name, &[], setup)
}

/// [`press_every_control`], leaving out the controls in `already`: those a test pressed in the
/// window `setup` started from.
fn press_new_controls(
    name: &str,
    already: &[(egui::accesskit::Role, String, usize)],
    setup: &dyn Fn() -> Option<Harness<'static, PdfCraftApp>>,
) -> Vec<String> {
    use egui_kittest::kittest::Queryable;
    let Some(h) = setup() else { return Vec::new() };
    let mut targets = controls(&h);
    targets.retain(|t| !already.contains(t));
    targets.retain(|(_, label, _)| !NOT_PRESSED_IN.iter().any(|(window, p)| *window == name && label.starts_with(p)));
    drop(h);
    let mut failures = Vec::new();
    for (role, label, nth) in targets {
        let Some(mut h) = setup() else { continue };
        take_panics();
        let Some(node) = h.query_all_by(|n| n.role() == role && n.label().as_deref() == Some(label.as_str()) && !n.is_disabled()).nth(nth) else {
            continue;
        };
        node.click();
        let mut seen = None;
        for _ in 0..4 {
            h.step();
            seen = internal_error(&h);
            if seen.is_some() {
                break;
            }
        }
        if seen.is_none() {
            h.key_press(Key::Escape);
            h.run_steps(2);
            seen = internal_error(&h);
        }
        let panics = take_panics();
        if seen.is_some() || !panics.is_empty() {
            failures.push(format!("{name}: {role:?} {label:?} #{nth}: {} | panics: {}", seen.unwrap_or_default(), panics.join(" ; ")));
        }
    }
    failures
}

/// The workspaces of the mode bar, by their labels.
const WORKSPACES: &[&str] = &["Read", "All tools", "Edit", "Organize", "Convert", "E-Sign", "Protect", "Publish"];

#[test]
fn no_control_in_home_or_a_workspace_stops_with_an_internal_error() {
    use egui_kittest::kittest::Queryable;
    record_panics();
    let mut failures = press_every_control("Home", &|| Some(harness(State::NoDocument)));
    for workspace in WORKSPACES {
        failures.extend(press_every_control(workspace, &|| {
            let mut h = harness(State::OneDocument);
            let pill = h.query_all_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(*workspace)).next()?;
            pill.click();
            h.run_steps(3);
            Some(h)
        }));
    }
    assert!(failures.is_empty(), "{} presses stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn no_control_in_any_dialog_stops_with_an_internal_error() {
    record_panics();
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if SKIP.iter().any(|(id, _)| *id == spec.id) {
            continue;
        }
        let setup = || {
            let mut h = harness(State::OneDocument);
            h.state_mut().execute(spec.id);
            h.run_steps(3);
            h.state().dialog.is_some().then_some(h)
        };
        failures.extend(press_every_control(spec.id, &setup));
    }
    assert!(failures.is_empty(), "{} presses in dialogs stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}

/// A document and a picture on disk, for the commands that ask for files.
fn files_to_pick() -> (String, String) {
    let dir = std::env::temp_dir().join(format!("pdfcraft-click-sweep-in-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pdf = dir.join("picked.pdf");
    std::fs::write(&pdf, pdf_pages(2)).unwrap();
    let png = dir.join("picked.png");
    image::RgbImage::from_pixel(40, 30, image::Rgb([200, 60, 40])).save(&png).unwrap();
    (pdf.to_string_lossy().into_owned(), png.to_string_lossy().into_owned())
}

/// The commands that ask for files (or a folder) through a picker.
const PICKERS: &[&str] = &[
    "file.open",
    "file.pin_folder",
    "page.combine",
    "page.insert",
    "page.replace",
    "file.save_as",
    "create.file",
    "create.images",
    "create.multiple",
    "create.multiple_separate",
    "a11y.report",
    "ocr.recognize_batch",
    "form.merge_data",
    "export.docx",
    "export.pptx",
    "export.xlsx",
    "export.html",
    "export.rtf",
    "measure.export",
];

/// The commands that ask for files, given a real document and a real picture rather than a
/// cancelled picker: what they open must draw, and every control in it must work.
#[test]
fn commands_given_files_and_their_dialogs_do_not_stop_with_an_internal_error() {
    record_panics();
    for id in PICKERS {
        assert!(COMMANDS.iter().any(|s| s.id == *id), "{id} is still a command");
    }
    let (pdf, png) = files_to_pick();
    let mut failures = Vec::new();
    for spec in COMMANDS.iter().filter(|s| PICKERS.contains(&s.id)) {
        for (kind, file) in [("pdf", &pdf), ("png", &png)] {
            for state in [State::NoDocument, State::OneDocument] {
                let name = format!("{} given a {kind} in {state:?}", spec.id);
                let setup = || {
                    let mut h = harness(state);
                    h.state_mut().pick_override = Some(vec![file.clone()]);
                    let before = h.state().views.len();
                    take_panics();
                    h.state_mut().execute(spec.id);
                    h.run_steps(4);
                    // Whether the command took the file: it opened something or asked something.
                    let used = h.state().dialog.is_some() || h.state().views.len() != before;
                    (h, used)
                };
                // The command itself, whatever it did with the file, then each control in what
                // it opened.
                let (h, used) = setup();
                let panics = take_panics();
                if let Some(toast) = internal_error(&h).or_else(|| (!panics.is_empty()).then(|| panics.join(" ; "))) {
                    failures.push(format!("{name}: {toast}"));
                    continue;
                }
                if used && h.state().dialog.is_some() {
                    drop(h);
                    failures.extend(press_every_control(&name, &|| Some(setup().0)));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} file commands stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}

/// Each tool of All tools opens its panel; every control in that panel must work too.
#[test]
fn no_control_in_any_tool_panel_stops_with_an_internal_error() {
    use egui_kittest::kittest::Queryable;
    record_panics();
    let all_tools = || {
        let mut h = harness(State::OneDocument);
        let pill = h.query_all_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("All tools")).next()?;
        pill.click();
        h.run_steps(3);
        Some(h)
    };
    let Some(h) = all_tools() else { panic!("the mode bar has All tools") };
    let base = controls(&h);
    drop(h);
    let mut failures = Vec::new();
    for (role, label, nth) in base.clone() {
        let open_tool = || {
            let mut h = all_tools()?;
            let node = h.query_all_by(|n| n.role() == role && n.label().as_deref() == Some(label.as_str()) && !n.is_disabled()).nth(nth)?;
            node.click();
            h.run_steps(3);
            Some(h)
        };
        failures.extend(press_new_controls(&format!("All tools > {label}"), &base, &open_tool));
    }
    assert!(failures.is_empty(), "{} presses in tool panels stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}

/// A document whose security allows printing alone: no permissions password is entered, so
/// nothing in it may change.
fn print_only() -> Vec<u8> {
    let mut doc = pdfcraft_cos::Document::open(std::sync::Arc::new(pdf_pages(3))).unwrap();
    doc.set_encryption(&pdfcraft_cos::NewEncryption {
        algorithm: pdfcraft_cos::Algorithm::Aes256,
        user_password: "",
        owner_password: "owner",
        permissions: 0b0100,
        encrypt_metadata: true,
        seed: [5; 32],
    })
    .unwrap();
    pdfcraft_cos::write_full(&doc, &Default::default()).unwrap()
}

/// Menus, shortcuts, the palette and toolbars all go through one gate, so a command the
/// document's security forbids must not change it by any of them, nor by the dialog it opens and
/// its default button (Enter).
#[test]
fn no_command_changes_a_document_whose_security_forbids_it() {
    record_panics();
    let bytes = print_only();
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if SKIP.iter().any(|(id, _)| *id == spec.id) {
            continue;
        }
        let bytes = bytes.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
            let mut app = PdfCraftApp::new();
            app.set_option("language", "en").unwrap();
            // Help ▸ Check for updates is one of the commands run: answer it here, never from the
            // network, and prepare a picked file on the frame that asks for it.
            app.set_update_source(std::sync::Arc::new(|| Ok(None)));
            app.run_inline = true;
            app.open_bytes("restricted.pdf", None, bytes.clone()).unwrap();
            app.pick_override = Some(Vec::new());
            app
        });
        h.run_steps(3);
        let id = h.state().views[0].id;
        // Unsaved changes, not the edit generation: viewing choices such as Hide all comments
        // redraw the pages through it without changing the file.
        let generation = |h: &Harness<'static, PdfCraftApp>| h.state().session.get(id).map(|d| d.dirty);
        let before = generation(&h);
        take_panics();
        h.state_mut().execute(spec.id);
        h.run_steps(3);
        h.key_press(Key::Enter);
        h.run_steps(3);
        let after = generation(&h);
        let error = internal_error(&h);
        let panics = take_panics();
        if after != before && after.is_some() {
            failures.push(format!("{}: changed the document ({before:?} -> {after:?})", spec.id));
        }
        if error.is_some() || !panics.is_empty() {
            failures.push(format!("{}: {} | panics: {}", spec.id, error.unwrap_or_default(), panics.join(" ; ")));
        }
    }
    assert!(failures.is_empty(), "{} commands got past the document's security:\n{}", failures.len(), failures.join("\n"));
}

/// The egui key a registered shortcut names (`"Delete"`, `"F4"`, `"["`, `"−"`…).
fn shortcut_key(name: &str) -> Option<Key> {
    Key::from_name(name).or(match name {
        "−" => Some(Key::Minus),
        "+" => Some(Key::Plus),
        _ => None,
    })
}

/// Every registered shortcut pressed as keys, not run by its command id (UI-013): the keyboard
/// path (focus, the gate on text fields and dialogs, the view's own keys) must never stop with an
/// internal error either, with nothing open, one document or two.
#[test]
fn no_shortcut_pressed_as_keys_stops_with_an_internal_error() {
    record_panics();
    let mut failures = Vec::new();
    let mut pressed = 0;
    for spec in COMMANDS {
        let Some(shortcut) = spec.shortcut else { continue };
        if SKIP.iter().any(|(id, _)| *id == spec.id) {
            continue;
        }
        let key = shortcut_key(shortcut.key).unwrap_or_else(|| panic!("{}: no egui key for {:?}", spec.id, shortcut.key));
        let mut modifiers = egui::Modifiers::NONE;
        if shortcut.command {
            modifiers |= egui::Modifiers::COMMAND;
        }
        if shortcut.shift {
            modifiers |= egui::Modifiers::SHIFT;
        }
        // The ⌃ the registry asks for on top of ⌘ (next and previous tab, Read mode).
        if shortcut.mac_ctrl {
            modifiers |= egui::Modifiers::CTRL;
        }
        for state in [State::NoDocument, State::OneDocument, State::TwoDocuments] {
            let mut h = harness(state);
            h.ctx.set_os(egui::os::OperatingSystem::Windows);
            take_panics();
            let active = h.state().active;
            h.key_press_modifiers(modifiers, key);
            pressed += 1;
            // The keys are the ones the registry listens for: the tab shortcuts move between the
            // two documents rather than keyboard focus.
            if matches!(state, State::TwoDocuments) && matches!(spec.id, "view.next_tab" | "view.previous_tab") {
                h.step();
                if h.state().active == active {
                    failures.push(format!("{} ({modifiers:?} {key:?}) did not switch documents", spec.id));
                }
            }
            let mut seen = None;
            for _ in 0..4 {
                h.step();
                seen = internal_error(&h);
                if seen.is_some() {
                    break;
                }
            }
            if seen.is_none() {
                h.key_press(Key::Escape);
                h.run_steps(2);
                seen = internal_error(&h);
            }
            let panics = take_panics();
            if seen.is_some() || !panics.is_empty() {
                failures.push(format!(
                    "{} ({modifiers:?} {key:?}) in {state:?}: {} | panics: {}",
                    spec.id,
                    seen.unwrap_or_default(),
                    panics.join(" ; ")
                ));
            }
        }
    }
    assert!(pressed > 50, "the shortcuts were pressed ({pressed})");
    assert!(failures.is_empty(), "{} shortcuts stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}

/// Right-click at `at` and draw the menu that opens.
fn right_click_at(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2) {
    crate::support::input::one_frame(h, [egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        let button = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
        crate::support::input::one_frame(h, [button]);
    }
    h.run_steps(2);
}

/// The centre of the first node whose name `label` matches (a text label keeps its text as its
/// value).
fn centre_of(h: &Harness<'static, PdfCraftApp>, label: impl Fn(&str) -> bool) -> Option<egui::Pos2> {
    use egui_kittest::kittest::Queryable;
    h.query_all_by(|n| n.label().or_else(|| n.value()).is_some_and(|l| label(&l))).next().map(|n| n.rect().center())
}

/// Where a person right-clicks in the window: a name, the window that shows it, and the point
/// to right-click there.
type MenuTarget = (&'static str, fn() -> Harness<'static, PdfCraftApp>, fn(&Harness<'static, PdfCraftApp>) -> Option<egui::Pos2>);

const MENU_TARGETS: &[MenuTarget] = &[
    ("document tab", || harness(State::TwoDocuments), |h| centre_of(h, |l| l == "b.pdf")),
    ("theme button", || harness(State::OneDocument), |h| centre_of(h, |l| l.starts_with("Display theme"))),
    // The middle of the window is on the first page, beside the Tools panel.
    ("page", || harness(State::OneDocument), |_| Some(egui::pos2(760.0, 420.0))),
    (
        "page thumbnail",
        || {
            let mut h = harness(State::OneDocument);
            h.state_mut().set_option("panel", "pages").unwrap();
            h.run_steps(3);
            h
        },
        |h| centre_of(h, |l| l.starts_with("Page 2")),
    ),
    (
        "organize grid",
        || {
            let mut h = harness(State::OneDocument);
            h.state_mut().set_option("organize", "on").unwrap();
            h.run_steps(3);
            h
        },
        |h| centre_of(h, |l| l == "Page 2"),
    ),
    (
        "comment",
        || {
            use pdfcraft_engine::{Edit, NewAnnotation, Shape, Style};
            let mut h = harness(State::OneDocument);
            // Most of the 300 × 200 page, so the page's middle is on it.
            let shape = Shape::Rectangle { rect: [20.0, 20.0, 280.0, 180.0] };
            let note =
                NewAnnotation { page: 0, style: Style::default_for(&shape), shape, contents: "Check this figure".into(), author: "Ada".into() };
            h.state_mut().apply_edit(Edit::AddAnnotation(note));
            h.run_steps(3);
            h
        },
        |_| Some(egui::pos2(760.0, 420.0)),
    ),
    (
        "bookmark",
        || {
            let mut h = harness(State::OneDocument);
            let mark =
                pdfcraft_engine::Edit::AddBookmark { parent: Vec::new(), index: 0, title: "Chapter one".into(), page: 1, left: None, top: None };
            h.state_mut().apply_edit(mark);
            h.state_mut().set_option("panel", "bookmarks").unwrap();
            h.run_steps(3);
            h
        },
        |h| centre_of(h, |l| l == "Chapter one"),
    ),
];

/// Every item of every right-click menu in the window (UI-013): the tab strip, the theme button,
/// a page, a thumbnail and the page grid. Each item is chosen in a fresh window, and neither the
/// choice nor what it opens may stop with an internal error.
#[test]
fn no_right_click_menu_item_stops_with_an_internal_error() {
    use egui_kittest::kittest::Queryable;
    record_panics();
    let mut failures = Vec::new();
    for (name, setup, target) in MENU_TARGETS {
        let mut h = setup();
        let before = controls(&h);
        let at = target(&h).unwrap_or_else(|| panic!("{name}: nothing to right-click"));
        right_click_at(&mut h, at);
        let mut items = controls(&h);
        items.retain(|c| !before.contains(c));
        assert!(!items.is_empty(), "{name}: the right-click opened a menu");
        drop(h);
        for (role, label, nth) in items {
            let mut h = setup();
            take_panics();
            right_click_at(&mut h, at);
            let Some(item) = h.query_all_by(|n| n.role() == role && n.label().as_deref() == Some(label.as_str()) && !n.is_disabled()).nth(nth) else {
                continue;
            };
            item.click();
            let mut seen = None;
            for _ in 0..4 {
                h.step();
                seen = internal_error(&h);
                if seen.is_some() {
                    break;
                }
            }
            if seen.is_none() {
                h.key_press(Key::Escape);
                h.run_steps(2);
                seen = internal_error(&h);
            }
            let panics = take_panics();
            if seen.is_some() || !panics.is_empty() {
                failures.push(format!("{name}: {role:?} {label:?} #{nth}: {} | panics: {}", seen.unwrap_or_default(), panics.join(" ; ")));
            }
        }
    }
    assert!(failures.is_empty(), "{} menu items stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}

/// Every command, every shortcut and every control in the window while a password-protected
/// document waits for its password, and with a damaged document that was repaired (UI-013).
#[test]
fn nothing_stops_with_an_internal_error_on_a_locked_or_damaged_document() {
    record_panics();
    let mut failures = Vec::new();
    for state in [State::Locked, State::Damaged] {
        {
            let h = harness(state);
            match state {
                State::Locked => assert!(h.state().password_prompt.is_some(), "the locked document asks for its password"),
                _ => assert_eq!(h.state().views.len(), 1, "the damaged document opens"),
            }
        }
        for spec in COMMANDS {
            if SKIP.iter().any(|(id, _)| *id == spec.id) {
                continue;
            }
            failures.extend(sweep_one(spec.id, state));
        }
        failures.extend(press_every_control(&format!("{state:?}"), &|| Some(harness(state))));
    }
    assert!(failures.is_empty(), "{} runs or presses stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}

/// The commands whose work, once a control in their window starts it, runs off the window's
/// thread (OCR, export, optimize, the action wizard, word count, printing).
const LONG_TASKS: &[&str] = &[
    "ocr.recognize",
    "ocr.recognize_batch",
    "ocr.correct",
    "export.text",
    "export.image",
    "export.all_images",
    "optimize.reduce",
    "optimize.advanced",
    "actions.distribution",
    "actions.optimize_scans",
    "actions.make_accessible",
    "actions.archive",
    "file.word_count",
    "print.dialog",
];

/// The worker threads of this process the long tasks name, by thread id (Linux only: elsewhere
/// none are seen, and the sweep doesn't count work left running).
fn task_workers() -> Vec<String> {
    let Ok(tasks) = std::fs::read_dir("/proc/self/task") else { return Vec::new() };
    tasks
        .flatten()
        .filter(|t| std::fs::read_to_string(t.path().join("comm")).is_ok_and(|name| name.starts_with("pdfcraft-") || name.starts_with("word-count")))
        .map(|t| t.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Leave a document while its work may still run: switch to the other tab and back and close
/// the one the work was for, all before another frame, then keep drawing while the work finishes.
/// What went wrong, if anything, and whether a worker started for it was still running when the
/// document closed.
fn leave_while_running(h: &mut Harness<'static, PdfCraftApp>, workers_before: &[String]) -> (Option<String>, bool) {
    let mut seen = internal_error(h);
    if seen.is_none() {
        for step in ["view.previous_tab", "view.next_tab", "file.close"] {
            h.state_mut().execute(step);
        }
    }
    let running = task_workers().iter().any(|w| !workers_before.contains(w));
    // A close prompt for an edited document: leave it unanswered and go on drawing.
    for _ in 0..60 {
        if seen.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
        seen = internal_error(h);
    }
    if seen.is_none() {
        h.key_press(Key::Escape);
        h.run_steps(2);
        seen = internal_error(h);
    }
    (seen, running)
}

/// Every control in the window of each long task, pressed, and right after it the document is
/// switched away from and closed while the work it started may still run (UI-013).
#[test]
fn leaving_a_document_while_its_work_runs_stops_with_no_internal_error() {
    use egui_kittest::kittest::Queryable;
    record_panics();
    let mut failures = Vec::new();
    let mut pressed = 0;
    let mut left_running = 0;
    for id in LONG_TASKS {
        assert!(COMMANDS.iter().any(|spec| spec.id == *id), "{id} is a command");
        let setup = || {
            let mut h = harness(State::TwoDocuments);
            // The work runs on its own thread, as in the app, so the document can close under it.
            h.state_mut().run_inline = false;
            h.state_mut().execute(id);
            h.run_steps(2);
            h
        };
        // Leaving right after the command, before any control is pressed.
        {
            let mut h = setup();
            take_panics();
            let (seen, _) = leave_while_running(&mut h, &task_workers());
            let panics = take_panics();
            if seen.is_some() || !panics.is_empty() {
                failures.push(format!("{id}: {} | panics: {}", seen.unwrap_or_default(), panics.join(" ; ")));
            }
        }
        let before = controls(&harness(State::TwoDocuments));
        let mut targets = controls(&setup());
        targets.retain(|t| !before.contains(t));
        targets.retain(|(_, label, _)| !NOT_PRESSED_IN.iter().any(|(window, p)| window == id && label.starts_with(p)));
        for (role, label, nth) in targets {
            let mut h = setup();
            take_panics();
            let Some(node) = h.query_all_by(|n| n.role() == role && n.label().as_deref() == Some(label.as_str()) && !n.is_disabled()).nth(nth) else {
                continue;
            };
            let workers_before = task_workers();
            node.click();
            h.step();
            pressed += 1;
            let (seen, running) = leave_while_running(&mut h, &workers_before);
            left_running += usize::from(running);
            let panics = take_panics();
            if seen.is_some() || !panics.is_empty() {
                failures.push(format!("{id}: {role:?} {label:?} #{nth}: {} | panics: {}", seen.unwrap_or_default(), panics.join(" ; ")));
            }
        }
    }
    assert!(pressed > 30, "the long tasks' windows showed controls to press ({pressed})");
    if cfg!(target_os = "linux") {
        assert!(left_running > 0, "some presses started work that was still running when its document closed");
    }
    assert!(failures.is_empty(), "{} presses stopped with an internal error:\n{}", failures.len(), failures.join("\n"));
}
