//! Protect ▸ Encrypt with certificate: choose the recipients' certificates and what they may do,
//! then save a copy only they can open, with their digital IDs. The open document stays as it
//! is: this application doesn't open certificate-protected files for viewing.

use std::sync::Arc;

use egui::{Align, Layout};
use pdfcraft_engine::{CertificateProtection, Changes, Printing};

#[cfg(not(target_arch = "wasm32"))]
use crate::file_filter::AddFilterAnyCase as _;
use crate::{PdfCraftApp, theme, widgets};

/// A recipient: the certificate's subject, who issued it, and its DER.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Recipient {
    pub(crate) name: String,
    pub(crate) issuer: String,
    pub(crate) der: Arc<[u8]>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Draft {
    pub(crate) recipients: Vec<Recipient>,
    pub(crate) printing: Printing,
    pub(crate) changes: Changes,
    pub(crate) copy: bool,
    pub(crate) accessibility: bool,
}

impl Default for Draft {
    fn default() -> Self {
        Draft { recipients: Vec::new(), printing: Printing::High, changes: Changes::AnyExceptExtract, copy: true, accessibility: true }
    }
}

impl Draft {
    pub(crate) fn protection(&self) -> CertificateProtection {
        CertificateProtection {
            recipients: self.recipients.iter().map(|r| r.der.clone()).collect(),
            printing: self.printing,
            changes: self.changes,
            copy: self.copy,
            accessibility: self.accessibility,
            encrypt_metadata: true,
        }
    }
}

impl PdfCraftApp {
    /// Add the certificates in picked files as recipients. A file with no certificate, or one
    /// whose key can't receive, is named in a notice and left out.
    pub(crate) fn add_recipient_certificates(&mut self, files: Vec<(String, Vec<u8>)>) {
        for (name, bytes) in files {
            // A bundle's first certificate is the person's; the rest is their chain.
            let Some(cert) = pdfcraft_engine::sign::x509::load_certificates(&bytes).ok().and_then(|c| c.into_iter().next()) else {
                self.notify_fmt("No certificate could be read from {name}.", &[("name", &name)]);
                continue;
            };
            if !pdfcraft_engine::sign::envelope::can_receive(&cert) {
                self.notify_fmt("{name} has no RSA key, which certificate encryption needs.", &[("name", &cert.subject.display_name())]);
                continue;
            }
            if self.certificate_draft.recipients.iter().any(|r| *r.der == *cert.raw) {
                continue;
            }
            self.certificate_draft.recipients.push(Recipient {
                name: cert.subject.display_name(),
                issuer: cert.issuer.display_name(),
                der: Arc::from(cert.raw),
            });
        }
    }

