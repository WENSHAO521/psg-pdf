//! Export a PDF ▸ Image (PNG, JPEG, TIFF) and Text (Acrobat's Export a PDF tool, first formats).
//!
//! On the desktop the export runs on a worker thread and reports progress in the notice bar;
//! on the web it runs in place and downloads the files.

use std::sync::{Arc, Mutex};

use egui::{Align, Layout};
use pdfcraft_engine::export::{ExportSource, Exporter, ImageFormat};

#[cfg(not(target_arch = "wasm32"))]
use crate::file_filter::AddFilterAnyCase as _;
use crate::marks_ui::PageRange;
use crate::theme::{self, Tokens};
use crate::{PdfCraftApp, widgets};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Image,
    Text,
    /// Export all images: the images pages use, as files.
    AllImages,
    OutlinedPdf,
    /// Export to PostScript / EPS: the pages as pictures in a PostScript program.
    PostScript,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportDraft {
    pub dpi: f64,
    pub range: PageRange,
    pub format: ImageFormat,
    /// Export all images ▸ skip images with fewer pixels than this on their shorter side.
    pub min_side: u32,
    /// Export to PostScript ▸ write EPS (one page) rather than PostScript.
    pub eps: bool,
}

impl Default for ExportDraft {
    fn default() -> Self {
        Self { dpi: 150.0, range: PageRange::default(), format: ImageFormat::Png, min_side: 0, eps: false }
    }
}

/// Progress of a background export: (done, total, final message once finished).
pub type ExportStatus = Arc<Mutex<Option<(usize, usize, Option<String>)>>>;

pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp, t: &Tokens, kind: ExportKind) -> (bool, bool) {
    let count = app.active_ids().and_then(|(_, id)| app.session.get(id)).map(|d| d.info.pages.len()).unwrap_or(0);
    let d = &mut app.export_draft;
    ui.label(
        egui::RichText::new(match kind {
            ExportKind::Image => tl!("Export to Image"),
            ExportKind::Text => tl!("Export to Text"),
            ExportKind::AllImages => tl!("Export All Images"),
            ExportKind::OutlinedPdf => tl!("Export PDF with outlined text…"),
            ExportKind::PostScript => tl!("Export to PostScript"),
        })
        .font(theme::semibold(crate::theme::size::LARGE_HEADING)),
    );
    ui.add_space(8.0);
    if kind == ExportKind::Image || kind == ExportKind::PostScript {
        ui.horizontal(|ui| {
            ui.label(tl!("Resolution"));
            craft_ui::ComboBox::from_id_salt("export-dpi")
                .selected_text(crate::i18n::fmt(tl!("{dpi} pixels/inch"), &[("dpi", &d.dpi.to_string())]))
                .show_ui(ui, |ui| {
                    for dpi in [72.0, 96.0, 150.0, 300.0, 600.0] {
                        ui.selectable_value(&mut d.dpi, dpi, crate::i18n::fmt(tl!("{dpi} pixels/inch"), &[("dpi", &dpi.to_string())]));
                    }
                });
        });
    }
    if kind == ExportKind::PostScript {
        ui.horizontal(|ui| {
            ui.label(tl!("Format"));
            let label = |eps: bool| if eps { tl!("EPS (.eps), first page only") } else { tl!("PostScript (.ps)") };
            craft_ui::ComboBox::from_id_salt("export-ps").selected_text(label(d.eps)).show_ui(ui, |ui| {
                for eps in [false, true] {
                    ui.selectable_value(&mut d.eps, eps, label(eps));
                }
            });
        });
        ui.label(
            egui::RichText::new(tl!("Each page becomes a picture at this resolution, so its text can't be searched or copied in the PostScript."))
                .small()
                .color(t.text_faint),
        );
    } else if kind == ExportKind::Image {
        ui.horizontal(|ui| {
            ui.label(tl!("Format"));
            let mut quality = match d.format {
                ImageFormat::Jpeg { quality } => quality,
                _ => 85,
            };
            craft_ui::ComboBox::from_id_salt("export-format").selected_text(d.format.label()).show_ui(ui, |ui| {
                for f in [ImageFormat::Png, ImageFormat::Jpeg { quality }, ImageFormat::Tiff] {
                    let on = std::mem::discriminant(&d.format) == std::mem::discriminant(&f);
                    if ui.selectable_label(on, f.label()).clicked() {
                        d.format = f;
                    }
                }
            });
            if let ImageFormat::Jpeg { .. } = d.format {
                ui.label(tl!("Quality"));
                if crate::widgets::slider(ui, egui::Slider::new(&mut quality, 10..=100)).changed() {
                    d.format = ImageFormat::Jpeg { quality };
                }
            }
        });
        ui.label(
            egui::RichText::new(crate::i18n::fmt(tl!("One {f} file per page, named after the document."), &[("f", d.format.label())]))
                .small()
                .color(t.text_faint),
        );
    } else if kind == ExportKind::AllImages {
        ui.horizontal(|ui| {
            ui.label(tl!("Exclude images smaller than"));
            let label = move |n: u32| {
                if n == 0 { tl!("No limit").to_string() } else { crate::i18n::trn(crate::i18n::current(), u64::from(n), "{n} pixel", "{n} pixels") }
            };
            craft_ui::ComboBox::from_id_salt("export-min").selected_text(label(d.min_side)).show_ui(ui, |ui| {
                for n in [0, 16, 32, 64, 128, 256] {
                    ui.selectable_value(&mut d.min_side, n, label(n));
                }
            });
        });
        ui.label(
            egui::RichText::new(tl!("Each image once, named after the document and page. JPEG images are saved unchanged; others as PNG."))
                .small()
                .color(t.text_faint),
        );
    } else if kind == ExportKind::OutlinedPdf {
        ui.label(tl!("Save a separate PDF. Outlined page text can no longer be searched, copied, or read by assistive technology."));
    } else {
        ui.label(egui::RichText::new(tl!("Plain text in reading order; pages are separated by form feeds.")).small().color(t.text_faint));
    }
    ui.add_space(6.0);
    if kind != ExportKind::OutlinedPdf {
        ui.label(egui::RichText::new(tl!("Pages")).font(theme::semibold(crate::theme::size::BODY)));
        d.range.ui(ui, count);
    }
    ui.add_space(12.0);
    let (mut apply, mut cancel) = (false, false);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let ok = count > 0 && (kind == ExportKind::OutlinedPdf || !d.range.pages(count).is_empty());
        if widgets::pill_button_enabled(ui, ok, tl!("Export"), true).clicked() {
            apply = true;
        }
        if widgets::pill_button(ui, tl!("Cancel"), false).clicked() {
            cancel = true;
        }
    });
    (apply, cancel)
}

