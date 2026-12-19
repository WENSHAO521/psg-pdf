//! Business screens (UI-06): what a tool panel shows stays inside the panel, rather than running
//! past its edge where it is cut off.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_engine::commands::COMMANDS;
use pdfcraft_ui_egui::PdfCraftApp;

use crate::support::fixtures::pdf_pages;

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.open_bytes("doc.pdf", None, pdf_pages(3)).expect("opens");
        // A command that asks for a file gets a cancelled picker.
        app.pick_override = Some(Vec::new());
        app
    });
    h.run_steps(4);
    h
}

/// The roles of the controls a person works in a panel.
fn control(role: Role) -> bool {
    matches!(role, Role::Button | Role::ComboBox | Role::TextInput | Role::CheckBox | Role::RadioButton | Role::Slider | Role::SpinButton)
}

/// The controls in the side panel whose header holds the button labelled `close` that run past
/// the panel: none if `h` shows no such panel.
fn past_the_panel(h: &Harness<'static, PdfCraftApp>, close: &str) -> Vec<String> {
    let mut past = Vec::new();
    for close in h.query_all_by_label(close).map(|n| n.rect()) {
        // The header's row: the panel starts where its first item (Back, or the title) does.
        let Some(left) = h
            .query_all_by(|n| n.role() != Role::Window && n.bounding_box().is_some())
            .map(|n| n.rect())
            .filter(|r| r.left() < close.left() && r.left() > close.left() - 600.0 && r.center().y > close.top() && r.center().y < close.bottom())
            .map(|r| r.left())
            .min_by(f32::total_cmp)
        else {
            continue;
        };
        // The Close button ends at the panel's content edge; the panel's card runs on through its
        // 14-point margin (`panels::right::PANEL_MARGIN`), where a list row may reach but where
        // the panel cuts off whatever goes further.
        let edge = close.right() + 14.0;
        for n in h.query_all_by(|n| control(n.role()) && n.bounding_box().is_some()) {
            let r = n.rect();
            // In the panel: starting within it, under its header and within the window.
            if r.left() >= left - 1.0 && r.left() < close.left() && r.top() > close.bottom() && r.top() < 900.0 && r.right() > edge {
                let node = n.accesskit_node();
                let label = node.label().or_else(|| node.value()).unwrap_or_default();
                past.push(format!("{:?} {label:?} ends at {:.0}, past the panel's edge at {:.0}", node.role(), r.right(), edge));
            }
        }
    }
    past
}

/// Every command that opens a side panel, a tool panel on the left or a panel on the right: the
/// panel's controls stay inside it.
#[test]
fn every_side_panel_keeps_its_controls_inside_the_panel() {
    let mut panels = 0;
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if spec.id == "create.clipboard" {
            // Reads the system clipboard, which a headless test has none of.
            continue;
        }
        let mut h = harness();
        h.state_mut().execute(spec.id);
        h.run_steps(4);
        // A dialog drawn over the panel is measured by its own frame, not the panel's.
        if h.state().dialog.is_some() {
            continue;
        }
        let shown = h.query_all_by_label("Close panel").count() + h.query_all_by_label("Close").count();
        if shown == 0 {
            continue;
        }
        panels += 1;
        for close in ["Close panel", "Close"] {
            failures.extend(past_the_panel(&h, close).into_iter().map(|f| format!("{}: {f}", spec.id)));
        }
    }
    assert!(panels > 30, "commands opened tool panels ({panels})");
    assert!(failures.is_empty(), "{} controls run past their panel:\n{}", failures.len(), failures.join("\n"));
}
