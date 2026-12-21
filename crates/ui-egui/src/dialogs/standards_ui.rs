//! Standards ▸ PDF/A: what the document declares, verifying it against PDF/A-2b or 3b, and
//! fixing what can be fixed (Save as PDF/A). Standards ▸ PDF/UA and PDF/X do the same for PDF/UA-1 and PDF/X-4.

use egui::{Align, Layout};
use pdfcraft_engine::pdfa::{Issue, Level};

use crate::theme::{self, Tokens};
use crate::{PdfCraftApp, widgets};

/// The dialog's state: the chosen level and the last result.
#[derive(Clone, Debug, PartialEq)]
pub struct PdfaState {
    pub level: Level,
    pub issues: Option<Vec<Issue>>,
    pub fixed: Vec<String>,
}

impl Default for PdfaState {
    fn default() -> Self {
        PdfaState { level: Level::A2b, issues: None, fixed: Vec::new() }
    }
}

impl PdfCraftApp {
    pub fn pdfa_verify(&mut self) {
        let Some((_, id)) = self.active_ids() else { return };
        let level = self.pdfa.level;
        self.pdfa.issues = self.session.get(id).map(|d| d.pdfa_verify(level));
        self.pdfa.fixed.clear();
    }

    pub fn pdfa_convert(&mut self) {
        let level = self.pdfa.level;
        if self.apply_edit(pdfcraft_engine::Edit::ConvertPdfA { level }) {
            self.pdfa_verify();
            let left = self.pdfa.issues.as_ref().map_or(0, Vec::len);
            self.notify(if left == 0 {
                crate::i18n::fmt(
                    tl!("Pagewise's checks now find no problems for {level}. This is not a validator result. Save to keep the changes."),
                    &[("level", level.label())],
                )
            } else if left == 1 {
                crate::i18n::fmt(tl!("Fixed what could be fixed; 1 problem remains"), &[])
            } else {
                crate::i18n::fmt(tl!("Fixed what could be fixed; {n} problems remain"), &[("n", &left.to_string())])
            });
        }
    }
}

/// Returns `true` to close.
pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp, t: &Tokens) -> bool {
    ui.label(egui::RichText::new("PDF/A").font(theme::semibold(crate::theme::size::LARGE_HEADING)));
    ui.add_space(6.0);
    let declared = app.active_ids().and_then(|(_, id)| app.session.get(id)).map(|d| d.standards()).unwrap_or_default();
    let mut standards: Vec<String> = declared.pdfa.iter().map(|(p, c)| format!("PDF/A-{p}{}", c.to_lowercase())).collect();
    standards.extend(declared.pdfua.map(|p| format!("PDF/UA-{p}")));
    let shown = if standards.is_empty() { tl!("none").to_string() } else { standards.join(", ") };
    let removal = pdfcraft_engine::Edit::RemoveStandardId { standard: pdfcraft_engine::Standard::PdfA };
    let mut remove = false;
    ui.horizontal(|ui| {
        ui.label(crate::i18n::fmt(tl!("Declared conformance: {shown}"), &[("shown", &shown)]));
        // Worded as Edit ▸ Undo will name it.
        remove = declared.pdfa.is_some() && widgets::pill_button(ui, &crate::i18n::edit_label(&removal.label()), false).clicked();
    });
    if remove && app.apply_edit(removal) {
        app.pdfa.issues = None;
    }
    if !declared.output_intents.is_empty() {
        ui.label(
            egui::RichText::new(crate::i18n::fmt(tl!("Output intent: {list}"), &[("list", &declared.output_intents.join(", "))])).color(t.text_muted),
        );
    }
    ui.add_space(6.0);
    let before = app.pdfa.level;
    ui.horizontal(|ui| {
        ui.label(tl!("Conformance level:"));
        craft_ui::ComboBox::from_id_salt("pdfa-level").selected_text(app.pdfa.level.label()).show_ui(ui, |ui| {
            for l in [Level::A2b, Level::A3b] {
                ui.selectable_value(&mut app.pdfa.level, l, l.label());
            }
        });
    });
    if app.pdfa.level != before {
        app.pdfa.issues = None;
    }
    ui.add_space(6.0);
    egui::Frame::new().fill(t.hover).corner_radius(egui::CornerRadius::same(crate::theme::radius::CONTROL)).inner_margin(egui::Margin::same(8)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                ui.set_min_height(120.0);
                match &app.pdfa.issues {
                    None => {
                        ui.label(egui::RichText::new(tl!("Verify to see what the document needs.")).color(t.text_muted));
                    }
                    Some(v) if v.is_empty() => {
                        ui.label(crate::i18n::fmt(
                            tl!("Pagewise's checks found no problems for {level}. This is not a validator result."),
                            &[("level", app.pdfa.level.label())],
                        ));
                    }
                    Some(v) => {
                        for i in v {
                            let page = i.page.map(|p| crate::i18n::fmt(tl!(" (page {p})"), &[("p", &(p + 1).to_string())])).unwrap_or_default();
                            let fix = if i.fixable { String::new() } else { tl!("  · not fixable here").to_string() };
                            // The verifier hands the wording over whole, with the document's own name
                            // apart from it, so the problem reads in this language and the name as it is.
                            ui.label(format!("{}{page}", i.said(&crate::i18n::words)));
                            ui.label(egui::RichText::new(format!("ISO 19005 {}{fix}", i.clause)).small().color(t.text_muted));
                        }
                    }
                }
            });
        },
    );
    ui.add_space(10.0);
    let mut close = false;
    let mut action = None;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::pill_button(ui, tl!("Save as PDF/A"), true).clicked() {
                action = Some(true);
            }
            if widgets::pill_button(ui, tl!("Verify"), false).clicked() {
                action = Some(false);
            }
            if widgets::pill_button(ui, tl!("Close"), false).clicked() {
                close = true;
            }
        });
    });
    match action {
        Some(true) => app.pdfa_convert(),
        Some(false) => app.pdfa_verify(),
        None => {}
    }
    close
}

