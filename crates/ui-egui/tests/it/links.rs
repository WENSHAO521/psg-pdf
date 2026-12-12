//! Project links: the Help menu, About dialog and home screen open PSG's own websites and
//! repository. No upstream, ArtCraft brand or community link remains in Pagewise.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::links;
use pdfcraft_ui_egui::{Dialog, PdfCraftApp};

fn harness(setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    // Tall enough for the brand card at the foot of Home, under its drop zone and quick actions.
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1200.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        setup(&mut app);
        app
    });
    h.run_steps(4);
    h
}

#[test]
fn no_artcraft_community_links_remain() {
    // Pagewise is a modified version of PdfCraft: the ArtCraft brand and community links are
    // removed (docs/brand/LICENSE-brand.txt upstream), so nothing suggests ArtCraft endorses it.
    let h = harness(|_| {});
    assert!(h.query_by_label("Discord").is_none());
    assert!(links::LINKS.iter().all(|l| !l.url.contains("artcraft") && !l.url.contains("discord")));
    assert!(links::LINKS.iter().all(|l| !l.url.contains("storytold") && !l.url.contains("pdfcraft")), "no upstream link");
}

#[test]
fn links_match_the_psg_brand() {
    // The engine sits below the brand crate, so it spells the addresses out; they must agree.
    assert_eq!(links::APP_PAGE, psg_brand::PDF_WEBSITE);
    assert_eq!(links::PUBLISHER_PAGE, psg_brand::WEBSITE);
    assert_eq!(links::GITHUB, psg_brand::REPOSITORY);
}

#[test]
fn home_screen_links() {
    for (label, url) in [
        ("Pagewise website", "https://pdf.panorama-sg.com/"),
        ("Panorama Scholarly Group website", "https://panorama-sg.com/"),
        ("Pagewise on GitHub", "https://github.com/WENSHAO521/psg-pdf"),
    ] {
        let mut h = harness(|_| {});
        h.get_by_label("Welcome to Pagewise");
        h.get_by_label(label).click();
        h.run_steps(2);
        assert_eq!(h.state().last_opened_url.as_deref(), Some(url), "{label}");
    }
}

#[test]
fn home_brand_card_closes_for_this_run() {
    let mut h = harness(|_| {});
    h.get_by_label("A Panorama Scholarly Group product");
    h.get_by_label("Close").click();
    h.run_steps(2);
    assert!(h.state().community_card_closed);
    assert!(h.query_by_label("A Panorama Scholarly Group product").is_none());
    assert!(h.query_by_label("Pagewise on GitHub").is_none());
    // Not remembered: a fresh app shows the card again.
    assert!(!PdfCraftApp::new().community_card_closed);
}

#[test]
fn about_dialog_shows_the_brand_and_links() {
    let pdf = b"%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF";
    // With a document open, so the home screen's own links are not on screen.
    let mut h = harness(move |app| {
        app.open_bytes("one.pdf", None, pdf.to_vec()).unwrap();
        app.dialog = Some(Dialog::About);
    });
    assert!(h.query_all_by_label("Pagewise").count() >= 1, "the mark (alt text) and the name");
    assert!(h.query_by_label("ArtCraft").is_none(), "no ArtCraft mark");
    h.get_by_label("A Panorama Scholarly Group product");
    h.get_by_label("Pagewise on GitHub").click();
    h.run_steps(2);
    assert_eq!(h.state().last_opened_url.as_deref(), Some(links::GITHUB));
}

#[test]
fn help_commands_open_each_link() {
    for l in links::LINKS {
        let mut h = harness(|_| {});
        assert!(h.state_mut().execute(l.command), "{}", l.command);
        assert_eq!(h.state().last_opened_url.as_deref(), Some(l.url));
        assert_eq!(pdfcraft_engine::commands::command(l.command).unwrap().menu, Some("Help"));
    }
}

/// Runs frames until the node labelled `label` exists and has stopped moving, then returns it.
///
/// The About dialog is a modal centred on its own size, and switching tabs changes that size, so
/// for a few frames afterwards the modal grows and recentres and every control in it moves. A
/// fixed number of frames is a guess at how long that takes: it was too few after the 0.5.0
/// contributors refresh (78 names instead of 5) on some machines, the click on Table landed where
/// the button had been, and the table never opened (#671).
fn settled<'a>(h: &'a mut Harness<'static, PdfCraftApp>, label: &'a str) -> egui_kittest::Node<'a> {
    let mut last = None;
    for _ in 0..60 {
        h.run_steps(1);
        let now = h.query_by_label(label).map(|n| n.rect());
        if now.is_some() && now == last {
            return h.get_by_label(label);
        }
        last = now;
    }
    panic!("{label:?} never appeared or never stopped moving");
}

#[test]
fn about_dialog_has_contributors_and_models_tabs() {
    let mut h = harness(|app| app.dialog = Some(Dialog::About));
    settled(&mut h, "Contributors").click();
    // The owner is always in the compiled-in credits (contributors/contributors.json), shown by username.
    settled(&mut h, "@echelon");
    settled(&mut h, "Table").click();
    settled(&mut h, "PRs");
    settled(&mut h, "Display name").click();
    settled(&mut h, "Brandon Thomas");
    settled(&mut h, "Models").click();
    h.run_steps(4);
    assert!(h.query_all_by_label("Anthropic").count() >= 1);
}
