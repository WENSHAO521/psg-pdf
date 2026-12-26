//! Keyboard focus (UI-13): a dialog opened from a control gives the focus back to that control
//! when it closes, so a keyboard user carries on where they were, not at the top of the window.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;

use crate::support::fixtures::pdf_pages;

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.open_bytes("doc.pdf", None, pdf_pages(3)).expect("opens");
        app
    });
    h.run_steps(4);
    crate::support::settle(&mut h);
    h
}

#[test]
fn closing_a_dialog_gives_the_focus_back_to_the_control_it_was_opened_from() {
    let mut h = harness();
    h.get_by_label("Hotbar settings").focus();
    h.run_steps(2);
    assert!(h.get_by_label("Hotbar settings").is_focused(), "the control has the focus");
    assert!(h.state_mut().execute("file.word_count"), "Word count opens");
    h.run_steps(4);
    assert!(h.state().dialog.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(h.state().dialog.is_none(), "Escape closes the dialog");
    assert!(h.get_by_label("Hotbar settings").is_focused(), "the focus is back on the control the dialog was opened from");
}
