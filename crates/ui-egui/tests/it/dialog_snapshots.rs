//! Snapshot tests of the main dialogs and the home page (UI-14): each opens on a synthetic document
//! and its AccessKit tree (roles, labels, values and states) is compared with a text file in
//! `tests/snapshots/`, as the side panels' are (`panel_snapshots`). Text, not pixels: the same on
//! every platform and GPU, and a reviewer reads a change in the diff. Adding, removing, renaming
//! or disabling a control is a change; moving one is not.
//!
//! `UPDATE_SNAPSHOTS=1 cargo test -p pdfcraft-ui-egui --test it dialog_snapshots` rewrites the files.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_ui_egui::PdfCraftApp;

use crate::panel_snapshots::describe;

fn harness(doc: bool) -> Harness<'static, PdfCraftApp> {
    // Shortcut labels follow the reported OS, so pin it; the snapshots then match on every host.
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_os(egui::os::OperatingSystem::Nix).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        // Background work (Word count's counting) finishes before the frame that shows it, so
        // the snapshot is of the result, not of "Counting words…", however loaded the runner.
        app.run_inline = true;
        if doc {
            app.open_bytes("sample.pdf", None, crate::support::fixtures::pdf_pages(3)).expect("opens");
        }
        app
    });
    h.run_steps(6);
    h
}

/// Compares `got` with `tests/snapshots/<name>.txt`, or writes it with `UPDATE_SNAPSHOTS`.
fn check(name: &str, got: &str) -> Result<(), String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots").join(format!("{name}.txt"));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, got).unwrap();
        return Ok(());
    }
    match std::fs::read_to_string(&path) {
        Ok(want) if want == got => Ok(()),
        Ok(want) => Err(format!("{name} differs from {}\n--- want\n{want}\n--- got\n{got}", path.display())),
        Err(e) => Err(format!("{}: {e}\n--- got\n{got}", path.display())),
    }
}

/// The open dialog's tree: every node inside the dialog's card whose parent is not, in order.
fn dialog_tree(h: &Harness<'static, PdfCraftApp>) -> String {
    let card = h.ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("dialog").with("card"))).expect("a dialog is open").expand(1.0);
    let inside = |n: &egui_kittest::Node<'_>| n.accesskit_node().bounding_box().is_some() && card.contains_rect(n.rect());
    let mut out = String::new();
    for node in h.query_all_by(|_| true) {
        if inside(&node) && !node.parent().is_some_and(|p| inside(&p)) {
            describe(&node, 0, &mut out);
        }
    }
    out
}

/// The dialogs a user reaches most, by the command that opens them, and their snapshot names.
/// Print is left out: its printer list is the host's.
const DIALOGS: [(&str, &str); 4] = [
    ("app.preferences", "dialog_preferences"),
    ("file.word_count", "dialog_word_count"),
    ("page.extract", "dialog_extract_pages"),
    ("protect.password", "dialog_protect"),
];

#[test]
fn the_main_dialogs_keep_their_controls() {
    let mut failures = Vec::new();
    for (command, name) in DIALOGS {
        let mut h = harness(true);
        // Read mode puts the quick tools away, so the hotbar doesn't show through a wide dialog.
        assert!(h.state_mut().execute("view.read_mode"));
        h.run_steps(3);
        assert!(h.state_mut().execute(command), "{command} runs");
        h.run_steps(6);
        if let Err(e) = check(name, &dialog_tree(&h)) {
            failures.push(e);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The home page itself, without the window's top bar, whose menu differs on macOS.
#[test]
fn the_home_page_keeps_its_controls() {
    let h = harness(false);
    let welcome =
        h.query_all_by_value("Welcome to Panopage").find(|n| n.accesskit_node().role() == egui::accesskit::Role::Label).expect("the welcome");
    // The pane the welcome sits in: the home page.
    let mut page = welcome.parent().expect("the home page holds its welcome");
    while page.accesskit_node().role() != egui::accesskit::Role::Pane {
        page = page.parent().expect("the home page is a pane");
    }
    let mut out = String::new();
    describe(&page, 0, &mut out);
    check("home", &out).unwrap();
}
