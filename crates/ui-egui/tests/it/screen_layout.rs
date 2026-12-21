//! Business screens (UI-06): a planned tool shows as planned and can't be pressed, and Cancel
//! comes before the main action wherever the two sit side by side.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_engine::catalog::{Availability, TOOL_GROUPS};
use pdfcraft_engine::commands::COMMANDS;
use pdfcraft_ui_egui::{LeftPanel, PdfCraftApp};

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

/// A tool that ships in a later milestone is greyed in its group's panel, and pressing it does
/// nothing: no notice that it isn't there, naming an internal command.
#[test]
fn a_planned_tool_is_greyed_and_does_nothing_when_pressed() {
    let mut checked = 0;
    for group in TOOL_GROUPS {
        let planned: Vec<&str> = group
            .sections
            .iter()
            .flat_map(|s| s.items.iter())
            .filter(|i| matches!(i.availability, Availability::Planned(_)))
            .map(|i| i.label)
            .collect();
        for label in planned {
            let mut h = harness();
            h.state_mut().left = LeftPanel::Tool(group.id);
            h.run_steps(3);
            // A group may list a planned item twice (under two headings): each copy holds.
            let rows: Vec<bool> = h.query_all_by_label(label).map(|n| n.accesskit_node().is_disabled()).collect();
            if rows.is_empty() {
                continue;
            }
            checked += 1;
            assert!(rows.iter().all(|disabled| *disabled), "{}: {label} is pressable", group.id);
            h.query_all_by_label(label).next().unwrap().click();
            h.run_steps(2);
            assert!(h.state().toast.is_none(), "{}: pressing {label} said {:?}", group.id, h.state().toast);
        }
    }
    // The planned tools left, as the catalog lists them: the test checks every one it can see.
    let left = TOOL_GROUPS
        .iter()
        .flat_map(|g| g.sections.iter())
        .flat_map(|s| s.items.iter())
        .filter(|i| matches!(i.availability, Availability::Planned(_)))
        .count();
    assert!(checked > 0 || left == 0, "the group panels listed no planned tools, though {left} are planned");
}

/// Every command's window or bar: where Cancel sits beside the action it cancels, Cancel comes
/// first and the action ends the row, as in every dialog's footer.
#[test]
fn cancel_comes_before_the_action_it_sits_beside() {
    let mut rows = 0;
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if spec.id == "create.clipboard" {
            // Reads the system clipboard, which a headless test has none of.
            continue;
        }
        let mut h = harness();
        h.state_mut().execute(spec.id);
        h.run_steps(6);
        let buttons: Vec<(String, egui::Rect)> = h
            .query_all_by(|n| n.role() == Role::Button && n.bounding_box().is_some())
            .filter_map(|n| n.accesskit_node().label().map(|l| (l, n.rect())))
            .collect();
        for (_, cancel) in buttons.iter().filter(|(l, _)| l == "Cancel") {
            // The buttons beside it: on its line and within a footer's reach.
            let beside: Vec<&(String, egui::Rect)> = buttons
                .iter()
                .filter(|(l, r)| l != "Cancel" && (r.center().y - cancel.center().y).abs() < 3.0 && (r.center().x - cancel.center().x).abs() < 200.0)
                .collect();
            if beside.is_empty() {
                continue;
            }
            rows += 1;
            for (label, r) in beside {
                if r.left() < cancel.left() && cancel.left() - r.right() < 24.0 {
                    failures.push(format!("{}: {label:?} comes just before Cancel", spec.id));
                }
            }
        }
    }
    assert!(rows > 20, "commands showed Cancel beside an action ({rows})");
    assert!(failures.is_empty(), "{}:\n{}", failures.len(), failures.join("\n"));
}

/// Print readiness ends in the footer every dialog has: Close at its right, not under the start
/// of the report.
#[test]
fn print_readiness_puts_close_at_the_right_of_its_footer() {
    let mut h = harness();
    h.state_mut().execute("prepress.readiness");
    h.run_steps(6);
    let title = h.get_by_label("Print readiness").rect();
    let close = h.get_by_role_and_label(Role::Button, "Close").rect();
    let report = h
        .query_all_by(|n| n.role() == Role::Label && n.bounding_box().is_some())
        .map(|n| n.rect())
        .filter(|r| r.top() > title.bottom() && r.bottom() < close.top())
        .fold(egui::Rect::NOTHING, |all, r| all.union(r));
    assert!(close.left() > report.center().x, "Close at {close:?} sits under the left of the report {report:?}");
}

/// Bates numbering opens the header and footer dialog with a Bates number in it; the dialog is
/// called what was chosen, and Header and Footer is itself again when opened as such.
#[test]
fn bates_numbering_is_called_bates_numbering() {
    let mut h = harness();
    h.state_mut().execute("edit.bates");
    h.run_steps(4);
    assert!(h.query_by_label("Bates numbering").is_some(), "the dialog is titled Bates numbering");
    assert!(h.query_by_label("Add Header and Footer").is_none());
    h.state_mut().dialog = None;
    h.run_steps(2);
    h.state_mut().execute("edit.header_footer");
    h.run_steps(4);
    assert!(h.query_by_label("Add Header and Footer").is_some(), "Header and Footer keeps its own title");
    assert!(h.query_by_label("Bates numbering").is_none());
}
