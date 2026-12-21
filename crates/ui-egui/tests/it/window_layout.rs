//! UI-08: the main window and its dialogs keep to the window at small sizes, without the
//! minimum window size growing to hide it.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_engine::commands::COMMANDS;
use pdfcraft_ui_egui::{MIN_WINDOW_SIZE, PdfCraftApp};

fn window(width: f32, height: f32, docs: &[&str]) -> Harness<'static, PdfCraftApp> {
    let names: Vec<String> = docs.iter().map(|d| d.to_string()).collect();
    let mut h = Harness::builder().with_size(egui::vec2(width, height)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        for name in &names {
            app.open_bytes(name, None, crate::support::fixtures::pdf_pages(3)).expect("opens");
        }
        app.pick_override = Some(Vec::new());
        app
    });
    h.run_steps(4);
    h
}

fn card(h: &Harness<'static, PdfCraftApp>) -> Option<egui::Rect> {
    h.ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("dialog").with("card")))
}

/// Document Properties' Advanced tab, the tallest of the dialogs.
fn open_advanced(h: &mut Harness<'static, PdfCraftApp>) {
    h.state_mut().execute("file.properties");
    h.run_steps(4);
    let card = card(h).expect("the dialog shows");
    h.get_by(|n| n.label().as_deref() == Some("Advanced") && n.bounding_box().is_some_and(|b| card.contains(egui::pos2(b.x0 as f32, b.y0 as f32))))
        .click();
    h.run_steps(8);
}

/// The commands whose dialogs run past a `width` × `height` window.
fn dialogs_outside(width: f32, height: f32) -> Vec<String> {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut outside = Vec::new();
    let mut seen = 0;
    for spec in COMMANDS {
        let mut h = window(width, height, &["doc.pdf"]);
        h.state_mut().execute(spec.id);
        h.run_steps(6);
        if h.state().dialog.is_none() {
            continue;
        }
        let Some(card) = card(&h) else { continue };
        seen += 1;
        if !screen.expand(0.5).contains_rect(card) {
            outside.push(format!("{} {card:?}", spec.id));
        }
    }
    assert!(seen > 30, "only {seen} dialogs opened");
    outside
}

#[test]
fn every_dialog_fits_an_800_by_600_window() {
    let outside = dialogs_outside(800.0, 600.0);
    assert!(outside.is_empty(), "dialogs outside an 800×600 window: {outside:#?}");
}

#[test]
fn every_dialog_fits_the_smallest_window() {
    let [width, height] = MIN_WINDOW_SIZE;
    let outside = dialogs_outside(width, height);
    assert!(outside.is_empty(), "dialogs outside the {width}×{height} minimum window: {outside:#?}");
}

#[test]
fn a_dialog_with_a_list_of_its_own_keeps_its_button_in_the_dialog() {
    // Keyboard Shortcuts scrolls its list; the list leaves room under it for Close, which stays
    // clear of the card's bottom padding rather than scrolling with the list.
    let mut h = window(800.0, 600.0, &["doc.pdf"]);
    h.state_mut().execute("help.shortcuts");
    h.run_steps(8);
    let card = card(&h).expect("the dialog shows");
    let close = h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Close") && n.bounding_box().is_some()).rect();
    assert!(card.contains_rect(close) && close.bottom() <= card.bottom() - 8.0, "Close {close:?} clear of the card's edge {card:?}");
}

#[test]
fn the_home_page_open_button_stays_in_a_narrow_page() {
    // At the smallest window, the tool list leaves the home page a narrow column.
    let [width, height] = MIN_WINDOW_SIZE;
    let h = window(width, height, &[]);
    let open =
        h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Open file") && n.bounding_box().is_some()).rect();
    let prompt = h.get_by(|n| n.value().as_deref() == Some("Drop a PDF here, or") && n.bounding_box().is_some()).rect();
    assert!(open.right() <= width && prompt.right() <= width, "Open file {open:?} and its prompt {prompt:?} inside the {width}-point window");
}

