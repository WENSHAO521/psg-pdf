//! Print jobs that run in the background, and what became of each: one record for the Print
//! dialog's progress card and for the automation tools that look up or cancel a job.
//!
//! A job's state says how far it got on this computer. `submitted` means the system's print
//! queue accepted the job; it does not mean the printer printed it, which only the printer's
//! queue can tell.

use std::sync::{Arc, Mutex};

use crate::spool::Cancel;

/// A job's number, unique within one [`PrintJobs`].
pub type JobId = u64;

/// How many finished jobs are kept for a later status question; older ones are forgotten.
pub const FINISHED_KEPT: usize = 32;

/// Where a print job stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobState {
    /// Accepted here and not yet reaching the system's print queue: the print-ready PDF is being
    /// prepared, or the printer's driver is being asked about the job. Cancel stops it.
    Queued,
    /// Reaching the system's print queue, with `(sent, sheets)` when the platform counts sheets
    /// (Windows). Too late to cancel here: the printer's queue can.
    Sending(Option<(usize, usize)>),
    /// The system's print queue accepted the job, with its answer (CUPS names the job there).
    /// Not proof that anything printed.
    Submitted(String),
    /// The job stopped with this error before the print queue accepted it.
    Failed(String),
    /// Cancelled before anything reached the print queue: nothing was sent.
    Cancelled,
}

impl JobState {
    /// The state's name for tools and logs.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Sending(_) => "sending",
            Self::Submitted(_) => "submitted",
            Self::Failed(_) => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// A job as [`PrintJobs`] reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobStatus {
    pub id: JobId,
    pub printer: String,
    /// The job's title, as the print queue lists it.
    pub title: String,
    pub state: JobState,
    /// The job's work has ended: its state will not change again. A cancelled job's work can
    /// still be ending (a driver call can't be interrupted), though it will never send anything.
    pub finished: bool,
}

/// What [`PrintJobs::cancel`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelOutcome {
    /// The job will never be sent.
    Cancelled,
    /// The job had started reaching the print queue, or had finished: it was not stopped.
    TooLate,
    /// No job has this number (or it was forgotten).
    Unknown,
}

/// What the job's worker tells the record.
#[derive(Default)]
struct Shared {
    sent: Option<(usize, usize)>,
    result: Option<Result<String, String>>,
}

struct Entry {
    id: JobId,
    printer: String,
    title: String,
    cancel: Cancel,
    shared: Arc<Mutex<Shared>>,
}

impl Entry {
    fn status(&self) -> JobStatus {
        // A worker that panicked while holding the lock has nothing more to say: what it said
        // stands.
        let shared = self.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let finished = shared.result.is_some();
        let state = match &shared.result {
            Some(Ok(answer)) => JobState::Submitted(answer.clone()),
            Some(Err(_)) | None if self.cancel.is_cancelled() => JobState::Cancelled,
            Some(Err(error)) => JobState::Failed(error.clone()),
            None if self.cancel.is_sending() || shared.sent.is_some() => JobState::Sending(shared.sent),
            None => JobState::Queued,
        };
        JobStatus { id: self.id, printer: self.printer.clone(), title: self.title.clone(), state, finished }
    }
}

/// The work of one job: told `(sent, sheets)` as sheets reach the print queue, and stopped by
/// the token until it starts sending. Returns the print queue's answer.
pub type JobWork = Box<dyn FnOnce(&mut dyn FnMut(usize, usize), &Cancel) -> Result<String, String> + Send>;

/// Print jobs run on their own threads, oldest first.
#[derive(Default)]
pub struct PrintJobs {
    next: JobId,
    jobs: Vec<Entry>,
}

/// Records the job's end even if its work panics, so the job never shows as running for good.
struct Ending(Arc<Mutex<Shared>>, Option<Box<dyn FnOnce() + Send>>);

impl Ending {
    fn end(&mut self, result: Result<String, String>) {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).result.get_or_insert(result);
        if let Some(told) = self.1.take() {
            told();
        }
    }
}

