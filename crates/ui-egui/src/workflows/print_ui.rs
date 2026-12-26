//! The Print dialog (Acrobat's File ▸ Print, execution plan M10.5): printer, copies, grayscale;
//! pages to print (all, current, range with labels, the selected pages; odd/even, reverse); page sizing & handling
//! (Size, Poster, Multiple, Booklet); orientation; comments & forms; and a live preview of the
//! sheets. Printing sends the print-ready PDF to the system spooler; "Save as PDF" writes it.

#[cfg(not(target_arch = "wasm32"))]
use crate::file_filter::AddFilterAnyCase as _;
use egui::{Color32, Pos2, Rect, Stroke, pos2, vec2};
use pdfcraft_engine::print::{self, Binding, BookletSubset, Content, Layout, Orientation, PageOrder, SizeMode, Subset, spool};

use crate::theme::{self, Tokens};
use crate::{PdfCraftApp, widgets};

mod body;
mod draft;
mod setups;

pub(crate) use body::body;
pub use draft::{CUSTOM_SCALE, ColourChoice, Handling, IMAGE_DPI, PrintDraft, Which};
pub use setups::PrinterSetup;
pub(crate) use setups::{from_json as setups_from_json, to_json as setups_to_json};

/// The preview pane, and the paper inside it (12 pt inset on each side).
const PREVIEW_W: f32 = 320.0;
const PREVIEW_H: f32 = 380.0;
const PREVIEW_INSET: f32 = 12.0;
pub(crate) const PREVIEW_BOX: (f32, f32) = (PREVIEW_W - 2.0 * PREVIEW_INSET, PREVIEW_H - 2.0 * PREVIEW_INSET);
use pdfcraft_engine::LABEL_CROP_PAGES;
/// Two-sided reads running at once. A driver Windows can't reach holds its read for about 48 s,
/// so picking printer after printer could otherwise start a thread for each; past this, the
/// printer picked is asked once a read finishes.
#[cfg(not(target_arch = "wasm32"))]
const TWO_SIDED_READS: usize = 4;

/// Lists the printers off the UI thread (the desktop app sets [`PdfCraftApp::printer_source`]):
/// CUPS' driverless discovery can wait on the network. Without a source the dialog reads them as
/// it opens, so tests stay deterministic.
pub type PrinterSource = std::sync::Arc<dyn Fn() -> Vec<spool::Printer> + Send + Sync>;

/// Where a printer's driver options come from: the spooler's (`spool::printer_options_in`, in the
/// UI language) unless a test stands in. Called off the GUI thread.
pub type OptionsSource = std::sync::Arc<dyn Fn(&str) -> Vec<spool::PrinterOption> + Send + Sync>;

/// Where a printer's configured default paper comes from: the spooler's DEVMODE / driver settings
/// unless a test stands in.
pub type DefaultPaperSource = std::sync::Arc<dyn Fn(&str) -> Option<(String, (f64, f64))> + Send + Sync>;

/// Where a printer's supported paper sizes come from: the spooler driver capabilities
/// unless a test stands in.
pub type PrinterPapersSource = std::sync::Arc<dyn Fn(&str) -> Vec<spool::Paper> + Send + Sync>;

/// Where a printer's unprintable margins per paper come from: the driver (a CUPS PPD's
/// `*ImageableArea`) unless a test stands in.
pub type PrinterMarginsSource = std::sync::Arc<dyn Fn(&str) -> Vec<spool::PaperMargins> + Send + Sync>;

/// What takes a print job in place of the system spooler: a test's stand-in, which gets the
/// print-ready PDF and the job and answers as the spooler would. Called off the GUI thread.
pub type Spooler = std::sync::Arc<dyn Fn(&[u8], &spool::Job) -> Result<String, String> + Send + Sync>;

/// The system spooler's printers, as the desktop app's [`PrinterSource`]: its queues only, with
/// no driver asked anything, so the list never waits on a printer (#2192).
pub fn system_printers() -> PrinterSource {
    std::sync::Arc::new(spool::printer_queues)
}

/// Reads whether one printer's driver takes two-sided settings, off the UI thread, for the
/// printer picked (the desktop app sets [`PdfCraftApp::two_sided_source`]). The printer list
/// leaves it unknown: reading a driver Windows can't reach takes it about 48 s, so the list
/// doesn't wait for every printer's (#2192).
pub type TwoSidedSource = std::sync::Arc<dyn Fn(&str) -> Option<bool> + Send + Sync>;

/// The system spooler's answer, as the desktop app's [`TwoSidedSource`].
pub fn system_two_sided() -> TwoSidedSource {
    std::sync::Arc::new(spool::two_sided)
}

/// Reads whether one printer prints in colour, off the UI thread, for the printer picked (the
/// desktop app sets [`PdfCraftApp::colour_source`]): the Print dialog's Color choice offers
/// colour only where the answer isn't `Some(false)`.
pub type ColourSource = std::sync::Arc<dyn Fn(&str) -> Option<bool> + Send + Sync>;

/// The system spooler's answer, as the desktop app's [`ColourSource`].
pub fn system_colour() -> ColourSource {
    std::sync::Arc::new(spool::colour)
}

#[cfg(not(target_arch = "wasm32"))]
type PaperInfo = (Vec<spool::Paper>, Option<spool::Paper>, Vec<spool::PaperMargins>);
#[cfg(not(target_arch = "wasm32"))]
type PendingPaperInfo = (String, std::sync::mpsc::Receiver<PaperInfo>);

/// The Print dialog's work in the background: the printer list being read, and the jobs being
/// spooled, oldest first.
#[derive(Default)]
pub(crate) struct PrintTasks {
    #[cfg(not(target_arch = "wasm32"))]
    printers: Option<std::sync::mpsc::Receiver<Vec<spool::Printer>>>,
    /// Two-sided support being read, by printer.
    #[cfg(not(target_arch = "wasm32"))]
    two_sided: Vec<(String, std::sync::mpsc::Receiver<Option<bool>>)>,
    /// Colour support being read, by printer.
    #[cfg(not(target_arch = "wasm32"))]
    colours: Vec<(String, std::sync::mpsc::Receiver<Option<bool>>)>,
    #[cfg(not(target_arch = "wasm32"))]
    jobs: print::jobs::PrintJobs,
    /// Jobs whose Cancel came too late, so the card stops offering it (`cancel_print`).
    #[cfg(not(target_arch = "wasm32"))]
    too_late: Vec<print::jobs::JobId>,
    /// The card a print job last put on the progress card (which other long jobs share): the
    /// card is the print job's only while it still shows exactly this.
    #[cfg(not(target_arch = "wasm32"))]
    card: Option<crate::widgets::ProgressNotice>,
    /// The job that card shows, so its Cancel reaches that job even if it ends meanwhile.
    #[cfg(not(target_arch = "wasm32"))]
    card_job: Option<print::jobs::JobId>,
    /// Print ▸ Save as PDF jobs: the print-ready PDF is built on the job's thread, like a print
    /// to a printer, and written where the user chose once it is done (`save_print_pdf`).
    #[cfg(not(target_arch = "wasm32"))]
    saves: Vec<PrintSave>,
    /// The window was asked to close while a Save as PDF was still being built: it closes once
    /// the last one is written or cancelled (`hold_quit_for_print_saves`).
    #[cfg(not(target_arch = "wasm32"))]
    quit_when_saved: bool,
    /// The driver options being read, per printer (`read_options_in_background`).
    #[cfg(not(target_arch = "wasm32"))]
    options: Vec<(String, std::sync::mpsc::Receiver<Vec<spool::PrinterOption>>)>,
    /// The papers and default paper being read in the background, per printer (`read_papers_in_background`).
    #[cfg(not(target_arch = "wasm32"))]
    papers: Vec<PendingPaperInfo>,
    /// Cached papers and default paper per printer so switching printers avoids re-querying.
    #[cfg(not(target_arch = "wasm32"))]
    papers_cache: std::collections::HashMap<String, PaperInfo>,
    /// The browser print being drawn, a sheet a frame (`web_print`).
    #[cfg(target_arch = "wasm32")]
    web_job: Option<crate::web_print::WebPrintJob>,
    /// What went wrong after the browser print page was handed over, with the print-ready PDF
    /// to download instead.
    #[cfg(target_arch = "wasm32")]
    web_failed: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    /// The last browser print's PDF and name, for that fallback.
    #[cfg(target_arch = "wasm32")]
    web_last: Option<(String, std::sync::Arc<Vec<u8>>)>,
}

/// A Save as PDF job: where its PDF goes, and the PDF once its job has built it.
#[cfg(not(target_arch = "wasm32"))]
struct PrintSave {
    id: print::jobs::JobId,
    path: std::path::PathBuf,
    built: std::sync::Arc<std::sync::Mutex<Option<Vec<u8>>>>,
    /// Cancel was accepted for this job: nothing is written, even if its build had already
    /// finished when the Cancel arrived.
    cancelled: bool,
}

/// The printers to offer when no [`PrinterSource`] is set: the spooler's, or in a browser its
/// print dialog.
fn listed_printers() -> Vec<spool::Printer> {
    #[cfg(target_arch = "wasm32")]
    {
        vec![spool::Printer { name: crate::web_print::BROWSER_PRINTER.to_string(), default: true, two_sided: None, description: String::new() }]
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        spool::printer_queues()
    }
}

/// The first list is still being read and the user hasn't chosen yet (#160): no printer is
/// selected only because none is known yet, so the dialog says it is looking rather than
/// offering Save as PDF, and its button waits. Printing then would have saved a PDF.
fn still_looking(d: &PrintDraft) -> bool {
    d.printers_loading && d.printer.is_none() && !d.printer_picked
}