/// Write the files (`name`, bytes) produced for `pages`, reporting progress.
struct ExportTask<'a> {
    src: ExportSource,
    kind: ExportKind,
    eps: bool,
    dpi: f64,
    format: ImageFormat,
    min_side: u32,
    pages: Vec<usize>,
    stem: String,
    status: &'a ExportStatus,
    lang: crate::i18n::Lang,
}

fn run(task: ExportTask<'_>, mut sink: impl FnMut(&str, Vec<u8>) -> Result<(), String>) -> String {
    let ExportTask { src, kind, eps, dpi, format, min_side, pages, stem, status, lang } = task;
    // May run on a worker thread: messages are drawn in the UI's language.
    crate::i18n::set_current(lang);
    let total = pages.len();
    let set = |done: usize, msg: Option<String>| {
        if let Ok(mut s) = status.lock() {
            *s = Some((done, total, msg));
        }
    };
    if kind == ExportKind::AllImages {
        set(0, None);
        let out = match pdfcraft_engine::export::extract_images(&src, &pages, min_side) {
            Ok(o) => o,
            Err(e) => return crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e.to_string())]),
        };
        for (k, img) in out.images.iter().enumerate() {
            if let Err(e) = sink(&pdfcraft_engine::export::image_file_name(&stem, img, k + 1, src.pages), img.data.clone()) {
                return crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e.to_string())]);
            }
        }
        let n = out.images.len();
        let mut msg = if n == 1 {
            crate::i18n::fmt(tl!("Exported 1 image"), &[])
        } else {
            crate::i18n::fmt(tl!("Exported {n} images"), &[("n", &n.to_string())])
        };
        if !out.skipped.is_empty() {
            msg.push_str(&crate::i18n::fmt(
                tl!(" ({s} not exported: {first})"),
                &[("s", &out.skipped.len().to_string()), ("first", &out.skipped[0].2)],
            ));
        }
        return msg;
    }
    if kind == ExportKind::PostScript {
        set(0, None);
        use pdfcraft_engine::postscript::{PsKind, postscript};
        let (ps_kind, ext) = if eps { (PsKind::Eps, "eps") } else { (PsKind::PostScript, "ps") };
        let written = postscript(&src, &pages, dpi, ps_kind, &stem, &|| false).and_then(|ps| {
            let lowered = ps.lowered;
            sink(&format!("{stem}.{ext}"), ps.bytes).map(|()| lowered)
        });
        let lowered = match written {
            Err(e) => return crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e)]),
            Ok(lowered) => lowered,
        };
        let mut msg = if eps {
            crate::i18n::fmt(tl!("Exported page {n} as EPS"), &[("n", &pages.first().map_or(1, |p| p + 1).to_string())])
        } else if total == 1 {
            crate::i18n::fmt(tl!("Exported 1 page as PostScript"), &[])
        } else {
            crate::i18n::fmt(tl!("Exported {n} pages as PostScript"), &[("n", &total.to_string())])
        };
        // Pages too large for the renderer at the chosen resolution are drawn at the most it
        // allows: say so, as image export does.
        if let Some(lowest) = lowered.iter().map(|(_, d)| *d).reduce(f64::min) {
            msg.push_str(&crate::i18n::fmt(
                tl!(" ({n} at {dpi} dpi, the largest size they can be drawn at)"),
                &[("n", &lowered.len().to_string()), ("dpi", &format!("{lowest}"))],
            ));
        }
        return msg;
    }
    let mut ex = Exporter::from_source(src);
    match kind {
        // Handled above.
        ExportKind::AllImages | ExportKind::OutlinedPdf | ExportKind::PostScript => String::new(),
        ExportKind::Image => {
            set(0, None);
            // Pages are drawn several at once and handed over in order: the progress counts the
            // pages written so far.
            let mut done = 0;
            let result = ex.images(&pages, dpi, format, |p, img| {
                sink(&format!("{stem}_page_{}.{}", p + 1, format.extension()), img)?;
                done += 1;
                set(done, None);
                Ok(())
            });
            if let Err(e) = result {
                return crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e.to_string())]);
            }
            let mut msg = if total == 1 {
                crate::i18n::fmt(tl!("Exported 1 image"), &[])
            } else {
                crate::i18n::fmt(tl!("Exported {n} images"), &[("n", &total.to_string())])
            };
            // Pages too large for the renderer at the chosen resolution are drawn at the most it
            // allows: say so, rather than leave a smaller image unexplained.
            let lowered: Vec<f64> = pages.iter().map(|p| ex.dpi_used(*p, dpi)).filter(|used| *used < dpi.clamp(18.0, 1200.0) - 0.5).collect();
            if let Some(lowest) = lowered.iter().copied().reduce(f64::min) {
                msg.push_str(&crate::i18n::fmt(
                    tl!(" ({n} at {dpi} dpi, the largest size they can be drawn at)"),
                    &[("n", &lowered.len().to_string()), ("dpi", &format!("{}", lowest.floor()))],
                ));
            }
            msg
        }
        ExportKind::Text => {
            set(0, None);
            match ex.text_of(&pages).and_then(|text| sink(&format!("{stem}.txt"), text.into_bytes())) {
                Ok(()) => {
                    if total == 1 {
                        crate::i18n::fmt(tl!("Exported the text of 1 page"), &[])
                    } else {
                        crate::i18n::fmt(tl!("Exported the text of {n} pages"), &[("n", &total.to_string())])
                    }
                }
                Err(e) => crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e.to_string())]),
            }
        }
    }
}