#[test]
fn a_dialog_taller_than_the_window_scrolls_and_keeps_its_buttons() {
    let mut h = window(800.0, 600.0, &["doc.pdf"]);
    open_advanced(&mut h);
    let card = card(&h).expect("the dialog shows");
    assert!(card.bottom() <= 600.5, "card {card:?}");
    let close = h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Close") && n.bounding_box().is_some()).rect();
    assert!(card.contains_rect(close), "Close {close:?} inside the card {card:?}");
}

#[test]
fn the_properties_advanced_tab_shows_its_last_row_when_the_window_has_room() {
    let mut h = window(1400.0, 900.0, &["doc.pdf"]);
    open_advanced(&mut h);
    let card = card(&h).expect("the dialog shows");
    let close = h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Close") && n.bounding_box().is_some()).rect();
    let repairs: Vec<egui::Rect> =
        h.query_all_by(|n| n.value().as_deref() == Some("Repairs") && n.bounding_box().is_some()).map(|n| n.rect()).collect();
    assert!(!repairs.is_empty(), "no Repairs row");
    for r in repairs {
        assert!(card.contains_rect(r) && r.bottom() <= close.top(), "Repairs {r:?} above Close {close:?} in {card:?}");
    }
}

#[test]
fn scrolled_tabs_are_never_cut_at_the_strip_edges() {
    let names = [
        "Quarterly report draft one.pdf",
        "Quarterly report draft two.pdf",
        "Quarterly report draft three.pdf",
        "Quarterly report draft four.pdf",
        "Quarterly report draft five.pdf",
    ];
    for width in [700.0, 800.0, 1000.0] {
        let mut h = window(width, 600.0, &names);
        let check = |h: &Harness<'static, PdfCraftApp>, when: &str| {
            // A tab shown between the scroll arrows is shown whole; the others end before the
            // arrows' item gap, where the strip clips them away entirely.
            let gap = h.ctx.global_style().spacing.item_spacing.x;
            let left = h.get_by_label("Scroll tabs left").rect().right();
            let right = h.get_by_label("Scroll tabs right").rect().left();
            let mut shown = 0;
            for tab in h.query_all_by(|n| {
                n.role() == egui::accesskit::Role::Tab && n.bounding_box().is_some() && n.label().is_some_and(|l| l.ends_with(".pdf"))
            }) {
                let r = tab.rect();
                let name = tab.accesskit_node().label();
                if (left..right).contains(&r.center().x) {
                    shown += 1;
                    assert!(r.left() >= left && r.right() <= right, "{width} {when}: {name:?} {r:?} cut by the arrows at {left} and {right}");
                } else {
                    assert!(
                        r.right() <= left + gap || r.left() >= right - gap,
                        "{width} {when}: {name:?} {r:?} shows in part beside the arrows at {left} and {right}"
                    );
                }
            }
            assert!(shown > 0, "{width} {when}: no tab shown");
        };
        check(&h, "last tab active");
        h.state_mut().active = Some(0);
        h.run_steps(8);
        check(&h, "first tab active");
        h.get_by_label("Scroll tabs right").click();
        h.run_steps(8);
        check(&h, "scrolled right once");
    }
}

#[test]
fn the_home_page_quick_actions_stay_in_the_window() {
    for width in [800.0, 1280.0] {
        let h = window(width, 700.0, &[]);
        let page = h.get_by_label("Open file").rect();
        let chips: Vec<egui::Rect> = ["Create a PDF", "Combine files", "Export a PDF", "Fill & Sign", "Scan & OCR"]
            .iter()
            .map(|label| {
                h.query_all_by(|n| n.label().as_deref() == Some(*label) && n.bounding_box().is_some())
                    .map(|n| n.rect())
                    .filter(|r| r.top() > page.bottom())
                    .max_by(|a, b| a.left().total_cmp(&b.left()))
                    .unwrap_or_else(|| panic!("{width}: no {label} chip under Open file"))
            })
            .collect();
        for c in &chips {
            assert!(c.left() >= 0.0 && c.right() <= width, "{width}: chip {c:?} outside the window");
        }
    }
}
