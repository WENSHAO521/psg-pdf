//! Certificates ▸ Timestamp: add a document timestamp (RFC 3161) from a timestamp server the
//! user names. The request waits on its own thread; the answer is checked, saved and shown as
//! signing does.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Align, Layout};
use pdfcraft_engine::{DocId, EditError, TimestampJob, TimestampTransport};

#[cfg(not(target_arch = "wasm32"))]
use crate::file_filter::AddFilterAnyCase as _;
use crate::theme::Tokens;
use crate::{PdfCraftApp, theme, widgets};

/// A timestamp waiting on its server.
pub struct Waiting {
    job: TimestampJob,
    path: PathBuf,
    server: String,
    answer: Receiver<Result<Arc<Vec<u8>>, EditError>>,
}

#[derive(Default)]
pub struct TimestampState {
    pub waiting: Option<Waiting>,
    /// Stands in for the app's HTTP client (tests, hosts).
    pub transport: Option<Arc<TimestampTransport>>,
}

impl TimestampState {
    /// Whether a timestamp is on its way for `doc`.
    pub fn waiting_for(&self, doc: DocId) -> bool {
        self.waiting.as_ref().is_some_and(|w| w.job.doc() == doc)
    }
}

impl PdfCraftApp {
    /// The transport the request goes through: a stand-in, else the app's HTTP client.
    fn timestamp_transport(&self) -> Option<Arc<TimestampTransport>> {
        if let Some(t) = &self.timestamp.transport {
            return Some(t.clone());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Some(Arc::new(crate::platform::timestamp_net::send))
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }

    /// Start a timestamp for the active document from the server in the preferences: ask where to
    /// save it, then send the request. Returns `false` with a notice when it can't start.
    pub(crate) fn start_timestamp(&mut self) -> bool {
        let Some((_, doc)) = self.active_ids() else { return false };
        if self.timestamp.waiting.is_some() {
            self.notify_tr("A timestamp is already on its way");
            return false;
        }
        let server = match pdfcraft_engine::timestamp_server_url(&self.timestamp_server) {
            Ok(s) => s,
            Err(e) => {
                self.notify_command_failed("sign.timestamp", e);
                return false;
            }
        };
        let Some(transport) = self.timestamp_transport() else {
            self.notify_tr("This version can't reach a timestamp server");
            return false;
        };
        // What was typed while the dialog was open goes in too.
        if !self.commit_typing_in(doc) {
            return false;
        }
        let job = match self.session.timestamp_job(doc, String::new()) {
            Ok(j) => j,
            Err(e) => {
                self.notify_command_failed("sign.timestamp", e);
                return false;
            }
        };
        let send = move |app: &mut Self, path: PathBuf| {
            let (tx, answer) = std::sync::mpsc::channel();
            let worker = job.clone();
            let url = server.clone();
            let ctx = app.ctx.clone();
            let spawned = std::thread::Builder::new().name("pdfcraft-timestamp".into()).spawn(move || {
                let result =
                    pdfcraft_engine::TimestampServer::new(&url, transport.as_ref()).map_err(EditError::Invalid).and_then(|tsa| worker.run(&tsa));
                let _ = tx.send(result);
                if let Some(ctx) = ctx {
                    ctx.request_repaint();
                }
            });
            match spawned {
                Ok(_) => app.timestamp.waiting = Some(Waiting { job, path, server, answer }),
                Err(e) => app.notify_command_failed("sign.timestamp", e),
            }
        };
        let name = self.session.get(doc).map(|d| d.name.clone()).unwrap_or_default();
        let stem = name.trim_end_matches(".pdf").trim_end_matches(".PDF").to_string();
        match self.save_override.clone() {
            Some(p) => {
                send(self, PathBuf::from(p));
                true
            }
            #[cfg(not(target_arch = "wasm32"))]
            None => {
                let folder = self.session.get(doc).and_then(|d| d.path.clone());
                let dialog = rfd::AsyncFileDialog::new().add_filter_any_case("PDF", &["pdf"]).set_file_name(format!("{stem}_timestamped.pdf"));
                let dialog = crate::editing::in_document_folder(dialog, folder.as_deref());
                self.ask_one(crate::pickers::Ask::Save(dialog), Some(doc), send)
            }
            #[cfg(target_arch = "wasm32")]
            None => {
                let _ = (stem, send);
                false
            }
        }
    }

    /// Pick up the server's answer (each frame): check the timestamped file, save it where the
    /// user chose, and show it.
    pub(crate) fn poll_timestamp(&mut self) {
        let Some(w) = self.timestamp.waiting.as_ref() else { return };
        let result = match w.answer.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(EditError::Invalid("the timestamp request stopped without an answer".into())),
        };
        let Some(w) = self.timestamp.waiting.take() else { return };
        let saved = result.and_then(|stamped| {
            self.session.check_timestamped(&w.job, &stamped)?;
            crate::editing::write_atomically(&w.path.to_string_lossy(), stamped.as_slice()).map_err(|e| EditError::Write(e.to_string()))?;
            Ok(stamped)
        });
        let stamped = match saved {
            Ok(s) => s,
            Err(e) => {
                self.notify_fmt("No timestamp from {server}: {e}", &[("server", &w.server), ("e", &e.to_string())]);
                return;
            }
        };
        let doc = w.job.doc();
        let path = w.path.to_string_lossy().into_owned();
        // Our own write is not a change on disk to reload (#431).
        #[cfg(not(target_arch = "wasm32"))]
        self.watch.known_now(doc, &path);
        if let Err(e) = self.session.mark_signed(doc, stamped, Some(path.clone())) {
            self.notify_command_failed("sign.timestamp", e);
            return;
        }
        #[cfg(target_os = "macos")]
        crate::macos_association::repair(&w.path);
        if let Some(view) = self.views.iter_mut().find(|v| v.id == doc) {
            view.invalidate_content();
        }
        self.right = Some(crate::RightPanel::Signatures);
        self.notify_fmt("Timestamp added and saved to {path}", &[("path", &path)]);
    }
}

/// The Timestamp dialog. Returns `true` to close.
pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp, t: &Tokens) -> bool {
    crate::widgets::fit_width(ui, 460.0);
    ui.label(egui::RichText::new(tl!("Add a document timestamp")).font(theme::semibold(crate::theme::size::LARGE_HEADING)));
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(tl!(
            "A timestamp server confirms when the document existed in its current form. Only a fingerprint of the file is sent, never its contents."
        ))
        .color(t.text_muted),
    );
    ui.add_space(8.0);
    let server_label = ui.label(tl!("Timestamp server:"));
    ui.add(widgets::line(&mut app.timestamp_server).hint_text("https://").desired_width(f32::INFINITY).id_salt("timestamp-server"))
        .labelled_by(server_label.id);
    let waiting = app.active_ids().is_some_and(|(_, doc)| app.timestamp.waiting_for(doc));
    if waiting {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(tl!("Waiting for the timestamp server…"));
        });
    }
    ui.add_space(10.0);
    let mut close = false;
    let mut go = false;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let ready = !waiting && !app.timestamp_server.trim().is_empty();
        go = widgets::pill_button_enabled(ui, ready, tl!("Add timestamp…"), true).clicked();
        close = widgets::pill_button(ui, tl!("Close"), false).clicked();
    });
    if go && app.start_timestamp() {
        close = true;
    }
    close
}
