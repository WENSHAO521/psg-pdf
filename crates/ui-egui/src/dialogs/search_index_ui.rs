//! Search index ▸ Manage embedded index: make, update or remove the index of the page text that
//! Panopage keeps inside the PDF. Making it reads every page on a worker, which can be stopped;
//! the index is written as one undoable edit when it is done.

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
};

use pdfcraft_engine::{DocId, Edit, search_index::SearchIndex};

use crate::PdfCraftApp;

struct Job {
    doc: DocId,
    generation: u64,
    pages: usize,
    receiver: mpsc::Receiver<Result<SearchIndex, String>>,
    cancel: Arc<AtomicBool>,
    done: Arc<AtomicUsize>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(crate) struct Draft {
    job: Option<Job>,
    /// The last thing to tell: the index was made, or what went wrong.
    note: Option<Result<String, String>>,
    /// The index's status for one (document, edit generation): reading it decompresses the index
    /// and fingerprints every page, too much for every frame.
    status: Option<(DocId, u64, Option<pdfcraft_engine::search_index::IndexStatus>)>,
}

impl Draft {
    pub(crate) fn cancel(&mut self) {
        self.job = None;
        self.note = None;
        self.status = None;
    }

    /// The document's index status, read again only after an edit.
    fn status(&mut self, doc: &pdfcraft_engine::Document) -> Option<pdfcraft_engine::search_index::IndexStatus> {
        let generation = doc.edit_generation();
        match &self.status {
            Some((id, g, status)) if *id == doc.id && *g == generation => status.clone(),
            _ => {
                let status = doc.search_index_status();
                self.status = Some((doc.id, generation, status.clone()));
                status
            }
        }
    }

    pub(crate) fn clear_note(&mut self) {
        self.note = None;
    }

    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
    }
}

/// Start reading every page of the active document into an index.
fn start(app: &mut PdfCraftApp, ctx: &egui::Context) {
    let Some((_, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    let (source, fingerprints, made) = (doc.export_source(), doc.page_fingerprints(), app.session.pdf_date_now());
    let (sender, receiver) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicUsize::new(0));
    let draft = &mut app.search_index_draft;
    draft.note = None;
    draft.job = Some(Job { doc: id, generation: doc.edit_generation(), pages: source.pages, receiver, cancel: cancel.clone(), done: done.clone() });
    let ctx = ctx.clone();
    let work = move || {
        let result = pdfcraft_engine::search_index::build(source, fingerprints, made, |n| {
            done.store(n, Ordering::Relaxed);
            ctx.request_repaint();
            !cancel.load(Ordering::Relaxed)
        });
        let _ = sender.send(result);
        ctx.request_repaint();
    };
    #[cfg(not(target_arch = "wasm32"))]
    if !app.run_inline {
        if let Err(error) = std::thread::Builder::new().name("search-index".into()).spawn(work) {
            draft.job = None;
            draft.note = Some(Err(error.to_string()));
        }
        return;
    }
    work();
}

/// A finished worker's index, embedded when the document is still the one it read.
fn finish(app: &mut PdfCraftApp) {
    let Some(job) = &app.search_index_draft.job else { return };
    let received = match job.receiver.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return,
        Err(mpsc::TryRecvError::Disconnected) => Err(tl!("Making the index stopped unexpectedly.").into()),
    };
    let (doc, generation) = (job.doc, job.generation);
    app.search_index_draft.job = None;
    let current = app.active_ids().is_some_and(|(_, id)| id == doc) && app.session.get(doc).is_some_and(|d| d.edit_generation() == generation);
    app.search_index_draft.note = Some(match received {
        Ok(_) if !current => Err(tl!("The document changed while its index was being made. Make it again.").into()),
        Ok(index) => {
            let pages = index.pages.len();
            if app.apply_edit(Edit::EmbedSearchIndex { index: Arc::new(index) }) {
                Ok(crate::i18n::fmt(tl!("The index of {n} pages is in the document. Save it to keep the index."), &[("n", &pages.to_string())]))
            } else {
                Err(tl!("The index couldn't be added to the document.").into())
            }
        }
        Err(e) => Err(e),
    });
}

pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp) -> bool {
    ui.heading(tl!("Manage embedded index"));
    finish(app);
    let Some((_, id)) = app.active_ids() else { return true };
    let Some(doc) = app.session.get(id) else { return true };
    if app.search_index_draft.job.as_ref().is_some_and(|job| job.doc != id) {
        app.search_index_draft.cancel();
    }
    if let Err(error) = doc.check_copying() {
        ui.label(error.to_string());
        return false;
    }
    ui.label(tl!("An embedded index keeps the text of every page inside the PDF, so Find goes to the pages that hold a word first."));
    ui.add_space(6.0);
    let status = app.search_index_draft.status(doc);
    let editable = doc.allows_modification() && doc.read_only_reason.is_none();
    match &status {
        None => {
            ui.label(tl!("This document has no embedded index."));
        }
        Some(s) if s.is_current() => {
            ui.label(crate::i18n::fmt(tl!("The embedded index covers all {n} pages."), &[("n", &s.pages.to_string())]));
        }
        Some(s) => {
            ui.label(crate::i18n::fmt(
                tl!("The embedded index is out of date: {n} pages changed since it was made. Find reads those pages as usual."),
                &[("n", &s.changed.len().to_string())],
            ));
        }
    }
    ui.add_space(6.0);
    let busy = app.search_index_draft.busy();
    let (mut make, mut remove, mut stop) = (false, false, false);
    ui.horizontal_wrapped(|ui| {
        let label = if status.is_some() { tl!("Update index") } else { tl!("Embed index") };
        make = crate::widgets::pill_button_enabled(ui, editable && !busy, label, true).clicked();
        remove = crate::widgets::pill_button_enabled(ui, editable && !busy && status.is_some(), tl!("Remove index"), false).clicked();
        if busy {
            stop = crate::widgets::pill_button(ui, tl!("Stop"), false).clicked();
        }
    });
    if let Some(job) = &app.search_index_draft.job {
        ui.horizontal(|ui| {
            ui.spinner();
            let done = job.done.load(Ordering::Relaxed).min(job.pages);
            ui.label(crate::i18n::fmt(tl!("Reading page {n} of {total}…"), &[("n", &done.to_string()), ("total", &job.pages.to_string())]));
        });
    }
    match &app.search_index_draft.note {
        Some(Ok(note)) => {
            ui.label(note.as_str());
        }
        Some(Err(error)) => {
            ui.colored_label(ui.visuals().error_fg_color, error.as_str());
        }
        None => {}
    }
    if stop {
        app.search_index_draft.cancel();
    } else if make {
        start(app, ui.ctx());
        finish(app);
    } else if remove {
        app.search_index_draft.note = None;
        if app.apply_edit(Edit::RemoveSearchIndex) {
            app.search_index_draft.note = Some(Ok(tl!("The embedded index was removed. Save the document to keep the change.").into()));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use crate::{Dialog, PdfCraftApp};
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn the_index_is_embedded_and_removed_from_its_dialog() {
        for inline in [true, false] {
            let bytes = pdfcraft_engine::Session::new().create_from_text("Index", "Alpha beta\u{c}Gamma beta").unwrap();
            let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_eframe(|_| {
                let mut app = PdfCraftApp::new();
                app.run_inline = inline;
                app.set_option("language", "en").unwrap();
                app.open_bytes("index.pdf", None, bytes.as_ref().clone()).unwrap();
                app.run_command("search.index");
                app
            });
            h.run_steps(3);
            assert_eq!(h.state().dialog, Some(Dialog::SearchIndex));
            h.get_by_label("This document has no embedded index.");
            h.get_by_label("Embed index").click();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while h.query_by_label("The embedded index covers all 2 pages.").is_none() {
                assert!(std::time::Instant::now() < deadline, "the index was not made");
                h.run_steps(1);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let s = h.state();
            let doc = s.session.get(s.views[0].id).unwrap();
            assert_eq!(doc.can_undo(), Some("Embed search index"));
            assert_eq!(doc.search_index_pages("beta"), Some(vec![0, 1]));
            h.get_by_label("Remove index").click();
            h.run_steps(3);
            h.get_by_label("This document has no embedded index.");
            let s = h.state();
            assert_eq!(s.session.get(s.views[0].id).unwrap().can_undo(), Some("Remove search index"));
        }
    }
}