    /// Save the protected copy: where the user picks (or `save_override` in tests). Returns
    /// whether it was written already, so the dialog can close; a picked place closes it once
    /// the copy is written there.
    pub(crate) fn save_certificate_protected_copy(&mut self) -> bool {
        let Some((_, id)) = self.active_ids() else { return false };
        let protection = self.certificate_draft.protection();
        let bytes = match self.session.certificate_protected_copy(id, &protection) {
            Ok(b) => b,
            Err(e) => {
                self.notify_command_failed("protect.certificate", e);
                return false;
            }
        };
        let Some(doc) = self.session.get(id) else { return false };
        let stem = doc.name.trim_end_matches(".pdf").trim_end_matches(".PDF").to_string();
        let name = crate::i18n::fmt(tl!("{name} (encrypted).pdf"), &[("name", &stem)]);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let folder = doc.path.clone();
            let write = move |app: &mut Self, path: std::path::PathBuf| match crate::editing::write_atomically(&path.to_string_lossy(), &bytes) {
                Ok(()) => {
                    app.notify_fmt("Saved an encrypted copy to {path}", &[("path", &path.display().to_string())]);
                    app.dialog = None;
                }
                Err(e) => app.notify_fmt("Couldn't write {name}: {e}", &[("name", &path.display().to_string()), ("e", &e.to_string())]),
            };
            match self.save_override.clone() {
                Some(p) => {
                    write(self, p.into());
                    self.dialog.is_none()
                }
                None => {
                    let dialog = rfd::AsyncFileDialog::new()
                        .set_title(tl!("Save encrypted copy").to_string())
                        .add_filter_any_case("PDF", &["pdf"])
                        .set_file_name(name);
                    let dialog = crate::editing::in_document_folder(dialog, folder.as_deref());
                    self.ask_one(crate::pickers::Ask::Save(dialog), None, write);
                    false
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        match crate::editing::download(&name, &bytes) {
            Err(e) => {
                self.notify_command_failed("protect.certificate", e);
                false
            }
            Ok(()) => true,
        }
    }
}

/// The dialog. Returns whether it closes.
pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp) -> bool {
    let t = crate::theme::Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(tl!("Encrypt with certificate")).font(theme::semibold(theme::size::LARGE_HEADING)));
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(tl!("Only these recipients can open the copy, with their digital IDs. The document you have open stays as it is."))
            .color(t.text_muted)
            .font(theme::regular(theme::size::SMALL)),
    );
    ui.add_space(8.0);
    ui.label(egui::RichText::new(tl!("Recipients")).font(theme::semibold(theme::size::BODY)));
    let mut remove = None;
    if app.certificate_draft.recipients.is_empty() {
        ui.label(egui::RichText::new(tl!("No recipients yet.")).color(t.text_faint));
    }
    for (i, r) in app.certificate_draft.recipients.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(&r.name);
                ui.label(
                    egui::RichText::new(crate::i18n::fmt(tl!("Issued by {issuer}"), &[("issuer", &r.issuer)]))
                        .color(t.text_muted)
                        .font(theme::regular(theme::size::SMALL)),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::pill_button(ui, tl!("Remove"), false).clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        app.certificate_draft.recipients.remove(i);
    }
    if widgets::pill_button(ui, tl!("Add certificate…"), false).clicked() {
        app.pick_files(crate::files::FilePurpose::RecipientCertificates, true);
    }
    ui.add_space(10.0);
    let d = &mut app.certificate_draft;
    // Each label above its choice where the two side by side would run past the room the dialog
    // has: a small window, or a language whose labels run long.
    let width = |text: &str, ui: &egui::Ui| {
        egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body).size().x
    };
    let labels_w = width(tl!("Printing allowed"), ui).max(width(tl!("Changes allowed"), ui));
    let stack = labels_w + 12.0 + 300.0 + ui.spacing().icon_width > ui.available_width() + widgets::dialog_slack(ui.ctx());
    let combo_w = 300.0_f32.min(ui.available_width() - ui.spacing().icon_width - 16.0);
    let form = |ui: &mut egui::Ui| {
        ui.label(tl!("Printing allowed"));
        let opts = [(Printing::None, tl!("None")), (Printing::Low, tl!("Low Resolution (150 dpi)")), (Printing::High, tl!("High Resolution"))];
        let cur = opts.iter().find(|(o, _)| *o == d.printing).map_or(tl!("High Resolution"), |(_, l)| *l);
        craft_ui::ComboBox::from_id_salt("certificate-print").width(combo_w).selected_text(cur).show_ui(ui, |ui| {
            for (o, l) in opts {
                ui.selectable_value(&mut d.printing, o, l);
            }
        });
        if !stack {
            ui.end_row();
        }
        ui.label(tl!("Changes allowed"));
        let opts = [
            (Changes::None, tl!("None")),
            (Changes::Pages, tl!("Inserting, deleting, and rotating pages")),
            (Changes::FillSign, tl!("Filling in form fields and signing existing signature fields")),
            (Changes::CommentFillSign, tl!("Commenting, filling in form fields, and signing existing signature fields")),
            (Changes::AnyExceptExtract, tl!("Any except extracting pages")),
        ];
        let cur = opts.iter().find(|(o, _)| *o == d.changes).map_or(tl!("None"), |(_, l)| *l);
        craft_ui::ComboBox::from_id_salt("certificate-changes").width(combo_w).selected_text(cur).show_ui(ui, |ui| {
            for (o, l) in opts {
                ui.selectable_value(&mut d.changes, o, l);
            }
        });
        if !stack {
            ui.end_row();
        }
        if !stack {
            ui.label("");
        }
        ui.vertical(|ui| {
            ui.add(widgets::checkbox(&mut d.copy, tl!("Enable copying of text, images, and other content")));
            ui.add(widgets::checkbox(&mut d.accessibility, tl!("Enable text access for screen reader devices for the visually impaired")));
        });
        if !stack {
            ui.end_row();
        }
    };
    if stack {
        ui.vertical(form);
    } else {
        egui::Grid::new("certificate-permissions").num_columns(2).spacing([12.0, 8.0]).show(ui, form);
    }
    ui.add_space(12.0);
    let mut close = false;
    let mut save = false;
    // In a row of its own: a right-to-left layout straight in the dialog takes all the height it
    // is offered, which grew the dialog a little every frame and moved its controls under the
    // pointer.
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let ready = !app.certificate_draft.recipients.is_empty();
            if widgets::pill_button_enabled(ui, ready, tl!("Save encrypted copy…"), true).clicked() {
                save = true;
            }
            if widgets::pill_button(ui, tl!("Cancel"), false).clicked() {
                close = true;
            }
        });
    });
    if save {
        close |= app.save_certificate_protected_copy();
    }
    close
}