impl PdfCraftApp {
    /// Standards ▸ PDF/UA ▸ Verify.
    pub fn pdfua_verify(&mut self) {
        let Some((_, id)) = self.active_ids() else { return };
        self.pdfua = self.session.get(id).map(|d| d.pdfua_verify());
    }

    /// Standards ▸ Save as PDF/UA: only when nothing it can't fix remains, so the file isn't
    /// identified as PDF/UA with known problems.
    pub fn pdfua_convert(&mut self) {
        self.pdfua_verify();
        if self.pdfua.as_ref().is_some_and(|v| v.iter().any(|i| !i.fixable)) {
            self.notify_tr("Fix the problems listed first; nothing was changed");
            return;
        }
        if self.apply_edit(pdfcraft_engine::Edit::ConvertPdfUa) {
            self.pdfua_verify();
            self.notify(crate::i18n::fmt(
                tl!("Pagewise's checks now find no problems for {level}. This is not a validator result. Save to keep the changes."),
                &[("level", "PDF/UA-1")],
            ));
        }
    }
}

/// Standards ▸ PDF/UA: what the document declares, the problems found for PDF/UA-1, and Save as
/// PDF/UA. Returns `true` to close.
pub(crate) fn pdfua_body(ui: &mut egui::Ui, app: &mut PdfCraftApp, t: &Tokens) -> bool {
    crate::widgets::fit_width(ui, 560.0);
    ui.label(egui::RichText::new("PDF/UA").font(theme::semibold(crate::theme::size::LARGE_HEADING)));
    ui.add_space(6.0);
    let declared = app.active_ids().and_then(|(_, id)| app.session.get(id)).map(|d| d.standards()).unwrap_or_default();
    let shown = declared.pdfua.map(|p| format!("PDF/UA-{p}")).unwrap_or_else(|| tl!("none").to_string());
    ui.label(crate::i18n::fmt(tl!("Declared conformance: {shown}"), &[("shown", &shown)]));
    ui.add_space(6.0);
    egui::Frame::new().fill(t.hover).corner_radius(egui::CornerRadius::same(crate::theme::radius::CONTROL)).inner_margin(egui::Margin::same(8)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                ui.set_min_height(120.0);
                match &app.pdfua {
                    None => {
                        ui.label(egui::RichText::new(tl!("Verify to see what the document needs.")).color(t.text_muted));
                    }
                    Some(v) if v.is_empty() => {
                        ui.label(crate::i18n::fmt(
                            tl!("Pagewise's checks found no problems for {level}. This is not a validator result."),
                            &[("level", "PDF/UA-1")],
                        ));
                    }
                    Some(v) => {
                        for i in v {
                            let fix = if i.fixable { String::new() } else { tl!("  · not fixable here").to_string() };
                            ui.label(i.said(&|s| tl!(s).to_string()));
                            ui.label(egui::RichText::new(format!("ISO 14289-1 {}{fix}", i.clause)).small().color(t.text_muted));
                        }
                    }
                }
            });
        },
    );
    ui.add_space(10.0);
    let mut close = false;
    let mut action = None;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::pill_button(ui, tl!("Save as PDF/UA"), true).clicked() {
                action = Some(true);
            }
            if widgets::pill_button(ui, tl!("Verify"), false).clicked() {
                action = Some(false);
            }
            if widgets::pill_button(ui, tl!("Close"), false).clicked() {
                close = true;
            }
        });
    });
    match action {
        Some(true) => app.pdfua_convert(),
        Some(false) => app.pdfua_verify(),
        None => {}
    }
    close
}

