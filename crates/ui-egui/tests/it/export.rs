//! Export a PDF ▸ Image and Text from the real shell (egui_kittest).

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;

const FIXTURE: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 200 100] >> endobj
3 0 obj << /Type /Page /Parent 2 0 R >> endobj
4 0 obj << /Type /Page /Parent 2 0 R >> endobj
trailer << /Root 1 0 R >>
%%EOF";

#[test]
fn export_dialogs_write_images_and_text() {
    let dir = std::env::temp_dir().join(format!("pdfcraft-export-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.clone();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.open_bytes("doc.pdf", None, FIXTURE.to_vec()).unwrap();
        app.export_dir_override = Some(d.to_string_lossy().into_owned());
        app
    });
    h.run_steps(4);
    assert!(h.state_mut().execute("export.image"));
    h.run_steps(2);
    h.get_by_label("Export to Image");
    h.get_by_label("Export").click();
    h.run_steps(4);
    assert!(dir.join("doc_page_1.png").exists() && dir.join("doc_page_2.png").exists());
    h.get_by_label_contains("Exported 2 images");
    assert!(h.state_mut().execute("export.text"));
    h.run_steps(2);
    h.get_by_label("Export").click();
    h.run_steps(4);
    assert!(dir.join("doc.txt").exists());
    // Export all images: this document has none, and says so.
    assert!(h.state_mut().execute("export.all_images"));
    h.run_steps(2);
    h.get_by_label("Export All Images");
    h.get_by_label("Export").click();
    h.run_steps(4);
    h.get_by_label_contains("Exported 0 images");
}

/// Output preview: the page's ink is read off its separation, plate by plate, and the total-ink
/// limit can be marked.
#[test]
fn output_preview_shows_the_pages_ink() {
    let body = "0 0 0 rg 10 10 50 50 re f 1 0 0 rg 100 10 50 50 re f";
    let pdf = format!(
        "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >> endobj\n\
         4 0 obj << /Length {} >> stream\n{body}\nendstream endobj\ntrailer << /Root 1 0 R >>\n%%EOF",
        body.len()
    );
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.open_bytes("ink.pdf", None, pdf.into_bytes()).unwrap();
        // Separate on this thread, so the result is there on the next frame.
        app.run_inline = true;
        app
    });
    h.run_steps(4);
    assert!(h.state_mut().execute("prepress.output_preview"));
    h.run_steps(12);
    assert_eq!(h.state().dialog, Some(pdfcraft_ui_egui::Dialog::OutputPreview));
    h.get_by_label("Output preview");
    h.get_by_label_contains("Page 1, separated for Coated offset press");
    for plate in ["Cyan", "Magenta", "Yellow", "Black"] {
        h.get_by_label(plate);
    }
    h.get_by_label_contains("Highest total ink: ");
    h.get_by_label("Point at the page to read its ink.");
    // From the keyboard: the picture takes focus, and the arrow keys move a marker whose reading
    // is part of its name, here onto the black square (left of the centre).
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::NodeT as _;
    let picture = |h: &Harness<'static, PdfCraftApp>| {
        h.query_by(|n| n.label().is_some_and(|l| l.starts_with("Ink preview of the page."))).map(|n| n.accesskit_node().label().unwrap_or_default())
    };
    assert!(picture(&h).is_some(), "the picture is named");
    h.query_by(|n| n.label().is_some_and(|l| l.starts_with("Ink preview of the page."))).unwrap().focus();
    h.run_steps(2);
    for _ in 0..3 {
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
        h.run_steps(1);
    }
    h.run_steps(2);
    let named = picture(&h).unwrap();
    let total: f64 = named.rsplit("Total ").next().and_then(|t| t.trim_end_matches('%').parse().ok()).unwrap_or(0.0);
    assert!(named.contains("At the marker: ") && total > 200.0, "{named}");
    assert!(
        h.query_all_by(|n| n.value().or_else(|| n.label()).is_some_and(|l| l.starts_with("At the marker: ") || l.starts_with("Under the pointer: ")))
            .next()
            .is_some(),
        "the reading is shown too"
    );
    h.get_by_label("Mark total ink above").click();
    h.run_steps(3);
    assert_eq!(h.get_by_label("Mark total ink above").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
    let texts: Vec<String> =
        h.query_all(egui_kittest::kittest::By::new()).filter_map(|n| n.accesskit_node().label().or_else(|| n.accesskit_node().value())).collect();
    assert!(texts.iter().any(|t| t.starts_with("Above 300%:") && t.ends_with("of the page")), "{texts:?}");
    h.query_all_by_label("Close").last().unwrap().click();
    h.run_steps(2);
    assert_eq!(h.state().dialog, None);
}

/// Export to PostScript from its dialog: all pages as PostScript, or the first chosen page as EPS.
#[test]
fn export_dialog_writes_postscript_and_eps() {
    let dir = std::env::temp_dir().join(format!("pdfcraft-export-ps-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.clone();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.open_bytes("doc.pdf", None, FIXTURE.to_vec()).unwrap();
        app.export_dir_override = Some(d.to_string_lossy().into_owned());
        app
    });
    h.run_steps(4);
    assert!(h.state_mut().execute("export.ps"));
    h.run_steps(2);
    h.get_by_label("Export to PostScript");
    h.get_by_label_contains("can't be searched or copied in the PostScript");
    h.get_by_label("Export").click();
    h.run_steps(4);
    let ps = std::fs::read_to_string(dir.join("doc.ps")).unwrap();
    assert!(ps.starts_with("%!PS-Adobe-3.0\n") && ps.contains("%%Pages: 2"));
    h.get_by_label_contains("Exported 2 pages as PostScript");
    assert!(h.state_mut().execute("export.ps"));
    h.state_mut().export_draft.eps = true;
    h.run_steps(2);
    h.get_by_label("Export").click();
    h.run_steps(4);
    let eps = std::fs::read_to_string(dir.join("doc.eps")).unwrap();
    assert!(eps.starts_with("%!PS-Adobe-3.0 EPSF-3.0\n") && eps.contains("%%Pages: 1"));
    h.get_by_label_contains("Exported page 1 as EPS");
    let _ = std::fs::remove_dir_all(dir);
}