impl PdfCraftApp {
    /// Start exporting the active document with the dialog's settings.
    pub(crate) fn start_export(&mut self, kind: ExportKind) {
        // What's typed in a form field is part of the document (#166).
        if !self.commit_form_typing() {
            return;
        }
        let Some((_, id)) = self.active_ids() else { return };
        if !self.may_copy(id) {
            return;
        }
        let Some(doc) = self.session.get(id) else { return };
        if kind == ExportKind::OutlinedPdf {
            self.start_outline_export(id);
            return;
        }
        let src = doc.export_source();
        let stem = doc.name.trim_end_matches(".pdf").trim_end_matches(".PDF").to_string();
        let pages = self.export_draft.range.pages(src.pages);
        let dpi = self.export_draft.dpi;
        let format = self.export_draft.format;
        let min_side = self.export_draft.min_side;
        let eps = self.export_draft.eps;
        let status: ExportStatus = Arc::new(Mutex::new(Some((0, pages.len(), None))));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let start = move |app: &mut Self, dir: std::path::PathBuf, inline: bool| {
                let st = status.clone();
                let shown = dir.display().to_string();
                let lang = crate::i18n::current();
                let work = move || {
                    let sink = |name: &str, bytes: Vec<u8>| {
                        crate::editing::write_atomically(&dir.join(name).to_string_lossy(), &bytes).map_err(|e| format!("{name}: {e}"))
                    };
                    let msg = run(ExportTask { src, kind, eps, dpi, format, min_side, pages, stem, status: &st, lang }, sink);
                    if let Ok(mut s) = st.lock() {
                        let (done, total) = s.as_ref().map_or((0, 0), |(d, t, _)| (*d, *t));
                        let done_msg = crate::i18n::fmt(tl!("{msg} to {dir}"), &[("msg", &msg), ("dir", &shown)]);
                        *s = Some((done.max(total), total, Some(done_msg)));
                    }
                };
                if inline {
                    work(); // tests and automation: synchronous
                } else {
                    std::thread::Builder::new().name("pdfcraft-export".into()).spawn(work).ok();
                }
                app.export_status = Some(status);
            };
            match self.export_dir_override.clone() {
                Some(d) => start(self, d.into(), true),
                None => {
                    let dialog = rfd::AsyncFileDialog::new().set_title(tl!("Choose a folder for the exported files").to_string());
                    self.ask_one(crate::pickers::Ask::Folder(dialog), None, move |app, dir| start(app, dir, false));
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let msg = run(
                ExportTask { src, kind, eps, dpi, format, min_side, pages, stem, status: &status, lang: crate::i18n::current() },
                |name, bytes| crate::editing::download(name, &bytes),
            );
            if let Ok(mut s) = status.lock() {
                *s = Some((0, 0, Some(msg)));
            }
            self.export_status = Some(status);
        }
    }

    fn start_outline_export(&mut self, id: pdfcraft_engine::DocId) {
        let Some(doc) = self.session.get(id) else { return };
        let stem = doc.name.trim_end_matches(".pdf").trim_end_matches(".PDF");
        let filename = format!("{stem}-outlined.pdf");
        #[cfg(not(target_arch = "wasm32"))]
        {
            let write = move |app: &mut Self, path: std::path::PathBuf| {
                let path = path.to_string_lossy().into_owned();
                if app.session.get(id).and_then(|doc| doc.path.as_deref()).is_some_and(|source| {
                    crate::same_file(source, &path)
                        || std::fs::canonicalize(source).ok().zip(std::fs::canonicalize(&path).ok()).is_some_and(|(source, target)| source == target)
                }) {
                    app.notify(tl!("Choose a different file so the original PDF is kept."));
                    return;
                }
                let job = match app.session.prepare_outline_export(id) {
                    Ok(job) => job,
                    Err(e) => {
                        app.notify_fmt("Export stopped: {e}", &[("e", &e)]);
                        return;
                    }
                };
                let status: ExportStatus = Arc::new(Mutex::new(None));
                let worker_status = status.clone();
                let lang = crate::i18n::current();
                let work = move || {
                    crate::i18n::set_current(lang);
                    let result = job.run(|done, total| {
                        if let Ok(mut s) = worker_status.lock() {
                            *s = Some((done, total, None));
                        }
                    });
                    let msg = match result.and_then(|bytes| crate::editing::write_atomically(&path, &bytes).map_err(|e| e.to_string())) {
                        Ok(()) => crate::i18n::fmt(tl!("Exported to {path}"), &[("path", &path)]),
                        Err(e) => crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e)]),
                    };
                    if let Ok(mut s) = worker_status.lock() {
                        *s = Some((0, 0, Some(msg)));
                    }
                };
                if app.save_override.is_some() {
                    work();
                } else if let Err(e) = std::thread::Builder::new().name("pdfcraft-export".into()).spawn(work) {
                    app.notify_fmt("Export stopped: {e}", &[("e", &e.to_string())]);
                    return;
                }
                app.export_status = Some(status);
            };
            match self.save_override.clone() {
                Some(path) => write(self, path.into()),
                None => {
                    let dialog =
                        rfd::AsyncFileDialog::new().set_title(tl!("Export").to_string()).add_filter_any_case("PDF", &["pdf"]).set_file_name(filename);
                    let dialog = crate::editing::in_document_folder(dialog, doc.path.as_deref());
                    self.ask_one(crate::pickers::Ask::Save(dialog), None, write);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Err(e) =
            self.session.prepare_outline_export(id).and_then(|job| job.run(|_, _| {})).and_then(|bytes| crate::editing::download(&filename, &bytes))
        {
            self.notify_fmt("Export stopped: {e}", &[("e", &e)]);
        }
    }

    /// Show export progress, and the result once it is done.
    pub(crate) fn poll_export(&mut self) {
        let Some(st) = self.export_status.clone() else { return };
        let snapshot = st.lock().ok().and_then(|s| s.clone());
        match snapshot {
            Some((_, _, Some(msg))) => {
                self.export_status = None;
                self.notify(msg);
            }
            Some((done, total, None)) if total > 1 => {
                let m = crate::i18n::fmt(tl!("Exporting… {d} of {t}"), &[("d", &done.to_string()), ("t", &total.to_string())]);
                self.notify(m);
            }
            _ => {}
        }
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }
}
