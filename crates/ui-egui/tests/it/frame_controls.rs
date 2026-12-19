//! The window's frame (UI-04): a greyed control still says on hover what it is and, where the app
//! knows, why it is greyed; and the quick tools bar, however it was moved, goes back to where it
//! starts beside the pages.

use egui::Pos2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_ui_egui::PdfCraftApp;

use crate::support::fixtures::pdf_pages;
use crate::support::input::double_click;

fn harness(doc: bool) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        if doc {
            app.open_bytes("doc.pdf", None, pdf_pages(3)).expect("opens");
        }
        app
    });
    h.ctx.set_os(egui::os::OperatingSystem::Windows);
    h.run_steps(4);
    if doc {
        crate::support::settle(&mut h);
    }
    h
}

/// Every named node in the window, by role and name, with repeats. A text label keeps its text
/// as its value.
fn labels(h: &Harness<'static, PdfCraftApp>) -> Vec<String> {
    h.query_all_by(|_| true)
        .filter_map(|n| {
            let n = n.accesskit_node();
            let name = if n.role() == egui::accesskit::Role::Label { n.value() } else { n.label() };
            name.map(|name| format!("{:?}:{name}", n.role()))
        })
        .collect()
}

/// What resting the pointer on `at` adds to the window: its tooltip's lines.
fn tooltip_at(h: &mut Harness<'static, PdfCraftApp>, at: Pos2) -> Vec<String> {
    let mut before = labels(h);
    h.hover_at(at);
    h.run_steps(8);
    let mut added = Vec::new();
    for label in labels(h) {
        match before.iter().position(|b| *b == label) {
            Some(i) => {
                before.remove(i);
            }
            None => added.push(label),
        }
    }
    h.hover_at(Pos2::new(5.0, 5.0));
    h.run_steps(3);
    added
}

/// Every greyed control in the window, with no document and with one, shows a tooltip when the
/// pointer rests on it. An icon button said nothing at all while greyed: the top bar's Print,
/// Save and Document properties with no document, and the status bar's view history.
#[test]
fn every_greyed_control_says_something_on_hover() {
    for doc in [false, true] {
        let mut h = harness(doc);
        let greyed: Vec<(String, egui::Rect)> =
            h.query_all_by(|n| n.is_disabled() && n.label().is_some()).map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect())).collect();
        assert!(!greyed.is_empty(), "doc={doc}: the window has greyed controls to check");
        let silent: Vec<&String> = greyed.iter().filter(|(_, rect)| tooltip_at(&mut h, rect.center()).is_empty()).map(|(label, _)| label).collect();
        assert!(silent.is_empty(), "doc={doc}: greyed controls with no tooltip: {silent:?}");
    }
}

/// With no document, Print, Save and Document properties say a document is needed, as running
/// them does, and Print doesn't blame the document's security (#2669).
#[test]
fn the_document_buttons_say_a_document_is_needed() {
    let mut h = harness(false);
    for label in ["Print (Ctrl+P)", "Save (Ctrl+S)", "Document properties (Ctrl+D)"] {
        let at = h.get_by_label(label).rect().center();
        let tip = tooltip_at(&mut h, at);
        assert!(tip.iter().any(|l| l.ends_with(":Open a document first")), "{label}: {tip:?}");
        assert!(!tip.iter().any(|l| l.contains("don't allow printing")), "{label}: {tip:?}");
    }
}

/// A greyed button that says why shows that one tooltip, not its name stacked over the reason.
#[test]
fn a_greyed_undo_shows_its_reason_once() {
    let mut h = harness(true);
    let undo = h.get_all_by_label("Undo (Ctrl+Z)").next().expect("the quick tools bar's Undo");
    assert!(undo.accesskit_node().is_disabled(), "nothing to undo yet");
    let at = undo.rect().center();
    let tip = tooltip_at(&mut h, at);
    assert_eq!(tip, vec!["Label:Nothing to undo".to_owned()], "one line, the reason");
}

fn bar_grip(h: &Harness<'static, PdfCraftApp>) -> egui::Rect {
    h.get_by_label("Drag hotbar").rect()
}

fn hotbar(h: &Harness<'static, PdfCraftApp>) -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(&h.state().persist()).unwrap()["hotbar"].clone()
}

fn drag(h: &mut Harness<'static, PdfCraftApp>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for k in 1..=4 {
        h.hover_at(from + (to - from) * (k as f32 / 4.0));
        h.run_steps(1);
    }
    h.drop_at(to);
    h.run_steps(3);
}

