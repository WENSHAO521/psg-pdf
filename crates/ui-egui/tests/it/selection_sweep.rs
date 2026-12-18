//! A click on a control that shows a state must change that state where the person can see it.
//!
//! The owner found side-list rows in Preferences that, when clicked, left another row marked, so
//! the click looked like it did nothing (#107). This sweep looks for the same kind of fault
//! everywhere a control reports its state to assistive technology, which is also what is drawn:
//! a row, tab, segment or radio button that is not marked must be marked after a click, and a
//! check box or switch must flip. Home, every workspace, every dialog and every tool panel.

use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_engine::commands::COMMANDS;
use pdfcraft_ui_egui::PdfCraftApp;

use crate::support::fixtures::pdf_pages;

fn harness(document: bool) -> Harness<'static, PdfCraftApp> {
    let dir = std::env::temp_dir().join(format!("pdfcraft-selection-sweep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out.pdf").to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        // Help ▸ Check for updates is one of the commands swept: answer it here, never from the network.
        app.set_update_source(std::sync::Arc::new(|| Ok(None)));
        if document {
            app.open_bytes("doc.pdf", None, pdf_pages(3)).unwrap();
        }
        app.pick_override = Some(Vec::new());
        app.save_override = Some(out.clone());
        app
    });
    h.run_steps(3);
    h
}

/// Controls this sweep doesn't press, by the start of their label: they reach a printer, the
/// network or an installer, or end the app. Commands run by id still can, so `harness` also
/// answers the update check itself.
const NOT_PRESSED: &[&str] = &["Print", "Send to printer", "Check for updates", "Download", "Install", "Restart", "Quit", "Exit"];

/// A control that shows a state: its role, label, which of those it is, its state, and, for a
/// button, whether it is one of a group of which exactly one is marked (a side list, a set of
/// segments): those behave as radio buttons. Other buttons that report a state are toggles or
/// show that what they open is open, so a click need not mark them.
type Stateful = (Role, String, usize, Toggled, bool);

fn stateful(h: &Harness<'static, PdfCraftApp>) -> Vec<Stateful> {
    let mut seen: Vec<Stateful> = Vec::new();
    for node in h.query_all_by(|n| n.toggled().is_some() && !n.is_disabled()) {
        let ak = node.accesskit_node();
        let (role, label) = (ak.role(), ak.label().unwrap_or_default());
        let Some(state) = ak.toggled() else { continue };
        if label.is_empty() || NOT_PRESSED.iter().any(|p| label.starts_with(p)) {
            continue;
        }
        let in_group = role == Role::Button
            && ak.parent().is_some_and(|parent| {
                let states: Vec<Toggled> = parent.children().filter(|c| c.role() == Role::Button).filter_map(|c| c.toggled()).collect();
                states.len() >= 2 && states.iter().filter(|t| **t == Toggled::True).count() == 1
            });
        let nth = seen.iter().filter(|(r, l, ..)| *r == role && *l == label).count();
        seen.push((role, label, nth, state, in_group));
    }
    seen
}

fn find<'h>(h: &'h Harness<'static, PdfCraftApp>, role: Role, label: &'h str, nth: usize) -> Option<egui_kittest::Node<'h>> {
    h.query_all_by(move |n| n.role() == role && n.toggled().is_some() && n.label().as_deref() == Some(label)).nth(nth)
}

/// What the window shows, by role and label, to tell whether a click opened something.
fn shown(h: &Harness<'static, PdfCraftApp>) -> std::collections::BTreeSet<(String, String)> {
    h.query_all_by(|_| true).map(|n| (format!("{:?}", n.accesskit_node().role()), n.accesskit_node().label().unwrap_or_default())).collect()
}

/// What a click on a control in state `before` must leave it in, if it is still there.
fn expected(role: Role, before: Toggled, in_group: bool) -> Option<Toggled> {
    match (role, before) {
        // A check box or switch flips.
        (Role::CheckBox | Role::Switch, Toggled::True) => Some(Toggled::False),
        (Role::CheckBox | Role::Switch, _) => Some(Toggled::True),
        // A row, tab, segment or radio button that is not the marked one becomes it. Clicking the
        // marked one may unmark it (a toggle button) or keep it, so that is not checked.
        (Role::RadioButton | Role::Tab, Toggled::False) => Some(Toggled::True),
        (Role::Button, Toggled::False) if in_group => Some(Toggled::True),
        _ => None,
    }
}

