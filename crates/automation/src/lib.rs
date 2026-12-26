//! pdfcraft-automation — agent control for PdfCraft (architecture §13).
//!
//! - **Layer:** L7. Headless: depends on the engine, never on a UI toolkit.
//! - [`Automation`] is a tool set over an engine [`Session`]: open, inspect, render, extract and
//!   find text, edit pages and metadata, undo/redo, save, combine, extract and split. Every tool
//!   has a JSON Schema ([`tools`]) and takes and returns JSON, so the same table drives the MCP
//!   server ([`mcp`]), `pdfcraft-cli run` and (later) the UI control channel.
//! - Pages are **1-based** in every tool, as people number them. Rectangles are in PDF points
//!   with the origin at the top-left of the displayed page.
//! - An optional root directory confines every path a tool reads or writes. Separately,
//!   [`file_access::AutomationRoots`] (`pdfcraft-cli mcp --automation-read-root` and
//!   `--automation-write-root`) holds a read folder and a write folder, each left out meaning no
//!   access of its kind.

// `doc_print`'s schema is one `json!` call with more properties than the macro expands at the
// default depth of 128.
#![recursion_limit = "256"]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod a11y;
mod ai;
mod batch;
mod bates;
mod comments;
mod content;
mod conventions;
pub mod file_access;
mod forms;
mod hairlines;
mod layers;
mod links;
#[cfg(feature = "mcp")]
pub mod mcp;
mod measure;
mod model3d;
mod model_render;
mod print_colour;
mod printing;
mod reading;
mod redact;
mod signing;
mod text_cache;
mod tools;
mod translate_pages;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pdfcraft_engine::{BlockKey, CombineSource, DocId, Document, Edit, Session, TextBlock, block_overlapping, commands};
use pdfcraft_platform::staging::{StagingName, staging_suffixes};
use pdfcraft_render::{PageRenderer, PageText, RenderConfig, RenderRequest, RequestKind};
use serde_json::{Value, json};

pub use pdfcraft_render::Pixels;
pub use tools::{ToolDef, tools};

use text_cache::TextCache;

mod assemble;
mod bookmark_io;
mod dispatch;
mod documents;
mod error;
mod json;
mod pages;
mod paths;

pub use dispatch::Content;
pub use error::ToolError;
use error::{Result, failed};
pub(crate) use json::destination;
pub use json::view_rect;
use json::{Args, info, summary};
use pages::{DEFAULT_DPI, MAX_DPI, encode_png, rendered_content};
#[cfg(test)]
use pages::{FIND_FIRST_BATCH, FIND_MAX_WARNING_BYTES, FIND_MAX_WARNINGS, extract_parallel};
#[cfg(test)]
pub(crate) use paths::MAX_INPUT;
use paths::{child, lexical, write_atomic};
pub(crate) use paths::{read_input, read_input_bytes};
#[cfg(test)]
use paths::{write_atomic_synced, write_atomic_with};

struct OcrReview {
    handle: u64,
    guard: pdfcraft_engine::ocr::OcrGuard,
    pages: Vec<pdfcraft_engine::ocr::OcrPage>,
}

/// A headless PdfCraft session driven by tool calls.
pub struct Automation {
    session: Session,
    root: Option<PathBuf>,
    /// The read and write folders of `--automation-read-root` / `--automation-write-root`.
    roots: Option<Arc<file_access::AutomationRoots>>,
    /// Synchronous renderers, rebuilt when a document's working bytes change.
    renderers: HashMap<DocId, (Arc<Vec<u8>>, PageRenderer)>,
    /// Extracted page text, under one memory budget across all open documents.
    texts: TextCache,
    /// The paragraphs of the last `text_paragraphs` listing of each page, so a paragraph number
    /// keeps naming that paragraph after edits regroup the page (#2516).
    listed: HashMap<(DocId, usize), Vec<BlockKey>>,
    /// Documents that lost a listing to the cap. A page of one with no listing is refused rather
    /// than read as "a number is a position", which the page may no longer match.
    evicted: HashSet<DocId>,
    /// Review sessions held for `ocr_words` (a guard and the pages read), by document.
    ocr_reviews: HashMap<DocId, OcrReview>,
    next_ocr_review: u64,
    /// What object_copy copied, for object_paste into any open document.
    objects_clipboard: Option<pdfcraft_engine::ObjectClipboard>,
    /// How `ai_ask` reaches an AI provider. None by default: this crate and `pdfcraft-cli` open
    /// no sockets (`cargo xtask netcheck`), so only a host that hands one over can send.
    ai_transport: Option<Arc<psg_ai::net::Transport>>,
    /// How `sign_timestamp` reaches a timestamp server. None by default, for the same reason.
    timestamp_transport: Option<Arc<pdfcraft_engine::TimestampTransport>>,
    /// Print jobs sent by `doc_print`, for `print_job_status` and `print_job_cancel`.
    #[cfg(not(target_arch = "wasm32"))]
    print_jobs: printing::BackgroundPrints,
    /// What `doc_print` sends jobs to: the system spooler unless a host or test stands in.
    #[cfg(not(target_arch = "wasm32"))]
    print_spooler: Option<PrintSpooler>,
    /// Where `print_job_status` reads submitted jobs back from: the system's print queue unless a
    /// host or test stands in.
    #[cfg(not(target_arch = "wasm32"))]
    print_queue: Option<PrintQueue>,
    /// Where `printers` and `print_job_status` read the printers' states from: the system's print
    /// queue unless a host or test stands in.
    #[cfg(not(target_arch = "wasm32"))]
    printer_states: Option<PrinterStates>,
}

