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

/// How long a job may wait for the system's print queue and the printer's driver before it is
/// stopped. On Windows a networked printer asleep in power save, or a driver that has hung, can
/// hold the driver's answer for good, and a driver call can't be interrupted: the job is
/// cancelled instead, so it is never sent whenever the driver answers, and it fails with a
/// message that says so. The same limit `lp` has on macOS and Linux.
pub const DRIVER_LIMIT: std::time::Duration = std::time::Duration::from_secs(300);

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
    /// Stopped by [`PrintJobs`] for waiting too long on the driver, not cancelled by anyone.
    timed_out: bool,
}

/// Why a job that waited `limit` for the driver was stopped.
fn driver_timeout_message(limit: std::time::Duration) -> String {
    let minutes = limit.as_secs().div_ceil(60).max(1);
    let wait = if minutes == 1 { "1 minute".to_string() } else { format!("{minutes} minutes") };
    format!(
        "the printer's driver did not answer within {wait}, so the job was stopped and nothing was sent; check that the printer is on and awake, then print again"
    )
}

struct Entry {
    id: JobId,
    printer: String,
    title: String,
    cancel: Cancel,
    shared: Arc<Mutex<Shared>>,
}

impl Entry {
    /// The job as it stands, first stopping it if it has waited for the driver past `limit`.
    fn status(&self, limit: std::time::Duration) -> JobStatus {
        // A worker that panicked while holding the lock has nothing more to say: what it said
        // stands.
        let mut shared = self.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let waited_too_long = self.cancel.waiting_since().is_some_and(|since| since.elapsed() >= limit);
        // Only a job still waiting: one being sent completes as usual, and `cancel` refuses it.
        if shared.result.is_none() && shared.sent.is_none() && waited_too_long && self.cancel.cancel() {
            shared.result = Some(Err(driver_timeout_message(limit)));
            shared.timed_out = true;
        }
        let finished = shared.result.is_some();
        let state = match &shared.result {
            Some(Ok(answer)) => JobState::Submitted(answer.clone()),
            Some(Err(_)) | None if self.cancel.is_cancelled() && !shared.timed_out => JobState::Cancelled,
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
pub struct PrintJobs {
    next: JobId,
    jobs: Vec<Entry>,
    /// [`DRIVER_LIMIT`], or the limit a test sets.
    driver_limit: std::time::Duration,
}

impl Default for PrintJobs {
    fn default() -> Self {
        Self { next: 0, jobs: Vec::new(), driver_limit: DRIVER_LIMIT }
    }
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

    /// Jobs that may wait `limit` for the driver instead of [`DRIVER_LIMIT`]. The limit is
    /// checked whenever a job's status is read, as the progress card and the status tools do.
    pub fn with_driver_limit(limit: std::time::Duration) -> Self {
        Self { driver_limit: limit, ..Self::default() }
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
        self.jobs.iter().find(|j| j.id == id).map(|j| j.status(self.driver_limit))
    }

    /// Every known job, oldest first.
    pub fn list(&self) -> Vec<JobStatus> {
        self.jobs.iter().map(|j| j.status(self.driver_limit)).collect()
    }

    /// The oldest job whose work has not ended.
    pub fn first_running(&self) -> Option<JobStatus> {
        self.jobs.iter().map(|j| j.status(self.driver_limit)).find(|s| !s.finished)
    }

    /// Stop the job unless it has started reaching the print queue.
    pub fn cancel(&mut self, id: JobId) -> CancelOutcome {
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else { return CancelOutcome::Unknown };
        let status = job.status(self.driver_limit);
        // Stopped for waiting too long on the driver: it will never be sent either.
        let timed_out = job.shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner).timed_out;
        if matches!(status.state, JobState::Cancelled) || timed_out {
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
        let limit = self.driver_limit;
        self.jobs.retain(|j| {
            let status = j.status(limit);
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