/// A bar dragged over the pages goes back beside them with Default beside Stick to a side in its
/// settings, which is greyed while the bar is where it starts. Its tools stay.
#[test]
fn picking_default_puts_a_moved_toolbar_back() {
    let mut h = harness(true);
    h.state_mut().set_option("hotbar-tools", "comment.ink").unwrap();
    h.run_steps(3);
    let home = bar_grip(&h);
    let start = hotbar(&h);
    h.get_by_label("Hotbar settings").click();
    h.run_steps(3);
    let default =
        |h: &Harness<'static, PdfCraftApp>| h.get_by_role_and_label(egui::accesskit::Role::Button, "Default").accesskit_node().is_disabled();
    assert!(default(&h), "it starts in its default place");
    h.get_by_label("Hotbar settings").click();
    h.run_steps(3);

    drag(&mut h, home.center(), home.center() + egui::vec2(400.0, 250.0));
    assert!(bar_grip(&h).center().distance(home.center()) > 100.0, "the bar moved over the pages");
    h.get_by_label("Hotbar settings").click();
    h.run_steps(3);
    assert!(!default(&h), "moved, it is no longer in its default place");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Default").click();
    h.run_steps(4);
    assert!(bar_grip(&h).center().distance(home.center()) < 1.0, "back where it started: {:?} vs {home:?}", bar_grip(&h));
    let back = hotbar(&h);
    assert_eq!(back["placed"], start["placed"]);
    assert_eq!(back["position"], start["position"]);
    assert_eq!(back["tools"], serde_json::json!(["comment.ink"]), "its tools stay");
}

/// Automation puts the bar back the same way, with `hotbar-side=default` (AGENTS.md §3).
#[test]
fn automation_puts_a_moved_toolbar_back() {
    let mut h = harness(true);
    let home = bar_grip(&h);
    let start = hotbar(&h);
    drag(&mut h, home.center(), home.center() + egui::vec2(400.0, 250.0));
    h.state_mut().set_option("hotbar-side", "right").unwrap();
    h.state_mut().set_option("hotbar-layout", "horizontal").unwrap();
    h.run_steps(4);
    assert_ne!(hotbar(&h), start);
    h.state_mut().set_option("hotbar-side", "default").unwrap();
    h.run_steps(4);
    assert_eq!(hotbar(&h), start, "the saved placement is the starting one again");
    assert!(bar_grip(&h).center().distance(home.center()) < 1.0, "and the bar is back where it started");
}

/// Docked to a side and turned, the bar goes back too, and a double click on its grip does the
/// same as pressing Default.
#[test]
fn a_double_click_on_the_grip_puts_a_docked_toolbar_back() {
    let mut h = harness(true);
    let home = bar_grip(&h);
    let start = hotbar(&h);
    h.state_mut().set_option("hotbar-side", "top").unwrap();
    h.run_steps(4);
    assert_ne!(hotbar(&h)["dock"], start["dock"]);
    let grip = bar_grip(&h).center();
    double_click(&mut h, grip);
    h.run_steps(4);
    let back = hotbar(&h);
    assert_eq!(back["dock"], start["dock"]);
    assert_eq!(back["vertical"], start["vertical"]);
    assert!(bar_grip(&h).center().distance(home.center()) < 1.0, "back where it started");
}

/// The quick tools bar's Toolbar size slider shows its rail on the white settings card: egui
/// paints the rail in the resting field colour, white on white in the light theme, so only the
/// knob showed. The rail now stands out from the card in both themes.
#[test]
fn the_toolbar_size_slider_shows_its_rail() {
    let _gpu = crate::gpu();
    for theme in ["light", "dark"] {
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 820.0)).wgpu().build_eframe(move |_cc| {
            let mut app = PdfCraftApp::new();
            app.set_option("language", "en").unwrap();
            app.set_option("theme", theme).unwrap();
            app.open_bytes("doc.pdf", None, pdf_pages(3)).expect("opens");
            app
        });
        h.run_steps(6);
        h.get_by_label("Hotbar settings").click();
        h.run_steps(6);
        let slider = h.get_by_role(egui::accesskit::Role::Slider).rect();
        let image = h.render().expect("renders");
        let pixel = |p: Pos2| image.get_pixel(p.x.round() as u32, p.y.round() as u32).0;
        // Far from the knob (32 of 24–64 sits near the start): the rail at mid-height, the card
        // just under it.
        let x = slider.left() + slider.width() * 0.85;
        let rail = pixel(Pos2::new(x, slider.center().y));
        let card = pixel(Pos2::new(x, slider.bottom() - 1.0));
        let apart: i32 = (0..3).map(|i| (i32::from(rail[i]) - i32::from(card[i])).abs()).sum();
        assert!(apart >= 15, "{theme}: the rail {rail:?} stands out from the card {card:?}");
    }
}