/// A printer's name as the dialog shows it.
fn printer_label(name: &str) -> String {
    if name == crate::web_print::BROWSER_PRINTER { crate::web_print::browser_printer_label().to_string() } else { name.to_string() }
}

/// The printer the dialog preselects: the one printed to last while it is listed (#2001), else
/// the system default, else the first.
fn default_printer(d: &PrintDraft, printers: &[spool::Printer]) -> Option<String> {
    d.last_printer(printers).or_else(|| printers.iter().find(|p| p.default)).or(printers.first()).map(|p| p.name.clone())
}

/// Whether `printer` can still be chosen from `printers`: Save as PDF (`None`) always can.
fn offered(printer: Option<&str>, printers: &[spool::Printer]) -> bool {
    printer.is_none_or(|name| printers.iter().any(|p| p.name == name))
}

/// Asks for a frame when a worker thread ends, also when it panics: [`PdfCraftApp::poll_print`]
/// then sees the answer, or the disconnected channel of a worker that died, without waiting
/// for some other event to draw (#2108 review). Declared before the worker's sender, so the
/// sender is dropped first and the frame finds the channel closed.
#[cfg(not(target_arch = "wasm32"))]
struct WakeOnExit(Option<egui::Context>);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for WakeOnExit {
    fn drop(&mut self) {
        if let Some(ctx) = &self.0 {
            ctx.request_repaint();
        }
    }
}

impl PdfCraftApp {
    /// Open the Print dialog, preselecting the default printer and reading papers in the background.
    pub fn open_print(&mut self) {
        let Some((i, _)) = self.active_ids() else { return };
        let (printers, printers_loading) = match self.printer_source.clone() {
            // The list from the last time the dialog opened, until the fresh one arrives.
            #[cfg(not(target_arch = "wasm32"))]
            Some(source) => {
                self.list_printers_in_background(source);
                (self.print_draft.printers.clone(), true)
            }
            _ => (listed_printers(), false),
        };
        let current = self.views[i].current;
        let selected: Vec<usize> = self.views[i].selected.iter().copied().collect();
        let mut keep = std::mem::take(&mut self.print_draft);
        // Leaving Label gives back the paper it replaced (#3564), before the layout resets below.
        if keep.handling == Handling::Label {
            keep.set_handling(Handling::Size);
        }
        let default = default_printer(&keep, &printers);
        // The printer picked last time, Save as PDF included, while it is still listed (#3537).
        let picked = keep.printer_picked && offered(keep.printer.as_deref(), &printers);
        let printer = if picked { keep.printer.clone() } else { default };
        // A printer other than last time's brings back what it was last printed with (#2001);
        // the same one keeps this session's choices.
        let changed = printer != keep.printer;
        // Picked pages are what Print is for (Acrobat's "Selected pages"); without any, the whole
        // document.
        let which = if selected.is_empty() { Which::All } else { Which::Selected };
        // Copies, pages, the layout with its own options and orientation are this job's, and start
        // from the defaults each time the dialog opens: ISO 32000-2 Table 147 initialises them per
        // document when the print dialog opens (NumCopies, "typically 1"; PrintPageRange). The
        // choices that describe how this computer prints (two-sided, grayscale, collate, sizing,
        // Comments & forms, a booklet's binding) carry over, and are remembered across restarts
        // (#2001).
        let fresh = PrintDraft::default();
        self.print_draft = PrintDraft {
            copies: fresh.copies,
            range: fresh.range,
            subset: fresh.subset,
            reverse: fresh.reverse,
            handling: fresh.handling,
            per_sheet: fresh.per_sheet,
            custom_grid: fresh.custom_grid,
            cols: fresh.cols,
            rows: fresh.rows,
            order: fresh.order,
            border: fresh.border,
            auto_rotate: fresh.auto_rotate,
            booklet_subset: fresh.booklet_subset,
            poster_scale: fresh.poster_scale,
            overlap: fresh.overlap,
            cut_marks: fresh.cut_marks,
            label_flip: fresh.label_flip,
            orientation: fresh.orientation,
            crops: Vec::new(),
            crop_pages: None,
            printers,
            printers_loading,
            printer_picked: picked,
            units: self.units,
            printer: printer.clone(),
            current_page: current,
            sheet: 0,
            selected,
            which,
            area: None,
            custom_new: None,
            ..keep
        };
        if changed {
            self.print_draft.apply_setup();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = printer {
            self.read_papers_in_background(p);
        }
        self.dialog = Some(crate::Dialog::Print);
    }

    /// Label printing: find each printed page's printed area (a quick low-resolution render, as
    /// Fit Visible does) and which way its text runs. Only the pages being printed are read, at
    /// most [`LABEL_CROP_PAGES`] of them (the rest print whole); read again when they change.
    pub(crate) fn read_label_crops(&mut self, id: pdfcraft_engine::DocId) {
        let Some(doc) = self.session.get(id) else { return };
        let labels: Vec<String> = doc.info.pages.iter().map(|p| p.label.clone()).collect();
        let mut pages = self.print_draft.settings(doc.info.pages.len(), &labels).map(|s| s.pages).unwrap_or_default();
        pages.sort_unstable();
        pages.dedup();
        pages.truncate(LABEL_CROP_PAGES);
        if self.print_draft.crop_pages.as_ref() == Some(&pages) {
            return;
        }
        self.print_draft.crops = self.session.print_label_crops(id, &pages);
        self.print_draft.crop_pages = Some(pages);
    }

    /// Read the printer list in the background off the GUI thread; `poll_print` picks it up.
    #[cfg(not(target_arch = "wasm32"))]
    fn list_printers_in_background(&mut self, source: PrinterSource) {
        // A list already being read is as fresh as a new one would be.
        if self.print_tasks.printers.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = WakeOnExit(self.ctx.clone());
        std::thread::spawn(move || {
            let _wake = wake;
            let tx = tx;
            // The receiver may be gone (the app quit): nothing to report to then.
            let _ = tx.send(source());
        });
        self.print_tasks.printers = Some(rx);
    }

    /// Read `printer`'s driver options off the GUI thread (#1818); `poll_print` picks them up.
    /// A read already under way for the same printer is left to finish.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_options_in_background(&mut self, printer: String) {
        if self.print_tasks.options.iter().any(|(p, _)| *p == printer) {
            return;
        }
        let source: OptionsSource = self.options_source.clone().unwrap_or_else(|| {
            // The driver's own names in the UI language, as it is when Properties… is clicked.
            let lang = crate::i18n::current().code();
            std::sync::Arc::new(move |p: &str| spool::printer_options_in(p, lang))
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = WakeOnExit(self.ctx.clone());
        let name = printer.clone();
        let spawned = std::thread::Builder::new().name("printer options".into()).spawn(move || {
            let _wake = wake;
            let tx = tx;
            // The receiver may be gone (the app quit): nothing to report to then.
            let _ = tx.send(source(&name));
        });
        match spawned {
            Ok(_) => self.print_tasks.options.push((printer, rx)),
            // No thread to read them on: the printer offers nothing this time.
            Err(_) => self.receive_options(printer, Vec::new()),
        }
    }

    /// The options read for `printer` arrived, or the read died. A read that a later click
    /// superseded (another printer's is awaited) is dropped.
    #[cfg(not(target_arch = "wasm32"))]
    fn receive_options(&mut self, printer: String, options: Vec<spool::PrinterOption>) {
        let d = &mut self.print_draft;
        if d.driver_options_loading.as_deref() == Some(printer.as_str()) {
            d.driver_options_loading = None;
            d.driver_options = Some((printer, options));
        }
    }

    /// Read `printer`'s papers and default paper off the GUI thread (#5861); `poll_print` picks them up.
    /// A read already under way for the same printer is left to finish.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_papers_in_background(&mut self, printer: String) {
        if let Some((papers, default_paper, margins)) = self.print_tasks.papers_cache.get(&printer).cloned() {
            let d = &mut self.print_draft;
            if d.printer.as_deref() == Some(printer.as_str()) {
                d.printer_margins = Some((printer.clone(), margins));
                d.apply_printer_papers(papers);
                if !d.paper_overridden {
                    d.apply_default_paper(default_paper);
                }
            }
        }
        self.print_draft.papers_loading = Some(printer.clone());
        if self.print_tasks.papers.iter().any(|(p, _)| *p == printer) {
            return;
        }
        let papers_source = self.printer_papers_source.clone();
        let default_source = self.default_paper_source.clone();
        let margins_source = self.printer_margins_source.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = WakeOnExit(self.ctx.clone());
        let name = printer.clone();
        let spawned = std::thread::Builder::new().name("printer papers".into()).spawn(move || {
            let _wake = wake;
            let tx = tx;
            let (papers, def) = match (&papers_source, &default_source) {
                (None, None) => spool::printer_paper_info(&name),
                (papers_s, def_s) => {
                    let papers = match papers_s {
                        Some(s) => s(&name),
                        None => spool::printer_papers(&name),
                    };
                    let def = match def_s {
                        Some(s) => s(&name),
                        None => spool::printer_default_paper(&name),
                    };
                    (papers, def)
                }
            };
            // The driver's margins for each paper, read with the papers so picking another
            // paper asks the driver nothing. A test that stands in for the papers gets none
            // unless it stands in for the margins too.
            let margins = match (&margins_source, &papers_source, &default_source) {
                (Some(s), _, _) => s(&name),
                (None, None, None) => spool::printer_paper_margins(&name),
                _ => Vec::new(),
            };
            let _ = tx.send((papers, def, margins));
        });
        match spawned {
            Ok(_) => self.print_tasks.papers.push((printer, rx)),
            Err(_) => {
                let d = &mut self.print_draft;
                if d.papers_loading.as_deref() == Some(printer.as_str()) {
                    d.papers_loading = None;
                }
            }
        }
    }

    /// The papers and default paper read for `printer` arrived, or the read died.
    #[cfg(not(target_arch = "wasm32"))]
    fn receive_papers(&mut self, printer: String, (papers, default_paper, margins): PaperInfo) {
        if !papers.is_empty() || default_paper.is_some() || !margins.is_empty() {
            self.print_tasks.papers_cache.insert(printer.clone(), (papers.clone(), default_paper.clone(), margins.clone()));
        }
        let d = &mut self.print_draft;
        if d.papers_loading.as_deref() == Some(printer.as_str()) {
            d.papers_loading = None;
        }
        if d.printer.as_deref() == Some(printer.as_str()) {
            d.printer_margins = Some((printer.clone(), margins));
            if !papers.is_empty() {
                d.apply_printer_papers(papers);
            }
            if !d.paper_overridden && default_paper.is_some() {
                d.apply_default_paper(default_paper);
            }
        }
    }

    /// Pick up a printer list, driver options or a spooled job that finished (each frame).
    pub(crate) fn poll_print(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.poll_web_print();
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(printer) = self.print_draft.read_papers_for.take() {
                self.read_papers_in_background(printer);
            }
            let mut arrived_papers = Vec::new();
            self.print_tasks.papers.retain(|(printer, rx)| match rx.try_recv() {
                Ok(info) => {
                    arrived_papers.push((printer.clone(), info));
                    false
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    arrived_papers.push((printer.clone(), (Vec::new(), None, Vec::new())));
                    false
                }
            });
            for (printer, info) in arrived_papers {
                self.receive_papers(printer, info);
            }
            if let Some(printer) = self.print_draft.read_options_for.take() {
                self.read_options_in_background(printer);
            }
            let mut arrived = Vec::new();
            self.print_tasks.options.retain(|(printer, rx)| match rx.try_recv() {
                Ok(options) => {
                    arrived.push((printer.clone(), options));
                    false
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => true,
                // A read that died offers nothing; the panel says so rather than wait.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    arrived.push((printer.clone(), Vec::new()));
                    false
                }
            });
            for (printer, options) in arrived {
                self.receive_options(printer, options);
            }
            if let Some(rx) = &self.print_tasks.printers {
                let printers = match rx.try_recv() {
                    Ok(p) => Some(p),
                    Err(std::sync::mpsc::TryRecvError::Empty) => None,
                    // A source that died lists nothing new; the dialog keeps what it has.
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(self.print_draft.printers.clone()),
                };
                if let Some(printers) = printers {
                    self.print_tasks.printers = None;
                    let d = &mut self.print_draft;
                    // A picked printer that is no longer listed falls back to the default too.
                    let changed = if !d.printer_picked || !offered(d.printer.as_deref(), &printers) {
                        d.printer_picked = false;
                        let printer = default_printer(d, &printers);
                        let changed = printer != d.printer;
                        if changed {
                            d.printer = printer;
                            d.apply_setup();
                        }
                        changed
                    } else {
                        false
                    };
                    d.printers = printers;
                    d.printers_loading = false;
                    if changed {
                        d.reset_unoverridden_custom_paper();
                        d.apply_printer_papers(Vec::new());
                        if let Some(p) = d.printer.clone() {
                            self.read_papers_in_background(p);
                        }
                    }
                }
            }
            self.poll_two_sided();
            self.poll_colour();
            let finished = self.print_tasks.jobs.take_finished();
            self.print_tasks.too_late.retain(|id| finished.iter().all(|f| f.id != *id));
            self.show_print_progress();
            let mut saved_one = false;
            for job in finished {
                if let Some(at) = self.print_tasks.saves.iter().position(|s| s.id == job.id) {
                    let save = self.print_tasks.saves.remove(at);
                    self.finish_print_save(save, job.state);
                    saved_one = true;
                    continue;
                }
                let printer = job.printer;
                match job.state {
                    // The cancellation the user asked for, not a failure.
                    print::jobs::JobState::Cancelled => {
                        self.notify(crate::i18n::fmt(tl!("Print to {printer} cancelled. Nothing was sent."), &[("printer", &printer)]));
                    }
                    print::jobs::JobState::Submitted(answer) => self.report_print_job(&printer, Ok(answer)),
                    print::jobs::JobState::Failed(error) => self.report_print_job(&printer, Err(error)),
                    // A finished job is one of the three above.
                    print::jobs::JobState::Queued | print::jobs::JobState::Sending(_) => {}
                }
            }
            // A close held for the last Save as PDF goes ahead once it is written or cancelled.
            if saved_one && self.print_tasks.quit_when_saved && self.print_tasks.saves.is_empty() {
                self.print_tasks.quit_when_saved = false;
                if let Some(ctx) = self.ctx.clone() {
                    self.request_quit(&ctx);
                }
            }
        }
    }