impl PdfCraftApp {
    /// Standards ▸ PDF/X ▸ Verify.
    pub fn pdfx_verify(&mut self) {
        let Some((_, id)) = self.active_ids() else { return };
        self.pdfx = self.session.get(id).map(|d| d.pdfx_verify());
    }

    /// Standards ▸ Save as PDF/X: only when nothing it can't fix remains, so the file isn't
    /// identified as PDF/X with known problems.
    pub fn pdfx_convert(&mut self) {
        self.pdfx_verify();
        if self.pdfx.as_ref().is_some_and(|v| v.iter().any(|i| !i.fixable)) {
            self.notify_tr("Fix the problems listed first; nothing was changed");
            return;
        }
        if self.apply_edit(pdfcraft_engine::Edit::ConvertPdfX) {
            self.pdfx_verify();
            self.notify(crate::i18n::fmt(
                tl!("Pagewise's checks now find no problems for {level}. This is not a validator result. Save to keep the changes."),
                &[("level", pdfcraft_engine::pdfx::VERSION)],
            ));
        }
    }
}

/// Standards ▸ PDF/X: the problems found for PDF/X-4, and Save as PDF/X. Returns `true` to close.
pub(crate) fn pdfx_body(ui: &mut egui::Ui, app: &mut PdfCraftApp, t: &Tokens) -> bool {
    crate::widgets::fit_width(ui, 560.0);
    ui.label(egui::RichText::new("PDF/X").font(theme::semibold(crate::theme::size::LARGE_HEADING)));
    ui.add_space(6.0);
    let declared = app.active_ids().and_then(|(_, id)| app.session.get(id)).map(|d| d.standards()).unwrap_or_default();
    if !declared.output_intents.is_empty() {
        ui.label(
            egui::RichText::new(crate::i18n::fmt(tl!("Output intent: {list}"), &[("list", &declared.output_intents.join(", "))])).color(t.text_muted),
        );
    }
    ui.add_space(6.0);
    egui::Frame::new().fill(t.hover).corner_radius(egui::CornerRadius::same(crate::theme::radius::CONTROL)).inner_margin(egui::Margin::same(8)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                ui.set_min_height(120.0);
                match &app.pdfx {
                    None => {
                        ui.label(egui::RichText::new(tl!("Verify to see what the document needs.")).color(t.text_muted));
                    }
                    Some(v) if v.is_empty() => {
                        ui.label(crate::i18n::fmt(
                            tl!("Pagewise's checks found no problems for {level}. This is not a validator result."),
                            &[("level", pdfcraft_engine::pdfx::VERSION)],
                        ));
                    }
                    Some(v) => {
                        for i in v {
                            let fix = if i.fixable { String::new() } else { tl!("  · not fixable here").to_string() };
                            ui.label(i.said(&|s| tl!(s).to_string()));
                            ui.label(egui::RichText::new(format!("ISO 15930-7 {}{fix}", i.clause)).small().color(t.text_muted));
                        }
                    }
                }
            });
        },
    );
    ui.add_space(10.0);
    let mut close = false;
    let mut action = None;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::pill_button(ui, tl!("Save as PDF/X"), true).clicked() {
                action = Some(true);
            }
            if widgets::pill_button(ui, tl!("Verify"), false).clicked() {
                action = Some(false);
            }
            if widgets::pill_button(ui, tl!("Close"), false).clicked() {
                close = true;
            }
        });
    });
    match action {
        Some(true) => app.pdfx_convert(),
        Some(false) => app.pdfx_verify(),
        None => {}
    }
    close
}

impl PdfCraftApp {
    /// Prepress ▸ Preflight ▸ Analyze: run the chosen profile.
    pub fn preflight_analyze(&mut self) {
        let Some((_, id)) = self.active_ids() else { return };
        let profile = self.preflight.0;
        self.preflight.1 = self.session.get(id).map(|d| d.preflight(profile, &crate::i18n::words));
    }

    /// Prepress ▸ Preflight ▸ Fix: the profile's fixup (that standard's Save as), then a new run.
    pub fn preflight_fix(&mut self) {
        let Some(edit) = self.preflight.0.fixup() else { return };
        if self.apply_edit(edit) {
            self.preflight_analyze();
        }
    }