/// Click each state-showing control `setup` leaves, each in a fresh window: those whose state
/// did not follow the click.
fn check_every_control(name: &str, setup: &dyn Fn() -> Option<Harness<'static, PdfCraftApp>>) -> Vec<String> {
    check_new_controls(name, &[], setup)
}

/// [`check_every_control`], leaving out the controls of the window `setup` started from (behind
/// a modal dialog they rightly take no clicks, and the other tests check them).
fn check_new_controls(name: &str, base: &[(Role, String)], setup: &dyn Fn() -> Option<Harness<'static, PdfCraftApp>>) -> Vec<String> {
    let Some(h) = setup() else { return Vec::new() };
    let mut targets = stateful(&h);
    targets.retain(|(r, l, ..)| !base.iter().any(|(br, bl)| br == r && bl == l));
    drop(h);
    let mut failures = Vec::new();
    for (role, label, nth, before, in_group) in targets {
        let Some(want) = expected(role, before, in_group) else { continue };
        let Some(mut h) = setup() else { continue };
        // Bring it into view first, as a person scrolls to what they click.
        let Some(node) = find(&h, role, &label, nth) else { continue };
        node.scroll_to_me();
        h.run_steps(4);
        let Some(node) = find(&h, role, &label, nth) else { continue };
        let shown_before = shown(&h);
        node.click();
        h.run_steps(30);
        // A click that closes the dialog or moves elsewhere took the control away: not this fault.
        let Some(after) = find(&h, role, &label, nth).and_then(|n| n.accesskit_node().toggled()) else { continue };
        // A button that opened something instead (a menu of options) showed its click there.
        if after != want && !(role == Role::Button && shown(&h) != shown_before) {
            failures.push(format!("{name}: {role:?} {label:?} #{nth} was {before:?}, is {after:?} after a click"));
        }
    }
    failures
}

/// The workspaces of the mode bar, by their labels.
const WORKSPACES: &[&str] = &["Read", "All tools", "Edit", "Organize", "Convert", "E-Sign", "Protect", "Publish"];

#[test]
fn every_control_in_home_and_the_workspaces_shows_its_click() {
    let mut failures = check_every_control("Home", &|| Some(harness(false)));
    for workspace in WORKSPACES {
        failures.extend(check_every_control(workspace, &|| {
            let mut h = harness(true);
            let pill = h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(*workspace)).next()?;
            pill.click();
            h.run_steps(3);
            Some(h)
        }));
    }
    assert!(failures.is_empty(), "{} clicks did not show:\n{}", failures.len(), failures.join("\n"));
}

/// The state-showing controls of the window `h` shows, by role and label.
fn base(h: &Harness<'static, PdfCraftApp>) -> Vec<(Role, String)> {
    stateful(h).into_iter().map(|(r, l, ..)| (r, l)).collect()
}

#[test]
fn every_control_in_every_dialog_shows_its_click() {
    let window = base(&harness(true));
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if spec.id == "create.clipboard" {
            continue;
        }
        let setup = || {
            let mut h = harness(true);
            h.state_mut().execute(spec.id);
            h.run_steps(3);
            h.state().dialog.is_some().then_some(h)
        };
        failures.extend(check_new_controls(spec.id, &window, &setup));
    }
    assert!(failures.is_empty(), "{} clicks in dialogs did not show:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn every_control_in_every_tool_panel_shows_its_click() {
    let all_tools = || {
        let mut h = harness(true);
        let pill = h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("All tools")).next()?;
        pill.click();
        h.run_steps(3);
        Some(h)
    };
    let Some(h) = all_tools() else { panic!("All tools opens") };
    let window = base(&h);
    let tools: Vec<(String, usize)> = {
        let mut seen: Vec<(String, usize)> = Vec::new();
        for n in h.query_all_by(|n| n.role() == Role::Button && !n.is_disabled()) {
            let label = n.accesskit_node().label().unwrap_or_default();
            if label.is_empty() || NOT_PRESSED.iter().any(|p| label.starts_with(p)) {
                continue;
            }
            let nth = seen.iter().filter(|(l, _)| *l == label).count();
            seen.push((label, nth));
        }
        seen
    };
    drop(h);
    let mut failures = Vec::new();
    for (tool, nth) in tools {
        failures.extend(check_new_controls(&format!("All tools › {tool}"), &window, &|| {
            let mut h = all_tools()?;
            h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(tool.as_str())).nth(nth)?.click();
            h.run_steps(4);
            Some(h)
        }));
    }
    assert!(failures.is_empty(), "{} clicks in tool panels did not show:\n{}", failures.len(), failures.join("\n"));
}