    /// Whether a close or Quit waits for a Save as PDF still being built: the window stays, with
    /// the progress card and its Cancel, and closes once the last one is written or cancelled.
    pub(crate) fn hold_quit_for_print_saves(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if !self.print_tasks.saves.is_empty() {
            self.print_tasks.quit_when_saved = true;
            return true;
        }
        false
    }

    /// The oldest print job still running on the progress card: getting ready, then counting
    /// its sheets as they reach the spooler, while no other long job holds the card.
    #[cfg(not(target_arch = "wasm32"))]
    fn show_print_progress(&mut self) {
        let Some(job) = self.print_tasks.jobs.first_running() else {
            if self.print_card_shown() {
                self.progress_notice = None;
            }
            self.print_tasks.card = None;
            self.print_tasks.card_job = None;
            return;
        };
        if self.progress_notice.is_some() && !self.print_card_shown() {
            return;
        }
        use print::jobs::JobState;
        let printer = job.printer.as_str();
        let (label, fraction) = match job.state {
            JobState::Cancelled => (crate::i18n::fmt(tl!("Cancelling the print to {printer}…"), &[("printer", printer)]), 0.0),
            JobState::Queued => (crate::i18n::fmt(tl!("Getting the print to {printer} ready…"), &[("printer", printer)]), 0.0),
            JobState::Sending(Some((sent, sheets))) if sheets > 0 => {
                // The sheet on its way: one past those sent, until the last is.
                let sheet = sent.saturating_add(1).min(sheets).to_string();
                let label = crate::i18n::fmt(
                    tl!("Sending sheet {s} of {n} to {printer}…"),
                    &[("s", &sheet), ("n", &sheets.to_string()), ("printer", printer)],
                );
                (label, sent as f32 / sheets as f32)
            }
            _ => (crate::i18n::fmt(tl!("Sending to {printer}…"), &[("printer", printer)]), 0.0),
        };
        let cancellable = !matches!(job.state, JobState::Cancelled) && !self.print_tasks.too_late.contains(&job.id);
        let card = crate::widgets::ProgressNotice { label, fraction, cancellable };
        self.print_tasks.card = Some(card.clone());
        self.print_tasks.card_job = Some(job.id);
        self.progress_notice = Some(card);
        // The bar's sweep keeps moving between sheets.
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Whether the progress card shows a print job: the card a print job put there and no other
    /// long job has replaced since.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn print_card_shown(&self) -> bool {
        self.progress_notice.is_some() && self.progress_notice == self.print_tasks.card
    }