/// Stands in for the system's print queue's view of its printers (`with_printer_states`).
#[cfg(not(target_arch = "wasm32"))]
pub type PrinterStates = Arc<dyn Fn() -> std::result::Result<Vec<pdfcraft_engine::print::spool::PrinterStatus>, String> + Send + Sync>;

/// Stands in for the system's print queue (`with_print_queue`): given the queue's name for a job,
/// says where it stands there.
#[cfg(not(target_arch = "wasm32"))]
pub type PrintQueue = Arc<dyn Fn(&str) -> std::result::Result<pdfcraft_engine::print::spool::QueuedJob, String> + Send + Sync>;

/// Stands in for the system spooler (`with_print_spooler`): takes the spooled PDF and job, is
/// told sheets as they go, and must not send a job whose token was cancelled. Returns the
/// spooler's answer.
#[cfg(not(target_arch = "wasm32"))]
pub type PrintSpooler = Arc<
    dyn Fn(
            &[u8],
            &pdfcraft_engine::print::spool::Job,
            &mut dyn FnMut(usize, usize),
            &pdfcraft_engine::print::spool::Cancel,
        ) -> std::result::Result<String, String>
        + Send
        + Sync,
>;

impl Default for Automation {
    fn default() -> Self {
        Self::new()
    }
}

impl Automation {
    pub fn new() -> Self {
        Self {
            session: Session::new(),
            root: None,
            roots: None,
            renderers: HashMap::new(),
            texts: TextCache::default(),
            listed: HashMap::new(),
            evicted: HashSet::new(),
            ocr_reviews: HashMap::new(),
            next_ocr_review: 0,
            objects_clipboard: None,
            ai_transport: None,
            timestamp_transport: None,
            #[cfg(not(target_arch = "wasm32"))]
            print_jobs: printing::BackgroundPrints::default(),
            #[cfg(not(target_arch = "wasm32"))]
            print_spooler: None,
            #[cfg(not(target_arch = "wasm32"))]
            print_queue: None,
            #[cfg(not(target_arch = "wasm32"))]
            printer_states: None,
        }
    }

    /// Send `doc_print`'s jobs to `spooler` instead of the system's print spooler.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_print_spooler(mut self, spooler: PrintSpooler) -> Self {
        self.print_spooler = Some(spooler);
        self
    }

    /// Read `doc_print`'s submitted jobs back from `queue` instead of the system's print queue.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_print_queue(mut self, queue: PrintQueue) -> Self {
        self.print_queue = Some(queue);
        self
    }

    /// Read the printers' states from `states` instead of the system's print queue.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_printer_states(mut self, states: PrinterStates) -> Self {
        self.printer_states = Some(states);
        self
    }

    /// Let `ai_ask` send requests through `transport` (the host's HTTP client). Without one,
    /// `ai_ask` refuses: nothing in this crate opens a socket.
    pub fn with_ai_transport(mut self, transport: Arc<psg_ai::net::Transport>) -> Self {
        self.ai_transport = Some(transport);
        self
    }

    /// Let `sign_timestamp` send requests to timestamp servers through `transport` (the host's
    /// HTTP client). Without one, `sign_timestamp` refuses: nothing in this crate opens a socket.
    pub fn with_timestamp_transport(mut self, transport: Arc<pdfcraft_engine::TimestampTransport>) -> Self {
        self.timestamp_transport = Some(transport);
        self
    }

    /// Confine every path the tools read or write to `root` (relative paths resolve inside it).
    pub fn with_root(mut self, root: impl Into<PathBuf>) -> std::io::Result<Self> {
        let root = root.into().canonicalize()?;
        if !root.is_dir() {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "the root must be a folder"));
        }
        self.root = Some(root);
        Ok(self)
    }

    /// Confine the files the tools read to the read root and the files they write to the write
    /// root (`None`: no confinement). Applies on top of [`with_root`](Self::with_root) when both
    /// are set.
    pub fn with_automation_roots(mut self, roots: Option<Arc<file_access::AutomationRoots>>) -> Self {
        self.roots = roots;
        self
    }

    /// Use a fixed clock for saves (deterministic output in tests).
    pub fn with_clock(mut self, clock: fn() -> i64) -> Self {
        self.session = std::mem::take(&mut self.session).with_clock(clock);
        self
    }

    /// Multiply the time XFA form scripts may take (tests). See [`Session::with_xfa_time_scale`].
    pub fn with_xfa_time_scale(mut self, factor: u32) -> Self {
        self.session = std::mem::take(&mut self.session).with_xfa_time_scale(factor);
        self
    }

    /// The clock and time zone of a host without its own. See [`Session::with_wall_clock`].
    pub fn with_wall_clock(mut self, clock: fn() -> i64, utc_offset: fn() -> i64) -> Self {
        self.session = std::mem::take(&mut self.session).with_wall_clock(clock, utc_offset);
        self
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Save `bytes` that a caller writes on the session's behalf, such as `pdfcraft-cli run`
    /// saving a rendered page. With a root, it is confined like a tool's own output (a relative
    /// path resolves inside it). Written atomically either way (#2166), except to something
    /// that is not a regular file, such as `/dev/stdout` or a pipe, which is written as given.
    /// Returns where the file went.
    pub fn write_output(&self, path: &str, bytes: &[u8]) -> Result<PathBuf> {
        let target = self.resolve(path, true)?;
        let special = self.root.is_none() && self.roots.is_none() && std::fs::metadata(&target).is_ok_and(|m| !m.is_file() && !m.is_dir());
        if special {
            std::fs::write(&target, bytes).map_err(|e| failed(format!("{path}: {e}")))?;
        } else {
            write_atomic(&target, bytes)?;
        }
        Ok(target)
    }
}

#[cfg(test)]
mod tests;