    /// The last run as a plain-text report.
    pub fn preflight_report(&self) -> Option<String> {
        let findings = self.preflight.1.as_ref()?;
        let name = self.active_ids().and_then(|(_, id)| self.session.get(id)).map(|d| d.name.clone()).unwrap_or_default();
        Some(pdfcraft_engine::preflight_run::report(&name, self.preflight.0, findings, &crate::i18n::words))
    }
}

/// Prepress ▸ Preflight: pick a profile, analyze, fix what the profile's fixup can, copy a
/// report. Returns `true` to close.
pub(crate) fn preflight_body(ui: &mut egui::Ui, app: &mut PdfCraftApp, t: &Tokens) -> bool {
    use pdfcraft_engine::preflight_run::{Profile, Severity};
    crate::widgets::fit_width(ui, 600.0);
    ui.label(egui::RichText::new(tl!("Preflight")).font(theme::semibold(crate::theme::size::LARGE_HEADING)));
    ui.add_space(6.0);
    let before = app.preflight.0;
    ui.horizontal(|ui| {
        ui.label(tl!("Profile:"));
        craft_ui::ComboBox::from_id_salt("preflight-profile").selected_text(tl!(app.preflight.0.label())).show_ui(ui, |ui| {
            for p in Profile::ALL {
                ui.selectable_value(&mut app.preflight.0, p, tl!(p.label()));
            }
        });
    });
    if app.preflight.0 != before {
        app.preflight.1 = None;
    }
    ui.add_space(6.0);
    egui::Frame::new().fill(t.hover).corner_radius(egui::CornerRadius::same(crate::theme::radius::CONTROL)).inner_margin(egui::Margin::same(8)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                ui.set_min_height(140.0);
                match &app.preflight.1 {
                    None => {
                        ui.label(egui::RichText::new(tl!("Verify to see what the document needs.")).color(t.text_muted));
                    }
                    Some(v) if v.is_empty() => {
                        ui.label(crate::i18n::fmt(
                            tl!("Pagewise's checks found no problems for {level}. This is not a validator result."),
                            &[("level", tl!(app.preflight.0.label()))],
                        ));
                    }
                    Some(v) => {
                        for f in v {
                            let colour = match f.severity {
                                Severity::Error => t.danger,
                                Severity::Warning => t.warning,
                                Severity::Info => t.text_muted,
                            };
                            let page = f.page.map(|p| crate::i18n::fmt(tl!(" (page {p})"), &[("p", &p.to_string())])).unwrap_or_default();
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(tl!(f.severity.label())).color(colour));
                                ui.label(format!("{}{page}", f.text));
                            });
                            let fix =
                                if f.fixable || app.preflight.0.fixup().is_none() { String::new() } else { tl!("  · not fixable here").to_string() };
                            if let Some(source) = &f.source {
                                ui.label(egui::RichText::new(format!("{source}{fix}")).small().color(t.text_muted));
                            }
                        }
                    }
                }
            });
        },
    );
    ui.add_space(10.0);
    let mut close = false;
    let mut action = None;
    let can_fix = app.preflight.0.fixup().is_some() && app.preflight.1.as_ref().is_some_and(|v| v.iter().any(|f| f.fixable));
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::pill_button(ui, tl!("Analyze"), true).clicked() {
                action = Some(0);
            }
            if can_fix && widgets::pill_button(ui, tl!("Fix"), false).clicked() {
                action = Some(1);
            }
            if app.preflight.1.is_some() && widgets::pill_button(ui, tl!("Copy report"), false).clicked() {
                action = Some(2);
            }
            if widgets::pill_button(ui, tl!("Close"), false).clicked() {
                close = true;
            }
        });
    });
    match action {
        Some(0) => app.preflight_analyze(),
        Some(1) => app.preflight_fix(),
        Some(2) => {
            if let Some(text) = app.preflight_report() {
                ui.ctx().copy_text(text);
                app.notify_tr("Copied to the clipboard");
            }
        }
        _ => {}
    }
    close
}

#[cfg(test)]
mod wording_tests {
    /// The Standards panel reports what PdfCraft's own checks found; only a run of an external
    /// validator can state the stronger thing, and none is recorded here.
    #[test]
    fn no_standards_panel_wording_claims_conformance() {
        let source = include_str!("standards_ui.rs");
        // Built in pieces so that this file does not match itself.
        for phrase in [concat!("conform", "s to"), concat!("now ", "conforms")] {
            assert!(!source.contains(phrase), "a standards message makes a claim only a validator run can make: {phrase}");
        }
    }
}