    /// Cancel on the progress card while it shows a print job: the job is not sent if it hasn't
    /// started reaching the spooler; one that has completes, and the user is told to cancel it
    /// from the printer's queue.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn cancel_print(&mut self) {
        if !self.print_card_shown() {
            return;
        }
        // The job the card shows, not whichever runs first now: it may have ended since.
        let Some(job) = self.print_tasks.card_job.and_then(|id| self.print_tasks.jobs.status(id)) else { return };
        if job.finished || matches!(job.state, print::jobs::JobState::Cancelled) || self.print_tasks.too_late.contains(&job.id) {
            return;
        }
        match self.print_tasks.jobs.cancel(job.id) {
            print::jobs::CancelOutcome::Cancelled => {
                // A save whose build ends just as the Cancel lands still writes nothing.
                if let Some(save) = self.print_tasks.saves.iter_mut().find(|s| s.id == job.id) {
                    save.cancelled = true;
                }
            }
            print::jobs::CancelOutcome::Unknown => {}
            print::jobs::CancelOutcome::TooLate => {
                self.print_tasks.too_late.push(job.id);
                self.notify(crate::i18n::fmt(
                    tl!("The job is already on its way to {printer}. Cancel it from the printer's queue."),
                    &[("printer", &job.printer)],
                ));
            }
        }
        self.show_print_progress();
    }

    /// Pick up two-sided answers that arrived, and ask for the picked printer's when the list
    /// doesn't say, nobody has asked yet and fewer than [`TWO_SIDED_READS`] reads are running.
    #[cfg(not(target_arch = "wasm32"))]
    fn poll_two_sided(&mut self) {
        let d = &mut self.print_draft;
        self.print_tasks.two_sided.retain(|(printer, rx)| match rx.try_recv() {
            Ok(two_sided) => {
                d.two_sided.insert(printer.clone(), two_sided);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                d.two_sided.insert(printer.clone(), None);
                false
            }
        });
        if self.dialog != Some(crate::Dialog::Print) {
            return;
        }
        let Some(source) = self.two_sided_source.clone() else { return };
        let Some(printer) = d.printers.iter().find(|p| d.printer.as_ref() == Some(&p.name)) else { return };
        if printer.two_sided.is_some()
            || d.two_sided.contains_key(&printer.name)
            || self.print_tasks.two_sided.iter().any(|(n, _)| *n == printer.name)
            || self.print_tasks.two_sided.len() >= TWO_SIDED_READS
        {
            return;
        }
        let name = printer.name.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = self.ctx.clone();
        let asked = name.clone();
        std::thread::spawn(move || {
            // The receiver may be gone (the app quit): nothing to report to then.
            let _ = tx.send(source(&asked));
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
        self.print_tasks.two_sided.push((name, rx));
    }

    /// Pick up colour answers that arrived, and ask for the picked printer's when nobody has yet
    /// and fewer than [`TWO_SIDED_READS`] reads are running, as [`Self::poll_two_sided`] does.
    #[cfg(not(target_arch = "wasm32"))]
    fn poll_colour(&mut self) {
        let d = &mut self.print_draft;
        self.print_tasks.colours.retain(|(printer, rx)| match rx.try_recv() {
            Ok(colour) => {
                d.colours.insert(printer.clone(), colour);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                d.colours.insert(printer.clone(), None);
                false
            }
        });
        if self.dialog != Some(crate::Dialog::Print) {
            return;
        }
        let Some(source) = self.colour_source.clone() else { return };
        let Some(name) = d.printer.clone().filter(|p| d.printers.iter().any(|listed| listed.name == *p)) else { return };
        if d.colours.contains_key(&name)
            || self.print_tasks.colours.iter().any(|(n, _)| *n == name)
            || self.print_tasks.colours.len() >= TWO_SIDED_READS
        {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = self.ctx.clone();
        let asked = name.clone();
        std::thread::spawn(move || {
            // The receiver may be gone (the app quit): nothing to report to then.
            let _ = tx.send(source(&asked));
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
        self.print_tasks.colours.push((name, rx));
    }

    /// Report the outcome of a finished print job to the user.
    fn report_print_job(&mut self, printer: &str, result: Result<String, String>) {
        match result {
            Ok(msg) if msg.is_empty() => self.notify(crate::i18n::fmt(tl!("Sent to {printer}"), &[("printer", printer)])),
            Ok(msg) => self.notify(crate::i18n::fmt(tl!("Sent to {printer}: {msg}"), &[("printer", printer), ("msg", &msg)])),
            Err(e) => self.notify_command_failed("print.dialog", e),
        }
    }

    /// Print (or save) with the dialog's settings. Returns `true` on success. Save as PDF without
    /// a preset path returns `true` once the save picker is showing; the file is written on a
    /// later frame, when the user has chosen where.
    pub fn print_now(&mut self) -> bool {
        if still_looking(&self.print_draft) || self.print_draft.papers_loading() {
            return false;
        }
        // What's typed in a form field is part of what's printed (#166).
        if !self.commit_form_typing() {
            return false;
        }
        let Some((_, id)) = self.active_ids() else { return false };
        let Some(doc) = self.session.get(id) else { return false };
        let labels: Vec<String> = doc.info.pages.iter().map(|p| p.label.clone()).collect();
        let settings = match self.print_draft.settings(doc.info.pages.len(), &labels) {
            Ok(s) => s,
            Err(e) => {
                self.notify_tr(&e);
                return false;
            }
        };
        let name = doc.name.clone();
        let sizes: Vec<(f64, f64)> = doc.info.pages.iter().map(|p| (f64::from(p.width), f64::from(p.height))).collect();
        // What the print reads is taken now; the print-ready PDF is built from it later, on the
        // print job's own thread when it goes to a printer.
        let source = match self.session.print_source(id, &settings) {
            Ok(s) => s,
            Err(e) => {
                self.notify_command_failed("print.dialog", e);
                return false;
            }
        };
        let to_printer = self.print_draft.printer.is_some();
        let sent = match self.print_draft.printer.clone() {
            #[cfg(target_arch = "wasm32")]
            Some(printer) if printer == crate::web_print::BROWSER_PRINTER => match (source.build(), print::layout(&sizes, &settings)) {
                (Ok(bytes), Ok(sheets)) => self.print_in_browser(name, bytes, sheets.iter().map(|s| s.size).collect()),
                (Err(e), _) => {
                    self.notify_command_failed("print.dialog", e);
                    false
                }
                (_, Err(e)) => {
                    self.notify_command_failed("print.dialog", e);
                    false
                }
            },
            Some(printer) => {
                let mut job = self.print_draft.job(&name);
                // CUPS is told which way the sheets run (#2713), unless a driver choice already
                // says; Windows' print ticket already is.
                if let Ok(sheets) = print::layout(&sizes, &settings) {
                    print::add_cups_orientation(&mut job.options, &sheets);
                }
                self.send_to_printer(printer, source, job)
            }
            #[cfg(target_arch = "wasm32")]
            None => match source.build() {
                Ok(bytes) => self.save_print_pdf(&name, bytes),
                Err(e) => {
                    self.notify_command_failed("print.dialog", e);
                    false
                }
            },
            #[cfg(not(target_arch = "wasm32"))]
            None => self.save_print_pdf(&name, source),
        };
        // What this printer printed with is what it starts with next time (#2001).
        if sent && to_printer {
            self.print_draft.remember_setup();
        }
        sent
    }

    /// Build and spool a job off the UI thread: the print-ready PDF is built from `source` there
    /// (pages printed as images are drawn one by one, which can take minutes for a long
    /// document), and on Windows every sheet is then rendered at the printer's resolution. The
    /// dialog closes at once, the progress card says the print is getting ready and then counts
    /// the sheets as they reach the spooler, and the spooler's answer arrives as a notice. Cancel
    /// stops it until it starts reaching the spooler.
    #[cfg(not(target_arch = "wasm32"))]
    fn send_to_printer(&mut self, printer: String, source: pdfcraft_engine::PrintSource, mut job: spool::Job) -> bool {
        let ctx = self.ctx.clone();
        let spooler = self.spooler.clone();
        let title = job.title.clone();
        let work: print::jobs::JobWork = Box::new(move |progress, cancel| {
            // Cancelled while it is being built: the build stops at the next page, and nothing
            // goes to the printer.
            let bytes = source.build_unless(&|| cancel.is_cancelled()).map_err(|e| e.to_string())?;
            if cancel.is_cancelled() {
                return Err(BUILD_CANCELLED.into());
            }
            // On Windows grayscale makes the pages grey (#5806) and large pictures become tiles
            // (#5131): work on the whole file, kept off the UI thread with the rest.
            // A GDI (v3) driver gets transparent sheets flattened (#6155, #5838, #5940); XPS (v4)
            // drivers print them as they are.
            let flatten = job.printer.as_deref().is_some_and(spool::gdi_driver);
            let bytes = pdfcraft_engine::spooler::spooler_copy(bytes, &mut job, flatten);
            match &spooler {
                // It can't look at `cancel`, so the last moment to cancel is before it begins.
                Some(submit) => cancel.start_sending().map_err(|e| e.to_string()).and_then(|()| submit(&bytes, &job)),
                None => spool::submit_cancellable(&bytes, &job, progress, cancel).map_err(|e| e.to_string()),
            }
        });
        self.print_tasks.jobs.start(&printer, &title, work, move || {
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        });
        self.show_print_progress();
        true
    }

    /// A browser has no spooler: `submit` answers at once.
    #[cfg(target_arch = "wasm32")]
    fn send_to_printer(&mut self, printer: String, source: pdfcraft_engine::PrintSource, job: spool::Job) -> bool {
        let result = source.build().map_err(|e| e.to_string()).and_then(|bytes| spool::submit(&bytes, &job).map_err(|e| e.to_string()));
        let ok = result.is_ok();
        self.report_print_job(&printer, result);
        ok
    }

    /// Print through the browser's print dialog: start drawing `sheets` (the pages of the
    /// print-ready `bytes`), a sheet a frame in [`PdfCraftApp::poll_print`]. A print still being
    /// prepared is replaced. The dialog closes at once.
    #[cfg(target_arch = "wasm32")]
    fn print_in_browser(&mut self, name: String, bytes: Vec<u8>, sheets: Vec<(f64, f64)>) -> bool {
        match crate::web_print::WebPrintJob::new(bytes, sheets, name) {
            Ok(job) => {
                let n = job.total().to_string();
                self.print_tasks.web_job = Some(job);
                self.notify_fmt("Preparing {n} sheets for printing…", &[("n", &n)]);
                if let Some(ctx) = &self.ctx {
                    ctx.request_repaint();
                }
                true
            }
            Err(e) => {
                self.notify_command_failed("print.dialog", e);
                false
            }
        }
    }

    /// Draw the next sheet of the browser print, and hand the finished page to the browser.
    #[cfg(target_arch = "wasm32")]
    fn poll_web_print(&mut self) {
        let failed: Vec<String> = self.print_tasks.web_failed.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
        if let Some(e) = failed.into_iter().next() {
            self.web_print_failed(&e);
        }
        let Some(job) = self.print_tasks.web_job.as_mut() else { return };
        if !job.finished() {
            if let Err(e) = job.step(&mut crate::web_print::blob_url) {
                self.print_tasks.web_job = None;
                self.notify_command_failed("print.dialog", e);
                return;
            }
            let (done, total) = (job.done().to_string(), job.total().to_string());
            self.notify_fmt("Preparing sheet {done} of {total} for printing…", &[("done", &done), ("total", &total)]);
            if let Some(ctx) = &self.ctx {
                ctx.request_repaint();
            }
            return;
        }
        let Some(mut job) = self.print_tasks.web_job.take() else { return };
        let html = job.html();
        let urls = job.take_urls();
        self.print_tasks.web_last = Some((job.name.clone(), job.pdf.clone()));
        match crate::web_print::print_in_iframe(&html, urls, self.print_tasks.web_failed.clone(), self.ctx.clone()) {
            Ok(()) => self.notify_tr("Opening the browser's print dialog…"),
            Err(e) => self.web_print_failed(&e),
        }
    }

    /// The browser wouldn't print (a sandboxed frame, a picture it couldn't decode): offer the
    /// print-ready PDF as a download instead, so the work isn't lost.
    #[cfg(target_arch = "wasm32")]
    fn web_print_failed(&mut self, error: &str) {
        let Some((name, pdf)) = self.print_tasks.web_last.take() else {
            self.notify_command_failed("print.dialog", error);
            return;
        };
        let stem = name.trim_end_matches(".pdf").trim_end_matches(".PDF");
        let file = format!("{stem} (print).pdf");
        match crate::editing::download(&file, &pdf) {
            Ok(()) => self.notify_fmt("Couldn't print from the browser ({e}); downloaded {name} to print instead", &[("e", error), ("name", &file)]),
            Err(_) => self.notify_command_failed("print.dialog", error),
        }
    }

    /// Print ▸ Save as PDF on the desktop: to `save_override` (tests and automation), or ask where
    /// first. The print-ready PDF is then built on a job of its own, as a print to a printer is,
    /// so a long document doesn't hold the window: the progress card says it is getting ready,
    /// Cancel stops the build, and the file is written once it is done. Returns `true` once the
    /// job has started, or once the save picker is showing.
    #[cfg(not(target_arch = "wasm32"))]
    fn save_print_pdf(&mut self, name: &str, source: pdfcraft_engine::PrintSource) -> bool {
        // Black and white saves the pages grey, as the preview shows them.
        let grey = self.print_draft.grayscale;
        match self.save_override.clone() {
            Some(p) => self.start_print_save(p.into(), source, grey),
            None => {
                let stem = name.trim_end_matches(".pdf").trim_end_matches(".PDF");
                let dialog = rfd::AsyncFileDialog::new().add_filter_any_case("PDF", &["pdf"]).set_file_name(format!("{stem} (print).pdf"));
                self.ask_one(crate::pickers::Ask::Save(dialog), None, move |app, path| {
                    app.start_print_save(path, source, grey);
                })
            }
        }
    }

    /// Build `source` into `path` on a print job of its own (inline in tests that ask for it),
    /// with every page made grey when `grey` (Black and white).
    #[cfg(not(target_arch = "wasm32"))]
    fn start_print_save(&mut self, path: std::path::PathBuf, source: pdfcraft_engine::PrintSource, grey: bool) -> bool {
        // A folder that isn't there can't take the file: said now, so the dialog stays open with
        // its settings, rather than after a build that can't be kept.
        if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty())
            && let Err(e) = std::fs::metadata(folder)
        {
            self.notify_fmt("Could not save: {e}", &[("e", &e.to_string())]);
            return false;
        }
        if self.run_inline {
            return match source.build().map_err(|e| e.to_string()).and_then(|bytes| greyed_for_save(bytes, grey)) {
                Ok(bytes) => self.write_print_pdf(&path, &bytes),
                Err(e) => {
                    self.notify_command_failed("print.dialog", e);
                    false
                }
            };
        }
        let built = std::sync::Arc::new(std::sync::Mutex::new(None));
        let slot = std::sync::Arc::clone(&built);
        let work: print::jobs::JobWork = Box::new(move |_, cancel| {
            let bytes = source.build_unless(&|| cancel.is_cancelled()).map_err(|e| e.to_string())?;
            if cancel.is_cancelled() {
                return Err(BUILD_CANCELLED.into());
            }
            let bytes = greyed_for_save(bytes, grey)?;
            *slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(bytes);
            Ok(String::new())
        });
        let ctx = self.ctx.clone();
        let title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let id = self.print_tasks.jobs.start(tl!("Save as PDF"), &title, work, move || {
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        });
        self.print_tasks.saves.push(PrintSave { id, path, built, cancelled: false });
        self.show_print_progress();
        true
    }

    /// Write a built print-ready PDF and say where, or why not.
    #[cfg(not(target_arch = "wasm32"))]
    fn write_print_pdf(&mut self, path: &std::path::Path, bytes: &[u8]) -> bool {
        match crate::editing::write_atomically(&path.to_string_lossy(), bytes) {
            Ok(()) => {
                self.notify_fmt("Saved the print-ready PDF to {path}", &[("path", &path.display().to_string())]);
                true
            }
            Err(e) => {
                self.notify_fmt("Could not save: {e}", &[("e", &e.to_string())]);
                false
            }
        }
    }

    /// A finished Save as PDF job: write its PDF, or say why there is none.
    #[cfg(not(target_arch = "wasm32"))]
    fn finish_print_save(&mut self, save: PrintSave, state: print::jobs::JobState) {
        use print::jobs::JobState;
        let state = if save.cancelled { JobState::Cancelled } else { state };
        match state {
            JobState::Submitted(_) => match save.built.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
                Some(bytes) => {
                    self.write_print_pdf(&save.path, &bytes);
                }
                None => self.notify_command_failed("print.dialog", "the print job stopped unexpectedly"),
            },
            JobState::Cancelled => {
                self.notify(crate::i18n::fmt(tl!("Print to {printer} cancelled. Nothing was sent."), &[("printer", tl!("Save as PDF"))]));
            }
            JobState::Failed(error) => self.notify_command_failed("print.dialog", error),
            JobState::Queued | JobState::Sending(_) => {}
        }
    }

    /// Print ▸ Save as PDF in a browser: download it, as Save does (#170). There is no folder to
    /// choose and no file system to write to, so `save_override` doesn't apply.
    #[cfg(target_arch = "wasm32")]
    fn save_print_pdf(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        let stem = name.trim_end_matches(".pdf").trim_end_matches(".PDF");
        let file = format!("{stem} (print).pdf");
        match crate::editing::download(&file, &bytes) {
            Ok(()) => {
                self.notify_fmt("Downloaded {name}", &[("name", &file)]);
                true
            }
            Err(e) => {
                self.notify_fmt("Couldn't download {name}: {e}", &[("name", &file), ("e", &e)]);
                false
            }
        }
    }
}

/// A print-ready PDF as Save as PDF writes it: every page grey for Black and white
/// (`pdfcraft_engine::spooler::all_grey`: colours converted, and a page with colour Convert
/// colours can't reach drawn as a grey picture), or as it is. When no grey copy can be made,
/// nothing is saved, rather than a colour file under a black-and-white choice.
#[cfg(not(target_arch = "wasm32"))]
fn greyed_for_save(bytes: Vec<u8>, grey: bool) -> Result<Vec<u8>, String> {
    if !grey {
        return Ok(bytes);
    }
    pdfcraft_engine::spooler::all_grey(std::sync::Arc::new(bytes))
        .map(|(grey, _)| grey)
        .ok_or_else(|| "the pages couldn't be made grey for Black and white; nothing was saved".to_string())
}

/// A job cancelled while its print-ready PDF was being built. The job reads as cancelled, so
/// this is never shown.
#[cfg(not(target_arch = "wasm32"))]
const BUILD_CANCELLED: &str = "the print job was cancelled before anything was sent to the printer";

/// The Print dialog's width: room for the settings beside the preview, or the window's width
/// less the card's padding and a margin on a window too narrow for that, where the preview goes
/// under the settings (`body`).
pub(crate) fn dialog_width(ctx: &egui::Context) -> f32 {
    820.0_f32.min(crate::widgets::dialog_room(ctx).0).max(PREVIEW_W)
}

/// The longest side, in pixels, of one page's print-preview raster (also kept within the GPU's
/// `max_texture_side`): an Actual-size print of a large page would otherwise ask for a raster
/// bigger than a texture can be.
pub(crate) const PREVIEW_MAX_SIDE: f32 = 4096.0;
/// The most bytes of print-preview rasters kept at once. The current sheet comes first, then the
/// next and the previous one; a neighbour that doesn't fit isn't rendered ahead.
pub(crate) const PREVIEW_BYTES: f64 = 128.0 * 1024.0 * 1024.0;

/// Pages on the current sheet and its neighbours, each with the device pixels per point that
/// fill the preview pane (so the picture is not a stretched thumbnail), nearest sheet first and
/// within [`PREVIEW_MAX_SIDE`] (and `max_side`, the GPU's texture limit) and [`PREVIEW_BYTES`].
pub(crate) fn preview_rasters(d: &PrintDraft, sizes: &[(f64, f64)], labels: &[String], ppp: f32, max_side: f32) -> Vec<(usize, f32)> {
    let Ok(settings) = d.settings(sizes.len(), labels) else { return Vec::new() };
    let Ok(sheets) = print::layout(sizes, &settings) else { return Vec::new() };
    if sheets.is_empty() {
        return Vec::new();
    }
    let ppp = if ppp.is_finite() { ppp.max(1.0) } else { 1.0 };
    let side = if max_side.is_finite() && max_side >= 1.0 { max_side.min(PREVIEW_MAX_SIDE) } else { PREVIEW_MAX_SIDE };
    let i = d.sheet.min(sheets.len() - 1);
    // Nearest first: the sheet on screen, then the next one, then the previous one.
    let order = [Some(i), i.checked_add(1).filter(|n| *n < sheets.len()), i.checked_sub(1)];
    let mut out: Vec<(usize, f32, f64)> = Vec::new();
    let mut bytes = 0.0f64;
    for sheet in order.into_iter().flatten().filter_map(|s| sheets.get(s)) {
        let (sw, sh) = (sheet.size.0 as f32, sheet.size.1 as f32);
        if !(sw.is_finite() && sh.is_finite()) || sw < 1.0 || sh < 1.0 {
            continue;
        }
        let k = (PREVIEW_BOX.0 / sw).min(PREVIEW_BOX.1 / sh);
        for pl in &sheet.placed {
            let [a, b, _, _, _, _] = pl.matrix.0;
            let placed = (a.hypot(b) as f32) * k * ppp;
            let Some(&(pw, ph)) = sizes.get(pl.page) else { continue };
            let long_pt = pw.max(ph) as f32;
            if !placed.is_finite() || placed < 0.05 || !long_pt.is_finite() || long_pt < 1.0 {
                continue;
            }
            let scale = placed.min(64.0).min(side / long_pt);
            let cost = (pw * f64::from(scale)).ceil() * (ph * f64::from(scale)).ceil() * 4.0;
            if let Some(slot) = out.iter_mut().find(|(page, _, _)| *page == pl.page) {
                if scale > slot.1 && bytes - slot.2 + cost <= PREVIEW_BYTES {
                    bytes += cost - slot.2;
                    (slot.1, slot.2) = (scale, cost);
                }
            } else if out.len() < 48 && (out.is_empty() || bytes + cost <= PREVIEW_BYTES) {
                bytes += cost;
                out.push((pl.page, scale, cost));
            }
        }
    }
    out.into_iter().map(|(page, scale, _)| (page, scale)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_page_preview_uses_positions_and_selection_guards() {
        for labels in [["i", "ii", "iii", "1", "2"], ["1", "1", "1", "1", "1"], ["1", "2", "3", "4", "5"]] {
            let labels: Vec<String> = labels.into_iter().map(str::to_owned).collect();
            for current_page in 0..5 {
                let draft = PrintDraft { which: Which::Current, current_page, ..Default::default() };
                let rasters = preview_rasters(&draft, &[(200.0, 300.0); 5], &labels, 1.0, 8192.0);
                assert_eq!(rasters.iter().map(|(page, _)| *page).collect::<Vec<_>>(), vec![current_page]);
            }
        }
        let labels: Vec<String> = ["i", "ii", "iii", "1", "2"].into_iter().map(str::to_owned).collect();
        let mut draft = PrintDraft { which: Which::Selected, selected: vec![0, 3], ..Default::default() };
        assert_eq!(draft.settings(5, &labels).unwrap().pages, vec![0, 3]);
        draft.which = Which::All;
        assert_eq!(draft.settings(5, &labels).unwrap().pages, vec![0, 1, 2, 3, 4]);
        draft.which = Which::Current;
        draft.reverse = true;
        draft.subset = Subset::Odd;
        assert_eq!(draft.settings(5, &labels).unwrap().pages, vec![0]);
        draft.subset = Subset::Even;
        assert!(draft.settings(5, &labels).is_err());
        draft.subset = Subset::All;
        for (count, current) in [(0, 0), (5, 5), (5, usize::MAX)] {
            draft.current_page = current;
            assert!(draft.settings(count, &labels).is_err());
        }
    }

    /// #5806: with Print as image, grayscale makes the pictures grey, so the job doesn't ask the
    /// driver for it as well; a driver that keeps no grayscale setting then still prints.
    #[test]
    fn grey_pictures_dont_ask_the_driver_for_grayscale() {
        let vector = PrintDraft { grayscale: true, ..PrintDraft::default() };
        assert!(vector.job("a.pdf").grayscale, "vector pages: the driver makes them grey");
        let pictures = PrintDraft { grayscale: true, as_image: true, ..PrintDraft::default() };
        assert!(!pictures.job("a.pdf").grayscale, "grey pictures: nothing for the driver to do");
        assert!(pictures.settings(1, &[]).unwrap().raster.is_some_and(|r| r.grayscale), "grey pictures: the pages are rendered grey");
        assert!(!PrintDraft::default().job("a.pdf").grayscale);
    }

    #[test]
    fn composed_sheets_keep_exact_scaling_and_the_dialogs_duplex_choice() {
        let draft = PrintDraft { duplex: Some(spool::Duplex::LongEdge), ..PrintDraft::default() };
        let job = draft.job("report.pdf");
        assert_eq!(job.scaling, spool::Scaling::Exact);
        assert_eq!(job.duplex, Some(spool::Duplex::LongEdge));
        let off = PrintDraft { duplex: Some(spool::Duplex::Off), ..PrintDraft::default() };
        assert_eq!(off.job("report.pdf").duplex, Some(spool::Duplex::Off));
    }

    /// Untouched, Two-sided sends nothing, so the duplex set in the printer's Properties applies
    /// (#2422); cut and stack still asks for single-sided sheets.
    #[test]
    fn two_sided_follows_the_printer_until_chosen() {
        assert_eq!(PrintDraft::default().duplex, None);
        assert_eq!(PrintDraft::default().job("report.pdf").duplex, None);
        let mut cut = PrintDraft { handling: Handling::Multiple, order: PageOrder::CutStack, ..PrintDraft::default() };
        assert_eq!(cut.job("report.pdf").duplex, Some(spool::Duplex::Off));
        assert!(cut.settings(4, &[]).is_ok(), "the printer's default doesn't block cut and stack");
        cut.duplex = Some(spool::Duplex::ShortEdge);
        assert!(cut.settings(4, &[]).is_err());
    }

    /// #3208: long or short edge goes to a printer whose driver doesn't take two-sided settings
    /// as no duplex setting at all, so the driver keeps its own instead of refusing the job; Off
    /// still reaches it, a printer that can or whose support is unknown still gets the choice,
    /// and a stale long-edge choice doesn't block cut and stack. The printers are listed as the
    /// dialog lists them (#3554), drivers unasked, with each answer in `two_sided`.
    #[test]
    fn duplex_is_not_sent_to_a_printer_without_two_sided() {
        let draft = |name: &str, duplex| PrintDraft {
            printers: ["Office", "Duplexer", "Network"]
                .map(|n| spool::Printer { name: n.into(), default: n == "Office", two_sided: None, description: String::new() })
                .to_vec(),
            two_sided: [("Office".to_string(), Some(false)), ("Duplexer".to_string(), Some(true))].into_iter().collect(),
            printer: Some(name.into()),
            duplex,
            ..PrintDraft::default()
        };
        for duplex in [spool::Duplex::LongEdge, spool::Duplex::ShortEdge] {
            assert_eq!(draft("Office", Some(duplex)).job("report.pdf").duplex, None, "{duplex:?} to a printer without two-sided");
            assert_eq!(draft("Duplexer", Some(duplex)).job("report.pdf").duplex, Some(duplex));
            assert_eq!(draft("Network", Some(duplex)).job("report.pdf").duplex, Some(duplex), "unknown support keeps the choice");
        }
        assert_eq!(draft("Office", Some(spool::Duplex::Off)).job("report.pdf").duplex, Some(spool::Duplex::Off), "Off still reaches it");
        assert_eq!(draft("Office", None).job("report.pdf").duplex, None);
        // A long-edge choice left from another printer doesn't block cut and stack on this one.
        let mut cut = draft("Office", Some(spool::Duplex::LongEdge));
        (cut.handling, cut.order) = (Handling::Multiple, PageOrder::CutStack);
        assert!(cut.settings(4, &[]).is_ok());
        assert_eq!(cut.job("report.pdf").duplex, Some(spool::Duplex::Off));
        cut.printer = Some("Duplexer".into());
        assert!(cut.settings(4, &[]).is_err(), "still refused where it would print two-sided");
    }

    /// #5772: a booklet's both sides ask the printer for the short edge, unless its driver doesn't
    /// take two-sided settings: it would refuse the job, so its own setting (manual two-sided, say)
    /// prints it. One side on its own stays one-sided.
    #[test]
    fn a_booklet_leaves_two_sided_to_a_driver_that_keeps_its_own() {
        // Listed as the dialog lists them (#3554), drivers unasked; the answers for the printers
        // picked arrive in `two_sided`, and the network printer's never came.
        let printer = |name: &str| spool::Printer { name: name.into(), default: false, two_sided: None, description: String::new() };
        let mut d = PrintDraft {
            printers: vec![printer("Epson"), printer("Laser"), printer("Network")],
            two_sided: [("Epson".to_string(), Some(false)), ("Laser".to_string(), Some(true))].into_iter().collect(),
            handling: Handling::Booklet,
            ..PrintDraft::default()
        };
        for (name, both) in [("Epson", None), ("Laser", Some(spool::Duplex::ShortEdge)), ("Network", Some(spool::Duplex::ShortEdge))] {
            d.printer = Some(name.into());
            d.booklet_subset = BookletSubset::BothSides;
            assert_eq!(d.job("a.pdf").duplex, both, "{name}");
            d.booklet_subset = BookletSubset::FrontOnly;
            assert_eq!(d.job("a.pdf").duplex, Some(spool::Duplex::Off), "{name}");
        }
        // Save as PDF has no driver: as before.
        d.printer = None;
        d.booklet_subset = BookletSubset::BothSides;
        assert_eq!(d.job("a.pdf").duplex, Some(spool::Duplex::ShortEdge));
    }

    /// A print job's work for the tests below: it waits for each `go` before its next step, and
    /// says on `ran` when it has taken the step. Steps: report `sheets`, then end with `answer`.
    #[cfg(not(target_arch = "wasm32"))]
    fn stepped(
        sheets: Vec<(usize, usize)>,
        answer: Result<String, String>,
    ) -> (print::jobs::JobWork, std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>) {
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let (ran, heard) = std::sync::mpsc::channel::<()>();
        let work: print::jobs::JobWork = Box::new(move |progress, cancel| {
            for (sent, of) in sheets {
                let _ = wait.recv();
                progress(sent, of);
                let _ = ran.send(());
            }
            let _ = wait.recv();
            // As the spooler does: a job cancelled before it is sent is never sent.
            if cancel.is_cancelled() { Err("the print job was cancelled before anything was sent to the printer".into()) } else { answer }
        });
        (work, go, heard)
    }

    #[cfg(not(target_arch = "wasm32"))]
    const STEP: std::time::Duration = std::time::Duration::from_secs(10);

    /// A job being spooled holds the progress card: getting ready first, then counting its
    /// sheets as the spooler reports them; the card goes when the job ends and its answer
    /// arrives as a notice. A card another long job is showing is left alone.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_progress_card_counts_the_sheets_of_a_print_job() {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let (work, go, ran) = stepped(vec![(0, 3), (1, 3)], Ok(String::new()));
        let id = app.print_tasks.jobs.start("Office", "a.pdf", work, || {});
        app.poll_print();
        assert_eq!(app.progress_notice.as_ref().map(|p| p.label.as_str()), Some("Getting the print to Office ready…"));

        for _ in 0..2 {
            go.send(()).unwrap();
            ran.recv_timeout(STEP).unwrap();
        }
        app.poll_print();
        let shown = app.progress_notice.clone().unwrap();
        assert_eq!(shown.label, "Sending sheet 2 of 3 to Office…");
        assert!((shown.fraction - 1.0 / 3.0).abs() < 1e-4 && shown.cancellable, "{shown:?}");

        go.send(()).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert!(app.progress_notice.is_none() && app.print_tasks.jobs.list().is_empty());
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Sent to Office"));

        // Another job's card stays; a worker that dies is reported, not left spinning.
        let other = crate::widgets::ProgressNotice { label: "Optimizing…".into(), fraction: 0.5, cancellable: true };
        app.progress_notice = Some(other.clone());
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let id = app.print_tasks.jobs.start(
            "Office",
            "a.pdf",
            Box::new(move |progress, _| {
                progress(1, 2);
                let _ = wait.recv();
                panic!("the worker dies")
            }),
            || {},
        );
        app.poll_print();
        assert_eq!(app.progress_notice, Some(other));
        go.send(()).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert!(app.print_tasks.jobs.list().is_empty() && app.progress_notice.is_some());
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("“Print” didn't work: the print job stopped unexpectedly"));
    }

    /// A printer's driver that never answers (a networked printer asleep, a hung driver) doesn't
    /// hold the progress card for good: past the limit the job is stopped, nothing is sent, and
    /// the notice says what happened and what to check.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_print_job_the_driver_never_answers_ends_with_a_notice_after_the_limit() {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.print_tasks.jobs = print::jobs::PrintJobs::with_driver_limit(std::time::Duration::from_millis(50));
        let (asking, asked) = std::sync::mpsc::channel::<()>();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let work: print::jobs::JobWork = Box::new(move |_, cancel| {
            cancel.start_waiting();
            let _ = asking.send(());
            let _ = wait.recv();
            if cancel.is_cancelled() { Err("the print job was cancelled before anything was sent to the printer".into()) } else { Ok(String::new()) }
        });
        let id = app.print_tasks.jobs.start("Office", "a.pdf", work, || {});
        asked.recv_timeout(STEP).unwrap();
        app.poll_print();
        assert!(app.print_card_shown());
        std::thread::sleep(std::time::Duration::from_millis(150));
        app.poll_print();
        assert!(app.progress_notice.is_none() && app.print_tasks.jobs.list().is_empty(), "the card goes");
        assert_eq!(
            app.toast.as_ref().map(|t| t.0.as_str()),
            Some(
                "“Print” didn't work: the printer's driver did not answer within 1 minute, so the job was stopped and nothing was sent; check that the printer is on and awake, then print again"
            )
        );
        // The driver answers at last: nothing more is reported.
        app.toast = None;
        go.send(()).unwrap();
        let _ = app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert!(app.toast.is_none());
    }

    /// Cancel on a print job's progress card stops a job that hasn't reached the spooler: the
    /// job is cancelled, the card says so and offers Cancel no more, and the job's end reads as
    /// the cancellation the user asked for, not as a failure. Once sheets are on their way the
    /// card says to cancel from the printer's queue, once. Cancel only reaches the print job
    /// while the card shows it.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn cancel_on_the_progress_card_stops_a_print_job_not_yet_sent() {
        use print::jobs::JobState;
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let (work, go, _ran) = stepped(Vec::new(), Ok("request id is Office-1".into()));
        let id = app.print_tasks.jobs.start("Office", "a.pdf", work, || {});
        app.poll_print();
        assert!(app.progress_notice.as_ref().is_some_and(|p| p.cancellable), "a job not yet sent can be cancelled");

        app.cancel_print();
        let shown = app.progress_notice.clone().unwrap();
        assert_eq!(shown.label, "Cancelling the print to Office…");
        assert!(!shown.cancellable, "{shown:?}");
        assert_eq!(app.print_tasks.jobs.status(id).map(|s| s.state), Some(JobState::Cancelled), "the job is never sent");
        app.cancel_print();
        assert!(app.toast.is_none(), "a second press changes nothing");

        go.send(()).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert!(app.progress_notice.is_none() && app.print_tasks.jobs.list().is_empty());
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Print to Office cancelled. Nothing was sent."));

        // Sheets already with the spooler: too late here, said once, and the job completes.
        app.toast = None;
        let (work, go, ran) = stepped(vec![(1, 2)], Ok(String::new()));
        let id = app.print_tasks.jobs.start("Office", "a.pdf", work, || {});
        go.send(()).unwrap();
        ran.recv_timeout(STEP).unwrap();
        app.poll_print();
        app.cancel_print();
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("The job is already on its way to Office. Cancel it from the printer's queue."));
        assert!(app.progress_notice.as_ref().is_some_and(|p| !p.cancellable), "Cancel is offered no more");
        go.send(()).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Sent to Office"));
        assert!(app.print_tasks.too_late.is_empty(), "forgotten with its job");

        // Two jobs: the first one's card is showing when it ends. Cancel on that card does not
        // reach the second job, which has not been shown yet.
        let (first, go_first, _ran) = stepped(Vec::new(), Ok(String::new()));
        let (second, go_second, _ran2) = stepped(Vec::new(), Ok(String::new()));
        let first = app.print_tasks.jobs.start("Office", "a.pdf", first, || {});
        let second = app.print_tasks.jobs.start("Lobby", "b.pdf", second, || {});
        app.poll_print();
        assert_eq!(app.progress_notice.as_ref().map(|p| p.label.as_str()), Some("Getting the print to Office ready…"));
        go_first.send(()).unwrap();
        app.print_tasks.jobs.wait(first, STEP);
        app.cancel_print();
        assert_eq!(app.print_tasks.jobs.status(second).map(|s| s.state), Some(JobState::Queued), "the shown card's Cancel is not the next job's");
        go_second.send(()).unwrap();
        app.print_tasks.jobs.wait(second, STEP);
        app.poll_print();
        assert!(app.progress_notice.is_none() && app.print_tasks.jobs.list().is_empty());

        // Another long job that replaces the print card owns it, and its Cancel: the print job
        // carries on, and takes the card back only once the other job's card has gone.
        let (work, go, _ran) = stepped(Vec::new(), Ok(String::new()));
        let id = app.print_tasks.jobs.start("Office", "a.pdf", work, || {});
        app.poll_print();
        assert!(app.print_card_shown());
        let optimizing = crate::widgets::ProgressNotice { label: "Optimizing…".into(), fraction: 0.2, cancellable: true };
        app.progress_notice = Some(optimizing.clone());
        assert!(!app.print_card_shown(), "the optimizer replaced the print card");
        app.cancel_print();
        app.poll_print();
        assert_eq!(app.progress_notice, Some(optimizing), "the print job leaves the other card alone");
        assert_eq!(app.print_tasks.jobs.status(id).map(|s| s.state), Some(JobState::Queued), "the other card's Cancel is not the print job's");
        app.progress_notice = None;
        app.poll_print();
        assert!(app.print_card_shown(), "the print job shows again once the card is free");
        go.send(()).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert!(app.progress_notice.is_none());
    }

    /// The print-ready PDF is built on the print job's own thread, not in the window: Print
    /// returns at once, the card says the print is getting ready, and Cancel then stops the
    /// build between pages, so nothing reaches the printer.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_print_is_built_away_from_the_window_and_cancel_stops_it_before_the_printer() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let long = pdfcraft_engine::Session::new().create_blank(595.0, 842.0, 20).unwrap();
        app.open_bytes("long.pdf", None, long.to_vec()).unwrap();
        let sent = std::sync::Arc::new(AtomicUsize::new(0));
        let counted = std::sync::Arc::clone(&sent);
        app.spooler = Some(std::sync::Arc::new(move |_: &[u8], _: &spool::Job| {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(String::new())
        }));
        app.print_draft.printer = Some("Office".into());
        app.print_draft.as_image = true;
        app.print_draft.dpi = 300.0;
        assert!(app.print_now());
        app.poll_print();
        assert_eq!(app.progress_notice.as_ref().map(|p| p.label.as_str()), Some("Getting the print to Office ready…"));
        app.cancel_print();
        let id = app.print_tasks.jobs.list().first().map(|j| j.id).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Print to Office cancelled. Nothing was sent."));
        assert_eq!(sent.load(Ordering::SeqCst), 0, "nothing reached the printer");
    }

    /// What stands in for the spooler (Android's print screen) begins only on a job nobody has
    /// cancelled, and from then on Cancel says that it is too late instead of promising otherwise.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_job_on_its_way_to_a_custom_spooler_is_not_called_cancelled() {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let page = pdfcraft_engine::Session::new().create_blank(595.0, 842.0, 1).unwrap();
        app.open_bytes("a.pdf", None, page.to_vec()).unwrap();
        let (began, begun) = std::sync::mpsc::channel::<()>();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let wait = std::sync::Mutex::new(wait);
        app.spooler = Some(std::sync::Arc::new(move |_: &[u8], _: &spool::Job| {
            began.send(()).unwrap();
            wait.lock().unwrap().recv_timeout(STEP).unwrap();
            Ok("Android".into())
        }));
        app.print_draft.printer = Some("Android".into());
        assert!(app.print_now());
        begun.recv_timeout(STEP).unwrap();
        app.poll_print();
        app.cancel_print();
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("The job is already on its way to Android. Cancel it from the printer's queue."));
        let id = app.print_tasks.jobs.list().first().map(|j| j.id).unwrap();
        go.send(()).unwrap();
        let ended = app.print_tasks.jobs.wait(id, STEP).unwrap();
        assert!(matches!(ended.state, print::jobs::JobState::Submitted(_)), "{ended:?}");
    }

    /// Save as PDF builds its print-ready PDF on a job of its own, as a print to a printer does:
    /// the window goes on at once, the progress card says it is getting ready, and Cancel stops
    /// the build, so nothing is written.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn save_as_pdf_is_built_away_from_the_window_and_cancel_writes_nothing() {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let long = pdfcraft_engine::Session::new().create_blank(595.0, 842.0, 20).unwrap();
        app.open_bytes("long.pdf", None, long.to_vec()).unwrap();
        let out = std::env::temp_dir().join(format!("pdfcraft-print-save-cancel-{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&out);
        app.save_override = Some(out.to_string_lossy().into_owned());
        app.print_draft.printer = None;
        app.print_draft.as_image = true;
        app.print_draft.dpi = 300.0;
        assert!(app.print_now());
        app.poll_print();
        assert_eq!(app.progress_notice.as_ref().map(|p| p.label.as_str()), Some("Getting the print to Save as PDF ready…"));
        assert!(app.progress_notice.as_ref().is_some_and(|p| p.cancellable));
        app.cancel_print();
        let id = app.print_tasks.jobs.list().first().map(|j| j.id).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Print to Save as PDF cancelled. Nothing was sent."));
        assert!(app.progress_notice.is_none(), "the card goes");
        assert!(!out.exists(), "a cancelled save writes nothing");
    }

    /// A Save as PDF job left to finish writes its PDF where the user chose and says so.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn save_as_pdf_writes_the_file_when_its_job_is_done() {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let doc = pdfcraft_engine::Session::new().create_blank(595.0, 842.0, 2).unwrap();
        app.open_bytes("short.pdf", None, doc.to_vec()).unwrap();
        let out = std::env::temp_dir().join(format!("pdfcraft-print-save-done-{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&out);
        app.save_override = Some(out.to_string_lossy().into_owned());
        app.print_draft.printer = None;
        assert!(app.print_now());
        let id = app.print_tasks.jobs.list().first().map(|j| j.id).expect("the save runs as a job");
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        let saved = std::fs::read(&out).expect("written once the job is done");
        let _ = std::fs::remove_file(&out);
        let opened = pdfcraft_cos::Document::open(std::sync::Arc::new(saved)).unwrap();
        assert_eq!(pdfcraft_model::pages(&opened).len(), 2);
        assert_eq!(app.toast.as_ref().map(|t| t.0.clone()), Some(format!("Saved the print-ready PDF to {}", out.display())));
        assert!(app.progress_notice.is_none() && app.print_tasks.saves.is_empty());
    }

    /// A Cancel that is accepted while a save's build is just ending still writes nothing: the
    /// job may finish with its PDF built, but the card had already said it was cancelling.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_cancel_accepted_as_the_save_finishes_writes_nothing() {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let out = std::env::temp_dir().join(format!("pdfcraft-print-save-late-cancel-{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let built = std::sync::Arc::new(std::sync::Mutex::new(None));
        let slot = std::sync::Arc::clone(&built);
        let (go, wait) = std::sync::mpsc::channel::<()>();
        // A build past its last look at the token: it stores its PDF whatever the token says.
        let work: print::jobs::JobWork = Box::new(move |_, _| {
            let _ = wait.recv();
            *slot.lock().unwrap() = Some(b"%PDF-1.7".to_vec());
            Ok(String::new())
        });
        let id = app.print_tasks.jobs.start("Save as PDF", "x.pdf", work, || {});
        app.print_tasks.saves.push(PrintSave { id, path: out.clone(), built, cancelled: false });
        app.poll_print();
        app.cancel_print();
        go.send(()).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert!(!out.exists(), "an accepted Cancel writes nothing");
        assert_eq!(app.toast.as_ref().map(|t| t.0.as_str()), Some("Print to Save as PDF cancelled. Nothing was sent."));
    }

    /// Closing the window while a Save as PDF is being built would lose the file: the close
    /// waits, with the progress card and its Cancel, and goes ahead once the file is written.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn quitting_waits_for_a_save_as_pdf_being_built() {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        let ctx = egui::Context::default();
        app.ctx = Some(ctx.clone());
        let doc = pdfcraft_engine::Session::new().create_blank(595.0, 842.0, 2).unwrap();
        app.open_bytes("short.pdf", None, doc.to_vec()).unwrap();
        let out = std::env::temp_dir().join(format!("pdfcraft-print-save-quit-{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&out);
        app.save_override = Some(out.to_string_lossy().into_owned());
        app.print_draft.printer = None;
        assert!(app.print_now());
        assert!(!app.request_quit(&ctx), "the quit waits for the save");
        assert!(!app.allow_quit);
        let id = app.print_tasks.jobs.list().first().map(|j| j.id).unwrap();
        app.print_tasks.jobs.wait(id, STEP);
        app.poll_print();
        assert!(out.exists(), "the file is written");
        let _ = std::fs::remove_file(&out);
        assert!(app.allow_quit, "then the quit goes ahead");
    }

    /// Issue #1308: Current page is the page on screen, even when a later page is labelled with
    /// its number. A typed range still reads labels first.
    #[test]
    fn current_page_is_the_viewed_page_not_a_label() {
        let labels: Vec<String> = ["i", "ii", "iii", "1", "2"].map(String::from).to_vec();
        for (current, want) in [(0, vec![0]), (1, vec![1]), (3, vec![3])] {
            let d = PrintDraft { which: Which::Current, current_page: current, ..PrintDraft::default() };
            assert_eq!(d.settings(5, &labels).map(|s| s.pages), Ok(want), "viewing page {}", current + 1);
        }
        let typed = PrintDraft { which: Which::Range, range: "1".into(), ..PrintDraft::default() };
        assert_eq!(typed.settings(5, &labels).map(|s| s.pages), Ok(vec![3]));
    }

    #[test]
    fn print_preview_rasters_stay_within_the_texture_limit() {
        // Actual size on a 14,400 pt (200 in) page would ask for a raster far past any texture.
        let d = PrintDraft { size: SizeMode::Actual, ..PrintDraft::default() };
        let sizes = vec![(14_400.0, 14_400.0); 2];
        let labels = vec!["1".into(), "2".into()];
        for max_side in [2048.0, 8192.0, 16384.0, f32::NAN, 0.0] {
            for (page, scale) in preview_rasters(&d, &sizes, &labels, 4.0, max_side) {
                let long = 14_400.0 * scale;
                let cap = if max_side.is_finite() && max_side >= 1.0 { max_side.min(PREVIEW_MAX_SIDE) } else { PREVIEW_MAX_SIDE };
                assert!(long <= cap + 1.0, "page {page} at {max_side}: {long} px");
            }
        }
    }

    #[test]
    fn print_preview_rasters_keep_the_current_sheet_within_the_byte_budget() {
        // Many large pages: the current sheet always gets its raster; neighbours only while the
        // budget lasts, and the total stays within it.
        let d = PrintDraft { sheet: 5, ..PrintDraft::default() };
        let sizes = vec![(2_000.0, 2_000.0); 12];
        let labels: Vec<String> = (1..=12).map(|n| n.to_string()).collect();
        let rasters = preview_rasters(&d, &sizes, &labels, 4.0, 16384.0);
        assert_eq!(rasters.first().map(|r| r.0), Some(5), "the sheet on screen comes first: {rasters:?}");
        let total: f64 = rasters.iter().map(|(_, s)| (2_000.0 * f64::from(*s)).ceil().powi(2) * 4.0).sum();
        assert!(total <= PREVIEW_BYTES || rasters.len() == 1, "{total} bytes for {rasters:?}");
    }

    #[test]
    fn print_preview_is_sharper_than_a_thumbnail_on_a_high_dpi_screen() {
        let d = PrintDraft::default();
        let sizes = vec![(612.0, 792.0); 3];
        let labels = vec!["1".into(), "2".into(), "3".into()];
        let rasters = preview_rasters(&d, &sizes, &labels, 2.0, 8192.0);
        let scale = rasters.iter().find(|(page, _)| *page == 0).map(|(_, s)| *s).unwrap();
        // A 132 pt thumbnail at 2× is about 0.43 px/pt. The preview pane needs roughly twice that.
        assert!(scale > 0.7, "letter page in the preview at 2 px/pt: {scale}");
        assert!(rasters.iter().any(|(page, _)| *page == 1), "the next sheet is ready");
        let mut later = d.clone();
        later.sheet = 2;
        let rasters = preview_rasters(&later, &sizes, &labels, 2.0, 8192.0);
        assert!(rasters.iter().any(|(page, _)| *page == 2));
    }
}