impl Drop for Ending {
    fn drop(&mut self) {
        self.end(Err("the print job stopped unexpectedly".into()));
    }
}

impl PrintJobs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start a job to `printer` titled `title` on its own thread. `changed` runs after each
    /// change the worker makes (to repaint a window), from the worker's thread.
    pub fn start(&mut self, printer: &str, title: &str, work: JobWork, changed: impl Fn() + Send + Sync + 'static) -> JobId {
        self.next += 1;
        let id = self.next;
        let cancel = Cancel::new();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let changed = Arc::new(changed);
        let worker = (cancel.clone(), Arc::clone(&shared), Arc::clone(&changed));
        let spawned = std::thread::Builder::new().name(format!("print job {id}")).spawn(move || {
            let (cancel, shared, changed) = worker;
            let told = Arc::clone(&changed);
            let mut ending = Ending(Arc::clone(&shared), Some(Box::new(move || told())));
            let mut progress = |sent: usize, sheets: usize| {
                shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner).sent = Some((sent, sheets));
                changed();
            };
            let result = work(&mut progress, &cancel);
            ending.end(result);
        });
        // A system out of threads fails the job here rather than the caller.
        if let Err(e) = spawned {
            shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner).result = Some(Err(format!("the print job could not start: {e}")));
        }
        self.jobs.push(Entry { id, printer: printer.to_string(), title: title.to_string(), cancel, shared });
        self.forget_old();
        id
    }

    /// The job's status, if it is known.
    pub fn status(&self, id: JobId) -> Option<JobStatus> {
        self.jobs.iter().find(|j| j.id == id).map(Entry::status)
    }

    /// Every known job, oldest first.
    pub fn list(&self) -> Vec<JobStatus> {
        self.jobs.iter().map(Entry::status).collect()
    }

    /// The oldest job whose work has not ended.
    pub fn first_running(&self) -> Option<JobStatus> {
        self.jobs.iter().map(Entry::status).find(|s| !s.finished)
    }

    /// Stop the job unless it has started reaching the print queue.
    pub fn cancel(&mut self, id: JobId) -> CancelOutcome {
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else { return CancelOutcome::Unknown };
        let status = job.status();
        if matches!(status.state, JobState::Cancelled) {
            return CancelOutcome::Cancelled;
        }
        // Sheets reported sent are with the print queue, whatever the token says.
        if status.finished || matches!(status.state, JobState::Sending(_)) {
            return CancelOutcome::TooLate;
        }
        if job.cancel.cancel() { CancelOutcome::Cancelled } else { CancelOutcome::TooLate }
    }

    /// Take the jobs that finished, oldest first, once each (for the window to report them).
    /// Status questions about a taken job are no longer answered.
    pub fn take_finished(&mut self) -> Vec<JobStatus> {
        let mut taken = Vec::new();
        self.jobs.retain(|j| {
            let status = j.status();
            if status.finished {
                taken.push(status);
                false
            } else {
                true
            }
        });
        taken
    }

    /// Wait up to `limit` for every running job to finish; `true` when none is still running.
    pub fn wait_all(&self, limit: std::time::Duration) -> bool {
        let deadline = std::time::Instant::now() + limit;
        loop {
            if self.first_running().is_none() {
                return true;
            }
            if std::time::Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Wait up to `limit` for the job to finish, and return its status then.
    pub fn wait(&self, id: JobId, limit: std::time::Duration) -> Option<JobStatus> {
        let deadline = std::time::Instant::now() + limit;
        loop {
            let status = self.status(id)?;
            if status.finished || std::time::Instant::now() >= deadline {
                return Some(status);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Keep at most [`FINISHED_KEPT`] finished jobs, forgetting the oldest.
    fn forget_old(&mut self) {
        let mut finished = self.jobs.iter().filter(|j| j.shared.lock().map(|s| s.result.is_some()).unwrap_or(true)).count();
        self.jobs.retain(|j| {
            if finished > FINISHED_KEPT && j.shared.lock().map(|s| s.result.is_some()).unwrap_or(true) {
                finished -= 1;
                false
            } else {
                true
            }
        });
    }
}
