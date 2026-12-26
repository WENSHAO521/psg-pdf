//! The system print spooler. On macOS and Linux this is CUPS: printers come from `lpstat` — its
//! queues, and the driverless destinations it can print to without one — and jobs are piped to
//! `lp` with the job options (copies, collation, duplex, colour). On Windows the printers come
//! from the spooler and jobs are drawn by the in-box `Windows.Data.Pdf` into the XPS print API
//! with the options as a PrintTicket, all in this process (`windows.rs`): no PowerShell or other
//! program is started, so printing works where scripts are locked down. Other platforms report
//! that printing isn't available yet; the print-ready PDF can still be saved.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[cfg(any(test, windows))]
mod progress;
#[cfg(any(test, windows))]
mod sheets;
#[cfg(test)]
mod tests;
#[cfg(any(test, windows))]
mod ticket;
#[cfg(windows)]
mod windows;

/// Native Windows driver settings, printable geometry and explicit RGB/GDI transport.
/// Callers perform ICC conversion and compose page pixels/vector strokes. Other platforms
/// return `rgb::PrintError::Unsupported`; the PDF spooler remains independent of this API.
pub mod rgb {
    pub use craft_winprint_gdi::*;
}

/// A system spooler failure. Document permissions belong to the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Spool(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spool(message) => f.write_str(message),
        }
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printer {
    /// The destination `lp -d` and the spooler know the printer by.
    pub name: String,
    /// The printer's human name (CUPS `printer-info`), empty when the spooler gives none. A CUPS
    /// queue name can't hold dots or spaces, so a printer added as `192.0.2.15` is the queue
    /// `_192_0_2_15` described as `192.0.2.15`. Windows names are already human: empty there.
    pub description: String,
    pub default: bool,
    /// Whether the Windows driver reports duplex support; None when unknown (CUPS).
    pub two_sided: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Duplex {
    #[default]
    Off,
    LongEdge,
    ShortEdge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scaling {
    /// Preserve the PDF's physical sheet size, even when hardware margins clip it.
    #[default]
    Exact,
    /// Use matching driver paper or its default and shrink oversized sheets to fit.
    /// Smaller sheets retain their size; the printable area centers the result.
    /// On Windows every sheet of the job goes on that one paper.
    ShrinkToFit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// `None` = the system default printer.
    pub printer: Option<String>,
    pub copies: u32,
    pub collate: bool,
    /// `None` preserves the printer's duplex default; `Some(Off)` forces simplex.
    pub duplex: Option<Duplex>,
    pub scaling: Scaling,
    pub grayscale: bool,
    /// The caller has already made the pages grey (storytold/pdfcraft#5806): `grayscale` is then
    /// asked of the driver where it has a grey option, but a driver that has none, or doesn't keep
    /// it, still prints the job instead of refusing it. Off, a driver that drops `grayscale` is
    /// refused, since the pages would come out in colour. Windows only; CUPS never refuses.
    pub grey_pages: bool,
    /// Ask the printer for colour (PSG patch): CUPS `print-color-mode=color`, Windows
    /// `PageOutputColor` `Color`. Off, and with `grayscale` off, the printer's own colour setting
    /// applies. `grayscale` wins when both are set. A printer that prints black and white only
    /// ([`colour`] says `Some(false)`) still prints in black and white: ask [`colour`] first.
    pub color: bool,
    pub title: String,
    /// The printer driver's own job options (a PPD keyword and the chosen value), such as the
    /// paper tray or paper type; see [`printer_options`]. CUPS only.
    pub options: Vec<(String, String)>,
}

impl Default for Job {
    fn default() -> Self {
        Job {
            printer: None,
            copies: 1,
            collate: true,
            duplex: None,
            scaling: Scaling::Exact,
            grayscale: false,
            grey_pages: false,
            color: false,
            title: "Craft".into(),
            options: Vec::new(),
        }
    }
}

/// The `lpstat -d` line's destination name, when the spooler has a default.
fn default_destination(out: &str) -> Option<&str> {
    out.lines().find_map(|l| l.strip_prefix("system default destination:")).map(str::trim)
}

/// The longest description kept, in characters: a dialog shows a name, not a paragraph.
const MAX_DESCRIPTION: usize = 256;

/// Parse `lpstat -p -d` output, or `lpstat -l -p -d`, whose indented `Description:` line under a
/// queue becomes its [`Printer::description`].
pub fn parse_lpstat(out: &str) -> Vec<Printer> {
    let default = default_destination(out);
    let mut printers: Vec<Printer> = Vec::new();
    // Whether the last queue has had its Description line, even an empty one.
    let mut described = false;
    for line in out.lines() {
        if let Some(name) = line.strip_prefix("printer ").and_then(|l| l.split_whitespace().next()) {
            printers.push(Printer { name: name.to_string(), description: String::new(), default: default == Some(name), two_sided: None });
            described = false;
        } else if line.starts_with(char::is_whitespace) && !described {
            // Only a queue's own detail lines are indented; the first description wins.
            let Some(description) = line.trim_start().strip_prefix("Description:") else { continue };
            if let Some(printer) = printers.last_mut() {
                printer.description = description.trim().chars().take(MAX_DESCRIPTION).collect();
                described = true;
            }
        }
    }
    printers
}

/// Parse `lpstat -e` output: destination names, one per line.
pub fn parse_lpstat_e(out: &str) -> Vec<String> {
    out.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// The paper tray's PPD keyword.
const TRAY: &str = "InputSlot";

/// Apple's CUPS option for the macOS Print dialog's Paper Feed. Sent empty (Auto Select), it
/// drops the PPD's default tray from a job that names none, so the printer feeds from a tray
/// holding the job's paper.
const APPLE_TRAY: &str = "AP_D_InputSlot";

/// The paper tray choice that names no tray: the printer picks one holding the job's paper
/// (macOS: Auto Select). It is empty, which is not a PPD keyword, so [`lp_args`] never sends it
/// as an `InputSlot`. See [`apply_queue_defaults`].
pub const AUTO_SELECT: &str = "";

/// The `lp` arguments for a job. There is no file argument: `lp` reads the job from stdin.
///
/// On macOS a job that names no paper tray asks for Auto Select (`AP_D_InputSlot=`), as the
/// system Print dialog does. Without it CUPS takes the tray from the PPD's default, and a printer
/// whose default tray is empty or holds other paper keeps the job waiting while CUPS reports it
/// completed (storytold/pdfcraft#3752). A tray the job does name wins: given both, CUPS uses the
/// `InputSlot`.
pub fn lp_args(job: &Job) -> Vec<String> {
    lp_args_for(job, cfg!(target_os = "macos"))
}

/// [`lp_args`] for Apple's CUPS or another, so tests cover both on any platform.
fn lp_args_for(job: &Job, apple: bool) -> Vec<String> {
    let mut a = Vec::new();
    if let Some(p) = &job.printer {
        a.extend(["-d".to_string(), p.clone()]);
    }
    a.extend(["-n".to_string(), job.copies.clamp(1, 999).to_string()]);
    a.extend(["-t".to_string(), job.title.clone()]);
    let mut opt = |o: &str| a.extend(["-o".to_string(), o.to_string()]);
    opt(if job.collate { "collate=true" } else { "collate=false" });
    if let Some(duplex) = job.duplex {
        opt(match duplex {
            Duplex::Off => "sides=one-sided",
            Duplex::LongEdge => "sides=two-sided-long-edge",
            Duplex::ShortEdge => "sides=two-sided-short-edge",
        });
    }
    if job.grayscale {
        opt("print-color-mode=monochrome");
    } else if job.color {
        opt("print-color-mode=color");
    }
    opt(match job.scaling {
        Scaling::Exact => "fit-to-page=false",
        // PWG 5100.13 §6.2.5: auto-fit fits oversized pages and leaves smaller pages unscaled.
        Scaling::ShrinkToFit => "print-scaling=auto-fit",
    });
    let mut tray_named = false;
    for (key, value) in &job.options {
        // Driver options are PPD keywords; anything else is not something lp can be given.
        if is_ppd_keyword(key) && is_ppd_keyword(value) && !HANDLED_OPTIONS.contains(&key.as_str()) {
            // CUPS matches option names without regard to case.
            tray_named |= key.eq_ignore_ascii_case(TRAY) || key.eq_ignore_ascii_case(APPLE_TRAY);
            a.extend(["-o".to_string(), format!("{key}={value}")]);
        }
    }
    if apple && !tray_named {
        a.extend(["-o".to_string(), format!("{APPLE_TRAY}=")]);
    }
    a
}

/// One of the printer driver's job options (a PPD `OpenUI` entry), such as the paper tray.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrinterOption {
    /// The PPD keyword (`InputSlot`).
    pub key: String,
    /// What the driver calls it (`Paper tray`); the keyword when it gives no name.
    pub label: String,
    /// The driver's group (`Paper Handling`); empty outside a group.
    pub group: String,
    /// The choices: keyword and label (`Tray2`, `Tray 2`).
    pub choices: Vec<(String, String)>,
    /// The choice the printer uses when a job doesn't say.
    pub default: String,
}

/// Options Craft's Print dialog sets itself (paper, two-sided, collation), so the driver's
/// copies of them are neither shown nor sent.
pub const HANDLED_OPTIONS: &[&str] = &["PageSize", "PageRegion", "Duplex", "Collate", "ImageableArea", "PaperDimension"];

/// Caps on what a PPD may make the dialog hold (PPDs are text files from the printer vendor).
const MAX_OPTIONS: usize = 400;
const MAX_CHOICES: usize = 400;
/// Longest group, option or choice label kept, in characters; every option copies its group's.
const MAX_PPD_LABEL: usize = 256;

/// `label`, cut to [`MAX_PPD_LABEL`] characters.
fn ppd_label(label: &str) -> String {
    label.chars().take(MAX_PPD_LABEL).collect()
}

/// A PPD keyword: printable ASCII without spaces, `/`, `:` or `=`.
fn is_ppd_keyword(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'/' | b':' | b'=' | b'"'))
}

/// `Name/Label` → (`Name`, `Label`), the label falling back to the name.
fn name_label(s: &str) -> (&str, &str) {
    match s.split_once('/') {
        Some((n, l)) if !l.trim().is_empty() => (n.trim(), l.trim()),
        Some((n, _)) => (n.trim(), n.trim()),
        None => (s.trim(), s.trim()),
    }
}

/// The job options a PPD offers, in file order, without the installable-hardware group and the
/// options Craft sets itself ([`HANDLED_OPTIONS`]). Lenient: malformed lines are skipped.
pub fn parse_ppd(ppd: &str) -> Vec<PrinterOption> {
    let mut out: Vec<PrinterOption> = Vec::new();
    let (mut group, mut group_key) = (String::new(), String::new());
    let mut open: Option<PrinterOption> = None;
    for line in ppd.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("*OpenGroup:") {
            let (k, l) = name_label(rest);
            (group_key, group) = (k.to_string(), ppd_label(l));
        } else if line.starts_with("*CloseGroup") {
            (group_key, group) = (String::new(), String::new());
        } else if let Some(rest) = line.strip_prefix("*OpenUI") {
            let Some((head, _kind)) = rest.trim().rsplit_once(':') else { continue };
            let (key, label) = name_label(head.trim().trim_start_matches('*'));
            open = is_ppd_keyword(key).then(|| PrinterOption {
                key: key.to_string(),
                label: ppd_label(label),
                group: group.clone(),
                choices: Vec::new(),
                default: String::new(),
            });
        } else if line.starts_with("*CloseUI") {
            if let Some(o) = open.take()
                && !o.choices.is_empty()
                && group_key != "InstallableOptions"
                && !HANDLED_OPTIONS.contains(&o.key.as_str())
                && out.len() < MAX_OPTIONS
            {
                out.push(o);
            }
        } else if let Some(o) = open.as_mut() {
            let Some(rest) = line.strip_prefix('*') else { continue };
            if let Some(value) = rest.strip_prefix("Default").and_then(|r| r.strip_prefix(o.key.as_str())).and_then(|r| r.strip_prefix(':')) {
                o.default = value.trim().to_string();
            } else if let Some(rest) = rest.strip_prefix(o.key.as_str()).and_then(|r| r.strip_prefix(' ')) {
                // `*InputSlot Tray2/Tray 2: "<< ... >>"`; the code after the colon is the driver's.
                let head = rest.split_once(':').map_or(rest, |(h, _)| h);
                let (choice, label) = name_label(head);
                if is_ppd_keyword(choice) && o.choices.len() < MAX_CHOICES && o.choices.iter().all(|(c, _)| c != choice) {
                    o.choices.push((choice.to_string(), ppd_label(label)));
                }
            }
        }
    }
    for o in &mut out {
        if !o.choices.iter().any(|(c, _)| *c == o.default) {
            o.default = o.choices.first().map(|(c, _)| c.clone()).unwrap_or_default();
        }
    }
    out
}

/// The current choice of each option in `lpoptions -p NAME -l` output (`Key/Label: a *b c`): the
/// queue's defaults, including the user's own (`~/.cups/lpoptions`).
pub fn parse_lpoptions(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter_map(|l| {
            let (head, choices) = l.split_once(':')?;
            let (key, _) = name_label(head);
            let current = choices.split_whitespace().find_map(|c| c.strip_prefix('*'))?;
            Some((key.to_string(), current.to_string()))
        })
        .collect()
}

/// Make each option's default the queue's current choice (`current`, from [`parse_lpoptions`]:
/// the queue's defaults with the user's own), skipping choices the driver doesn't offer.
///
/// On macOS the paper tray then starts with [`AUTO_SELECT`], as its default, which is what
/// [`lp_args`] sends for a job that names no tray. That is left out when the user's own defaults
/// name a different tray than the driver's default: `lp` adds that tray to every job, and it wins
/// over Auto Select. A user default naming the driver's own default tray can't be told apart from
/// no user default, so it shows as Auto Select although the job still goes to that tray.
pub fn apply_queue_defaults(options: &mut [PrinterOption], current: &[(String, String)]) {
    apply_queue_defaults_for(options, current, cfg!(target_os = "macos"));
}

/// [`apply_queue_defaults`] for Apple's CUPS or another, so tests cover both on any platform.
fn apply_queue_defaults_for(options: &mut [PrinterOption], current: &[(String, String)], apple: bool) {
    // CUPS matches option and choice names without regard to case; the PPD's spelling is kept.
    let driver_tray = options.iter().find(|o| o.key.eq_ignore_ascii_case(TRAY)).map(|o| o.default.clone());
    for (key, value) in current {
        if let Some(o) = options.iter_mut().find(|o| o.key.eq_ignore_ascii_case(key))
            && let Some(choice) = o.choices.iter().find(|(c, _)| c.eq_ignore_ascii_case(value)).map(|(c, _)| c.clone())
        {
            o.default = choice;
        }
    }
    if apple
        && let Some(tray) = options.iter_mut().find(|o| o.key.eq_ignore_ascii_case(TRAY))
        && driver_tray.as_ref() == Some(&tray.default)
    {
        tray.choices.insert(0, (AUTO_SELECT.to_string(), "Auto Select".to_string()));
        tray.default = AUTO_SELECT.to_string();
    }
}

/// A PPD's text: UTF-8, or ISO Latin-1 (the PPD default) when it isn't valid UTF-8.
pub fn ppd_text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// The driver's job options for a printer (CUPS: its PPD, with the queue's current defaults);
/// empty when it has none or on other platforms. Reads files and runs `lpoptions`, so call it
/// when the user asks, not every frame.
pub fn printer_options(printer: &str) -> Vec<PrinterOption> {
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    {
        // Queue names never contain `/`; anything else is not a queue and not a path to follow.
        if !is_ppd_keyword(printer) {
            return Vec::new();
        }
        const PPD_CAP: u64 = 16 << 20;
        let ppd = std::fs::File::open(format!("/etc/cups/ppd/{printer}.ppd")).ok().and_then(|f| {
            use std::io::Read as _;
            let mut bytes = Vec::new();
            f.take(PPD_CAP).read_to_end(&mut bytes).ok().map(|_| bytes)
        });
        let mut options = ppd.map(|b| parse_ppd(&ppd_text(&b))).unwrap_or_default();
        let current = std::process::Command::new("lpoptions")
            .args(["-p", printer, "-l"])
            .output()
            .map(|o| parse_lpoptions(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default();
        apply_queue_defaults(&mut options, &current);
        options
    }
    #[cfg(not(all(unix, not(target_arch = "wasm32"))))]
    {
        let _ = printer;
        Vec::new()
    }
}

/// Whether [`open_printer_preferences`] can show the driver's own settings window (Windows).
pub const HAS_PRINTER_PREFERENCES: bool = cfg!(windows);

/// Open the printer driver's Printing Preferences window (Windows: `printui.dll`). What the user
/// sets there is saved as that printer's defaults for this Windows user, which every job starts
/// from; the Print dialog's copies, two-sided, grayscale and paper still apply on top.
pub fn open_printer_preferences(printer: &str) -> Result<(), Error> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // printui takes the name in quotes; Windows printer names can't contain one anyway.
        if printer.is_empty() || printer.contains('"') {
            return Err(Error::Spool("not a printer name".into()));
        }
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let rundll = std::path::Path::new(&root).join("System32").join("rundll32.exe");
        std::process::Command::new(rundll)
            .raw_arg("printui.dll,PrintUIEntry")
            .raw_arg("/e")
            .raw_arg("/n")
            .raw_arg(format!("\"{printer}\""))
            .spawn()
            .map(|_| ())
            .map_err(|e| Error::Spool(format!("the printer's preferences could not be opened: {e}")))
    }
    #[cfg(not(windows))]
    {
        let _ = printer;
        Err(Error::Spool("printer preferences open only on Windows; use the printer's options instead".into()))
    }
}

/// `lpstat`, forced to print untranslated messages so [`parse_lpstat`] and [`parse_lpstat_e`] can
/// read them.
///
/// `LC_ALL`/`LANG=C` is enough on Linux. macOS CUPS ignores them and follows the user's
/// interface language (`AppleLanguages`) unless `SOFTWARE` is set, in which case it uses `LANG`.
fn lpstat_with(args: &[&str]) -> std::process::Command {
    let mut c = std::process::Command::new("lpstat");
    c.args(args).env("LC_ALL", "C").env("LANG", "C").env("SOFTWARE", "Craft");
    c
}

/// `lpstat -l -p -d`: the spooler's queues with their descriptions, and the default destination.
pub fn lpstat_command() -> std::process::Command {
    lpstat_with(&["-l", "-p", "-d"])
}

/// `lpstat -e`: every destination CUPS can print to, including driverless network printers no
/// permanent queue exists for (a queue is built only when a job needs one). GTK's and macOS's
/// print dialogs list them the same way. CUPS ≥ 1.7 (2013).
///
/// Gated like its only caller, `printers`' unix block: off unix this is dead code, and the
/// Windows clippy gate builds with `-D warnings`.
#[cfg(all(unix, not(target_arch = "wasm32")))]
fn lpstat_e_command() -> std::process::Command {
    lpstat_with(&["-e"])
}

/// How long the printer list waits for `lpstat -l -p -d`. It reads the scheduler's own queues, so
/// it answers at once unless `cupsd` itself has stopped answering (storytold/pdfcraft#6761, where
/// macOS's scheduler had stopped serving its local socket and the Print dialog looked for printers
/// forever).
#[cfg(all(unix, not(target_arch = "wasm32")))]
const QUEUES_LIMIT: std::time::Duration = std::time::Duration::from_secs(15);
/// How long the printer list waits for `lpstat -e`, which also browses the network for driverless
/// printers. Past it the list has the queues without them.
#[cfg(all(unix, not(target_arch = "wasm32")))]
const DISCOVERY_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

/// The printers the system knows (empty when there are none or no spooler): its queues, then the
/// driverless destinations CUPS can print to without one. On CUPS neither question may take more
/// than [`QUEUES_LIMIT`] and [`DISCOVERY_LIMIT`]: a scheduler that doesn't answer gives an empty
/// list rather than a Print dialog that waits forever.
pub fn printers() -> Vec<Printer> {
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    {
        printers_via(&mut lpstat_command(), QUEUES_LIMIT, &mut lpstat_e_command(), DISCOVERY_LIMIT)
    }
    #[cfg(windows)]
    {
        windows::printers()
    }
    #[cfg(not(any(windows, all(unix, not(target_arch = "wasm32")))))]
    {
        Vec::new()
    }
}

/// [`printers`] with the two `lpstat` commands and their limits supplied, so tests can stand in a
/// command that hangs.
#[cfg(all(unix, not(target_arch = "wasm32")))]
fn printers_via(
    queues: &mut std::process::Command,
    queues_limit: std::time::Duration,
    available: &mut std::process::Command,
    available_limit: std::time::Duration,
) -> Vec<Printer> {
    // Exits 1 with only driverless printers ("No destinations added"); `-e` still finds them, so
    // the exit status isn't checked.
    let queues = match output_within(queues, queues_limit) {
        Ok(out) => String::from_utf8_lossy(&out).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // A Flatpak needs lpstat/lp bundled plus the CUPS socket and Avahi (see README).
            log::warn!("no printers: lpstat could not run ({e}); install the CUPS client tools");
            return Vec::new();
        }
        Err(e) => {
            log::warn!("no printers: the CUPS scheduler did not list its queues ({e}); is cupsd running and answering?");
            return Vec::new();
        }
    };
    // A spooler without `-e`, or one whose discovery doesn't answer in time, only loses the
    // driverless names.
    let available = match output_within(available, available_limit) {
        Ok(out) => Some(String::from_utf8_lossy(&out).into_owned()),
        Err(e) => {
            log::info!("lpstat -e gave no driverless printers ({e})");
            None
        }
    };
    printers_parsed(&queues, available.as_deref())
}

/// The most of a command's output that is read: far more than any `lpstat` listing.
#[cfg(all(unix, not(target_arch = "wasm32")))]
const OUTPUT_CAP: u64 = 4 << 20;

/// Run `command` and collect its standard output, giving it `limit`: a command still running
/// then is killed and reaped, and the error is `TimedOut`. Standard input and error are not
/// connected. The exit status is not checked, as `Command::output` leaves it to the caller.
#[cfg(all(unix, not(target_arch = "wasm32")))]
fn output_within(command: &mut std::process::Command, limit: std::time::Duration) -> std::io::Result<Vec<u8>> {
    run_within(command, limit).map(|(_, out)| out)
}

/// [`output_within`], with whether the command exited successfully.
#[cfg(all(unix, not(target_arch = "wasm32")))]
fn run_within(command: &mut std::process::Command, limit: std::time::Duration) -> std::io::Result<(bool, Vec<u8>)> {
    use std::io::Read as _;
    use std::process::Stdio;
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let stop = |child: &mut std::process::Child| {
        let _ = child.kill();
        let _ = child.wait();
    };
    let Some(mut stdout) = child.stdout.take() else {
        stop(&mut child);
        return Err(std::io::Error::other("the command's output could not be read"));
    };
    // Read on a thread of its own, so a full pipe never holds the command while the deadline is
    // kept here. Past the cap the rest is drained and dropped, so the command still finishes.
    // The output comes back over a channel rather than through `join`: a process the command
    // started can keep the pipe open after the command itself has exited or been killed, and the
    // wait for the output must end at the deadline too. Such a reader is left to finish on its
    // own when that process closes the pipe.
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = std::thread::Builder::new().name("command output".into()).spawn(move || {
        let mut out = Vec::new();
        let read = (&mut stdout).take(OUTPUT_CAP).read_to_end(&mut out);
        let _ = std::io::copy(&mut stdout, &mut std::io::sink());
        let _ = tx.send(read.map(|_| out));
    });
    if let Err(e) = reader {
        stop(&mut child);
        return Err(e);
    }
    let timed_out = || std::io::Error::new(std::io::ErrorKind::TimedOut, format!("the command did not answer within {limit:?}"));
    let deadline = std::time::Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // A moment's grace, so output written just before an exit at the deadline counts.
                let left = deadline.saturating_duration_since(std::time::Instant::now()).max(std::time::Duration::from_millis(100));
                return match rx.recv_timeout(left) {
                    Ok(read) => read.map(|out| (status.success(), out)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(timed_out()),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(std::io::Error::other("the command's output was lost")),
                };
            }
            Ok(None) if std::time::Instant::now() >= deadline => {
                stop(&mut child);
                return Err(timed_out());
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
            Err(e) => {
                stop(&mut child);
                return Err(e);
            }
        }
    }
}

/// Where a job stands in the system's print queue (CUPS), as the queue tells it. Read back after
/// the queue accepted the job: none of these says that paper came out of the printer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueState {
    /// Waiting its turn in the queue (a paused or busy printer keeps it here).
    Waiting,
    /// Held in the queue until someone releases it (a hold time, authentication, an operator).
    Held,
    /// Being sent to the printer now.
    Printing,
    /// The queue has finished with it: sent to the printer, or cancelled or stopped there.
    /// [`QueuedJob::reasons`] can say which; CUPS does not always.
    Finished,
    /// The queue no longer lists it: its history was cleared, or the job was never there.
    NotListed,
}

impl QueueState {
    /// The state's name for tools and logs.
    pub fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Held => "held",
            Self::Printing => "printing",
            Self::Finished => "finished",
            Self::NotListed => "not_listed",
        }
    }
}

/// A job as the system's print queue reports it ([`queued_job`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedJob {
    /// The queue's own name for the job, such as `Office-42`.
    pub id: String,
    pub state: QueueState,
    /// The queue's latest message about the job (`printing page 1`), often empty.
    pub message: String,
    /// The queue's reasons for the job's state, as IPP keywords (`job-printing`,
    /// `job-canceled-by-user`, `job-hold-until-specified`).
    pub reasons: Vec<String>,
}

/// The longest message kept from the queue, in characters.
const MAX_QUEUE_MESSAGE: usize = 256;
/// The most reasons kept for one job.
const MAX_QUEUE_REASONS: usize = 16;

/// The job's name in the queue from the answer `lp` gave when it took the job: `Office-42` from
/// `request id is Office-42 (1 file(s))`. `printer` is the queue the job went to, when the job
/// named one; the answer's wording may be translated, so the name is found by its form
/// (`<queue>-<number>`), not by the words around it.
pub fn request_id(answer: &str, printer: Option<&str>) -> Option<String> {
    let digits = |rest: &str| rest.bytes().take_while(u8::is_ascii_digit).count();
    match printer {
        // The queue's own name, then `-` and the job's number, wherever the words put it.
        Some(queue) if !queue.is_empty() => {
            let prefix = format!("{queue}-");
            answer.match_indices(&prefix).find_map(|(at, _)| {
                let before = answer.get(..at).and_then(|b| b.chars().next_back());
                let rest = answer.get(at + prefix.len()..)?;
                let n = digits(rest);
                let after = rest.get(n..).and_then(|a| a.chars().next());
                let bounded = |c: Option<char>| c.is_none_or(|c| !(c.is_alphanumeric() || "-_.@".contains(c)));
                (n > 0 && bounded(before) && bounded(after)).then(|| format!("{prefix}{}", rest.get(..n).unwrap_or_default()))
            })
        }
        // No queue named: the first word of that form, in ASCII queue-name characters.
        _ => answer
            .split(|c: char| !(c.is_ascii_alphanumeric() || "-_.@".contains(c)))
            .find(|w| w.rsplit_once('-').is_some_and(|(queue, number)| !queue.is_empty() && !number.is_empty() && digits(number) == number.len()))
            .map(str::to_string),
    }
}

/// Parse `lpstat -l -o` output: each job's name, latest message and reasons (its `Status:` and
/// `Alerts:` lines), in the order listed.
pub fn parse_lpstat_jobs(out: &str) -> Vec<(String, String, Vec<String>)> {
    let mut jobs: Vec<(String, String, Vec<String>)> = Vec::new();
    for line in out.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if !line.starts_with(char::is_whitespace) {
            if let Some(id) = line.split_whitespace().next() {
                jobs.push((id.to_string(), String::new(), Vec::new()));
            }
            continue;
        }
        let Some(job) = jobs.last_mut() else { continue };
        let detail = line.trim_start();
        if let Some(message) = detail.strip_prefix("Status:") {
            job.1 = message.trim().chars().take(MAX_QUEUE_MESSAGE).collect();
        } else if let Some(reasons) = detail.strip_prefix("Alerts:") {
            job.2 = reasons.split_whitespace().filter(|r| *r != "none").take(MAX_QUEUE_REASONS).map(str::to_string).collect();
        }
    }
    jobs
}

/// The job's state from the listing it was found in (`finished`: the completed jobs) and its
/// reasons.
fn queue_state(finished: bool, reasons: &[String]) -> QueueState {
    if finished {
        QueueState::Finished
    } else if reasons.iter().any(|r| r == "job-printing") {
        QueueState::Printing
    } else if reasons.iter().any(|r| r.contains("hold") || r.contains("held")) {
        QueueState::Held
    } else {
        QueueState::Waiting
    }
}

/// How long each look at the queue may take: it reads the scheduler's own records.
#[cfg(all(unix, not(target_arch = "wasm32")))]
const QUEUED_JOB_LIMIT: std::time::Duration = std::time::Duration::from_secs(15);

/// Read the job named `id` ([`request_id`]) back from the system's print queue: whether it is
/// still waiting, held or printing there, or the queue has finished with it. On CUPS this asks
/// `lpstat` for the queue's jobs not yet completed, then its completed ones; each look may take
/// [`QUEUED_JOB_LIMIT`]. Windows' queue can't be read back yet.
pub fn queued_job(id: &str) -> Result<QueuedJob, Error> {
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    {
        let queue = id.rsplit_once('-').map_or(id, |(queue, _)| queue);
        queued_job_via(
            id,
            &mut lpstat_with(&["-W", "not-completed", "-l", "-o", queue]),
            &mut lpstat_with(&["-W", "completed", "-l", "-o", queue]),
            QUEUED_JOB_LIMIT,
        )
    }
    #[cfg(not(all(unix, not(target_arch = "wasm32"))))]
    {
        let _ = id;
        Err(Error::Spool("the print queue can't be read back on this platform yet".into()))
    }
}

/// [`queued_job`] with the two `lpstat` commands and their limit supplied, so tests can stand in
/// for them.
#[cfg(all(unix, not(target_arch = "wasm32")))]
fn queued_job_via(
    id: &str,
    not_completed: &mut std::process::Command,
    completed: &mut std::process::Command,
    limit: std::time::Duration,
) -> Result<QueuedJob, Error> {
    let unread = |e: std::io::Error| Error::Spool(format!("the print queue could not be read: {e}"));
    for (finished, command) in [(false, not_completed), (true, completed)] {
        let (answered, out) = run_within(command, limit).map_err(unread)?;
        let jobs = parse_lpstat_jobs(&String::from_utf8_lossy(&out));
        if let Some((_, message, reasons)) = jobs.into_iter().find(|(job, _, _)| job == id) {
            return Ok(QueuedJob { id: id.to_string(), state: queue_state(finished, &reasons), message, reasons });
        }
        // A listing that failed (an unknown queue, a scheduler that isn't running) says nothing
        // about the job: it is not read as an empty queue.
        if !answered {
            return Err(Error::Spool("the print queue could not be read: lpstat reported an error".into()));
        }
    }
    Ok(QueuedJob { id: id.to_string(), state: QueueState::NotListed, message: String::new(), reasons: Vec::new() })
}

/// Whether a printer's queue takes jobs now, as the system's print queue (CUPS) tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrinterState {
    /// Ready for the next job.
    Idle,
    /// Sending a job to the printer now.
    Printing,
    /// Stopped (paused) in the queue: jobs wait there until someone starts the printer again.
    Stopped,
}

impl PrinterState {
    /// The state's name for tools and logs.
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Printing => "printing",
            Self::Stopped => "stopped",
        }
    }
}

/// A printer as the system's print queue reports it ([`printer_statuses`]). This is the queue's
/// view: an idle queue can still lead to a printer that is switched off or out of paper, which
/// only [`PrinterStatus::reasons`] may say (`offline-report`, `media-empty-error`), and only when
/// the printer tells CUPS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrinterStatus {
    /// The destination name, as in [`Printer::name`].
    pub name: String,
    pub state: PrinterState,
    /// The queue's latest message about the printer (`Paused`, `printing page 1`, the reason
    /// someone gave for stopping it), often empty.
    pub message: String,
    /// The printer's state reasons, as IPP keywords (`paused`, `offline-report`,
    /// `media-empty-warning`).
    pub reasons: Vec<String>,
}

/// Parse `lpstat -l -p` output: each printer's state, its message (the indented line under its
/// first line, before the details) and its reasons (its `Alerts:` line). A printer whose first
/// line reads in no known way is left out rather than guessed at.
pub fn parse_lpstat_status(out: &str) -> Vec<PrinterStatus> {
    let mut list: Vec<PrinterStatus> = Vec::new();
    // Whether the current printer's details have begun: its message comes before them.
    let mut details = true;
    for line in out.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(rest) = line.strip_prefix("printer ") {
            let mut words = rest.split_whitespace();
            let (name, state) = (words.next(), words.next());
            let state = match state {
                Some("is") => Some(PrinterState::Idle),
                Some("now") => Some(PrinterState::Printing),
                Some("disabled") => Some(PrinterState::Stopped),
                _ => None,
            };
            details = true;
            if let (Some(name), Some(state)) = (name, state) {
                list.push(PrinterStatus { name: name.to_string(), state, message: String::new(), reasons: Vec::new() });
                details = false;
            }
            continue;
        }
        if !line.starts_with(char::is_whitespace) {
            details = true;
            continue;
        }
        let Some(printer) = list.last_mut() else { continue };
        let detail = line.trim_start();
        if let Some(reasons) = detail.strip_prefix("Alerts:") {
            printer.reasons = reasons.split_whitespace().filter(|r| *r != "none").take(MAX_QUEUE_REASONS).map(str::to_string).collect();
            details = true;
        } else if detail.starts_with("Form mounted:") || detail.starts_with("Description:") {
            details = true;
        } else if !details {
            printer.message = detail.chars().take(MAX_QUEUE_MESSAGE).collect();
            details = true;
        }
    }
    list
}

/// How long the look at the printers' states may take: it reads the scheduler's own records.
#[cfg(all(unix, not(target_arch = "wasm32")))]
const PRINTER_STATUS_LIMIT: std::time::Duration = std::time::Duration::from_secs(15);

/// Every printer's state as the system's print queue tells it now: idle, printing or stopped,
/// with the queue's message and reasons. On CUPS this asks `lpstat -l -p`, which may take
/// [`PRINTER_STATUS_LIMIT`]. Windows' printer states can't be read yet.
pub fn printer_statuses() -> Result<Vec<PrinterStatus>, Error> {
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    {
        printer_statuses_via(&mut lpstat_with(&["-l", "-p"]), PRINTER_STATUS_LIMIT)
    }
    #[cfg(not(all(unix, not(target_arch = "wasm32"))))]
    {
        Err(Error::Spool("the printers' states can't be read on this platform yet".into()))
    }
}

/// [`printer_statuses`] with the `lpstat` command and its limit supplied, so tests can stand in
/// for it.
#[cfg(all(unix, not(target_arch = "wasm32")))]
fn printer_statuses_via(command: &mut std::process::Command, limit: std::time::Duration) -> Result<Vec<PrinterStatus>, Error> {
    let (answered, out) = run_within(command, limit).map_err(|e| Error::Spool(format!("the printers' states could not be read: {e}")))?;
    // A listing that failed (a scheduler that isn't running) says nothing about any printer.
    if !answered {
        return Err(Error::Spool("the printers' states could not be read: lpstat reported an error".into()));
    }
    Ok(parse_lpstat_status(&String::from_utf8_lossy(&out)))
}

#[cfg(all(test, unix, not(target_arch = "wasm32")))]
mod lpstat_limits {
    use super::*;
    use std::process::Command;
    use std::time::{Duration, Instant};

    fn sh(script: &str) -> Command {
        let mut c = Command::new("sh");
        c.args(["-c", script]);
        c
    }

    /// `lpstat -W … -l -o Office` as CUPS 2.4 prints it, taken from a real scheduler: a job
    /// printing, one held, one waiting; and the completed ones.
    const NOT_COMPLETED: &str = "Office-5                root              1024   Tue Dec 15 20:50:01 2026\n\tStatus: printing page 1\n\tAlerts: job-printing\n\tqueued for Office\nOffice-3                root              1024   Tue Dec 15 20:49:40 2026\n\tAlerts: job-hold-until-specified\n\tqueued for Office\nOffice-7                root              1024   Tue Dec 15 20:52:00 2026\n\tAlerts: none\n\tqueued for Office\n";
    const COMPLETED: &str = "Office-6                root              1024   Tue Dec 15 20:50:29 2026\n\tStatus: \n\tAlerts: job-canceled-by-user\n\tqueued for Office\nOffice-1                root              1024   Tue Dec 15 20:49:40 2026\n\tStatus: \n\tAlerts: processing-to-stop-point\n\tqueued for Office\n";

    fn printed(text: &str) -> Command {
        let mut c = sh("printf '%s' \"$LISTING\"");
        c.env("LISTING", text);
        c
    }

    /// `lpstat -l -p` as CUPS 2.4 prints it, taken from a real scheduler: a printer stopped with
    /// a reason, one printing, one idle with an alert, one stopped with none given (cut short
    /// after their reasons).
    const PRINTERS: &str = "printer Lab disabled since Thu Dec 17 04:45:11 2026 -\n\tPaper jam in tray 2\n\tForm mounted:\n\tContent types: any\n\tPrinter types: unknown\n\tDescription: Lab\n\tAlerts: paused\n\tLocation: \n\tUsers allowed:\n\t\t(all)\nprinter Slow now printing Slow-9.  enabled since Thu Dec 17 04:45:15 2026\n\tprinting page 1\n\tForm mounted:\n\tDescription: Slow\n\tAlerts: none\nprinter Office is idle.  enabled since Tue Dec 15 20:49:48 2026\n\tForm mounted:\n\tContent types: any\n\tDescription: Office laser\n\tAlerts: media-empty-warning\n\tLocation: \nprinter Old disabled since Thu Dec 17 04:45:16 2026 -\n\tPaused\n\tForm mounted:\n\tDescription: Old\n\tAlerts: paused\n";

    #[test]
    fn each_printers_state_is_read_from_the_queue() {
        let read = printer_statuses_via(&mut printed(PRINTERS), Duration::from_secs(10)).unwrap();
        let got: Vec<_> = read.iter().map(|p| (p.name.as_str(), p.state, p.message.as_str(), p.reasons.join(" "))).collect();
        assert_eq!(
            got,
            vec![
                ("Lab", PrinterState::Stopped, "Paper jam in tray 2", "paused".to_string()),
                ("Slow", PrinterState::Printing, "printing page 1", String::new()),
                ("Office", PrinterState::Idle, "", "media-empty-warning".to_string()),
                ("Old", PrinterState::Stopped, "Paused", "paused".to_string()),
            ]
        );
        // Without the details (`lpstat -p`) the message is still the line under the first.
        let short = parse_lpstat_status(
            "printer Lab disabled since Thu Dec 17 04:45:11 2026 -\n\tPaper jam in tray 2\nprinter Office is idle.  enabled since Tue\n",
        );
        assert_eq!(
            short.iter().map(|p| (p.state, p.message.as_str())).collect::<Vec<_>>(),
            [(PrinterState::Stopped, "Paper jam in tray 2"), (PrinterState::Idle, "")]
        );
        // A first line that reads in no known way is left out, not taken for idle.
        assert!(parse_lpstat_status("printer Lab est en pause\n\tPaused\n").is_empty());
        // A scheduler that isn't running is an error, not a list with no printers.
        let failed = printer_statuses_via(&mut sh("echo 'lpstat: Scheduler is not running.' >&2; exit 1"), Duration::from_secs(10));
        assert!(matches!(failed, Err(Error::Spool(ref m)) if m.contains("could not be read")), "{failed:?}");
    }

    #[test]
    fn a_job_is_read_back_from_the_queue_by_its_name() {
        let read = |id: &str| queued_job_via(id, &mut printed(NOT_COMPLETED), &mut printed(COMPLETED), Duration::from_secs(10));
        let printing = read("Office-5").unwrap();
        assert_eq!(
            (printing.state, printing.message.as_str(), printing.reasons.clone()),
            (QueueState::Printing, "printing page 1", vec!["job-printing".to_string()])
        );
        assert_eq!(read("Office-3").map(|j| j.state), Ok(QueueState::Held));
        let waiting = read("Office-7").unwrap();
        assert_eq!((waiting.state, waiting.reasons.len()), (QueueState::Waiting, 0), "\"none\" is no reason");
        // Completed: finished, with CUPS's reason when it gives one; never "printed".
        let cancelled = read("Office-6").unwrap();
        assert_eq!((cancelled.state, cancelled.reasons.clone()), (QueueState::Finished, vec!["job-canceled-by-user".to_string()]));
        assert_eq!(read("Office-1").map(|j| j.state), Ok(QueueState::Finished));
        assert_eq!(read("Office-99").map(|j| j.state), Ok(QueueState::NotListed), "history cleared");
        // A name that only starts like another job's is not that job.
        assert_eq!(read("Office-").map(|j| j.state), Ok(QueueState::NotListed));
    }

    #[test]
    fn a_listing_that_fails_is_an_error_not_an_empty_queue() {
        // As CUPS answers for a queue it doesn't know: an error on stderr, exit status 1, no listing.
        let failing = || sh("echo 'lpstat: Invalid destination name in list \"Office\".' >&2; exit 1");
        let read = queued_job_via("Office-5", &mut failing(), &mut printed(COMPLETED), Duration::from_secs(10));
        assert!(read.is_err_and(|e| e.to_string().contains("the print queue could not be read")));
        // The completed listing failing too, after the job wasn't among those still in the queue.
        let read = queued_job_via("Office-6", &mut printed(NOT_COMPLETED), &mut failing(), Duration::from_secs(10));
        assert!(read.is_err_and(|e| e.to_string().contains("the print queue could not be read")));
        // A job found in a listing is still read, and a job in neither listing is not listed.
        let found = queued_job_via("Office-6", &mut printed(NOT_COMPLETED), &mut printed(COMPLETED), Duration::from_secs(10));
        assert_eq!(found.map(|j| j.state), Ok(QueueState::Finished));
    }

    #[test]
    fn a_queue_that_never_answers_is_an_error_in_time() {
        let started = Instant::now();
        let read = queued_job_via("Office-5", &mut sh("sleep 30"), &mut printed(COMPLETED), Duration::from_millis(300));
        assert!(read.is_err_and(|e| e.to_string().contains("the print queue could not be read")));
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    }

    #[test]
    fn the_job_name_comes_from_lps_answer_in_any_wording() {
        assert_eq!(request_id("request id is Office-42 (1 file(s))", Some("Office")), Some("Office-42".into()));
        assert_eq!(request_id("request id is Office-42 (1 file(s))", None), Some("Office-42".into()));
        assert_eq!(request_id("要求 ID 為 Front_Desk.2F-7（1 個檔案）", Some("Front_Desk.2F")), Some("Front_Desk.2F-7".into()), "translated");
        assert_eq!(request_id("request id is Lobby-42 (1 file(s))", Some("Office")), None, "another queue's job is not this one");
        assert_eq!(request_id("spooled 3 sheet(s)", None), None, "Windows names no job");
        assert_eq!(request_id("", None), None);
        // Messages and reasons are capped, CRLF is dropped, lines before any job are ignored.
        let long = format!("\tStatus: stray\nA-1 x\r\n\tStatus: {}\r\n\tAlerts: {}\r\n", "m".repeat(1000), "r ".repeat(100));
        let jobs = parse_lpstat_jobs(&long);
        assert_eq!(jobs.len(), 1);
        assert_eq!((jobs[0].1.chars().count(), jobs[0].2.len()), (MAX_QUEUE_MESSAGE, MAX_QUEUE_REASONS));
    }

    /// storytold/pdfcraft#6761: a scheduler that never answers gives an empty list in time.
    #[test]
    fn a_scheduler_that_never_answers_gives_no_printers_in_time() {
        let started = Instant::now();
        let found = printers_via(&mut sh("sleep 30"), Duration::from_millis(300), &mut sh("sleep 30"), Duration::from_millis(300));
        assert!(found.is_empty());
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    }

    /// Discovery that hangs only loses the driverless printers; the queues are listed.
    #[test]
    fn discovery_that_hangs_keeps_the_queues() {
        let mut queues =
            sh("printf 'printer Office_Laser is idle.  enabled since Mon\\n\\tDescription: Office\\nsystem default destination: Office_Laser\\n'");
        let started = Instant::now();
        let found = printers_via(&mut queues, Duration::from_secs(5), &mut sh("sleep 30"), Duration::from_millis(300));
        assert_eq!(found.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Office_Laser"]);
        assert!(found[0].default);
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    }

    /// A command that isn't there is no printers, at once.
    #[test]
    fn no_lpstat_is_no_printers() {
        let found = printers_via(&mut Command::new("craft-print-no-such-lpstat"), Duration::from_secs(5), &mut sh("true"), Duration::from_secs(5));
        assert!(found.is_empty());
    }
}

/// The printers the system knows, without asking their drivers anything: [`printers`] with
/// `two_sided` unknown. On Windows [`printers`] reads each driver's PrintCapabilities, which can
/// wait on the device (a networked printer in power save), so a Print dialog that only needs
/// names lists them from this without that wait. Submission still checks the job's options with
/// the driver. Elsewhere it is [`printers`], whose `two_sided` is already unknown.
pub fn printer_queues() -> Vec<Printer> {
    #[cfg(windows)]
    {
        windows::printer_queues()
    }
    #[cfg(not(windows))]
    {
        printers()
    }
}

/// Whether `printer`'s driver takes two-sided settings, read for that one printer: the answer
/// [`printers`] gives for it, without asking every other driver too. On Windows that is its
/// PrintCapabilities; `None` when they can't be read or no queue has that name. Elsewhere `None`,
/// as [`printers`] reports. It can wait on the device, so a Print dialog listing from
/// [`printer_queues`] asks it for the printer picked, off the UI thread.
pub fn two_sided(printer: &str) -> Option<bool> {
    #[cfg(windows)]
    {
        windows::two_sided_named(printer)
    }
    #[cfg(not(windows))]
    {
        let _ = printer;
        None
    }
}

/// Whether `printer`'s driver renders XPS itself: on Windows, `Some(true)` for v4 drivers and v3
/// drivers with an XPS rendering filter, `Some(false)` for GDI drivers, which the XPS print API
/// reaches through Windows' XPS-to-GDI conversion. A page with transparency can come out wrong or
/// fail to print there (storytold/pdfcraft#6155, #5838, #5940), so an app may flatten it first.
/// `None` when it can't be read or no queue has that name, and on other systems.
pub fn xps_driver(printer: &str) -> Option<bool> {
    #[cfg(windows)]
    {
        windows::xps_driver_named(printer)
    }
    #[cfg(not(windows))]
    {
        let _ = printer;
        None
    }
}

/// Whether `printer` prints in colour (PSG patch): `Some(false)` for a black-and-white printer,
/// `None` when it can't be told or no queue has that name. On Windows that is its driver's
/// PrintCapabilities: a colour option besides Monochrome and Grayscale. On CUPS it is the queue's
/// `printer-type` colour bit as `lpoptions -p` reports it (from the PPD's `ColorDevice`, or the
/// printer's IPP `color-supported`), read within [`COLOUR_LIMIT`]. It can wait on the device or
/// the scheduler, so a Print dialog asks it for the printer picked, off the UI thread.
pub fn colour(printer: &str) -> Option<bool> {
    #[cfg(windows)]
    {
        windows::colour_named(printer)
    }
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    {
        // Queue names never contain `/` or `=`; anything else is not a queue to ask about.
        if !is_ppd_keyword(printer) {
            return None;
        }
        let mut command = std::process::Command::new("lpoptions");
        command.args(["-p", printer]).env("LC_ALL", "C").env("LANG", "C");
        match run_within(&mut command, COLOUR_LIMIT) {
            Ok((true, out)) => parse_lpoptions_colour(&String::from_utf8_lossy(&out)),
            _ => None,
        }
    }
    #[cfg(not(any(windows, all(unix, not(target_arch = "wasm32")))))]
    {
        let _ = printer;
        None
    }
}

/// How long [`colour`] waits for `lpoptions` on CUPS.
#[cfg(all(unix, not(target_arch = "wasm32")))]
pub const COLOUR_LIMIT: std::time::Duration = std::time::Duration::from_secs(15);

/// CUPS' `printer-type` bit for a colour printer (`CUPS_PRINTER_COLOR`, cups.h).
const CUPS_PRINTER_COLOR: u64 = 0x0008;

/// Whether the destination `lpoptions -p <printer>` describes prints in colour, from its
/// `printer-type` (PSG patch): `None` when the answer has no readable `printer-type`. The answer
/// is one line of `name=value` pairs, a value with spaces in quotes; only a whole `printer-type`
/// name counts, never the words inside another option's quoted value.
pub fn parse_lpoptions_colour(out: &str) -> Option<bool> {
    // An answer is a few hundred bytes; a longer one is read only as far as this.
    const MAX: usize = 64 * 1024;
    let mut type_value = None;
    let mut token = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut finish = |token: &mut String| {
        if let Some(v) = token.strip_prefix("printer-type=") {
            type_value = Some(v.to_string());
        }
        token.clear();
    };
    for c in out.chars().take(MAX) {
        if escaped {
            token.push(c);
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                token.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c.is_whitespace() {
            finish(&mut token);
        } else if token.len() < 256 {
            token.push(c);
        }
    }
    finish(&mut token);
    let value = type_value?;
    let bits = match value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok()?,
        None => value.parse::<u64>().ok()?,
    };
    Some(bits & CUPS_PRINTER_COLOR != 0)
}

/// The Print dialog's printers from lpstat's two answers: the spooler's queues (`-p -d`), then
/// the driverless destinations of `available` (`-e`) that have no queue — CUPS builds a temporary
/// queue when `lp` sends them a job. Each destination once, queues first; the default still comes
/// from `-d`, so a driverless default keeps its marker. `None` when the spooler doesn't know `-e`
/// (CUPS < 1.7, 2013), which loses only the driverless names.
pub fn printers_parsed(queues: &str, available: Option<&str>) -> Vec<Printer> {
    let mut printers = parse_lpstat(queues);
    let default = default_destination(queues);
    if let Some(names) = available {
        let mut seen: std::collections::HashSet<String> = printers.iter().map(|p| p.name.clone()).collect();
        for name in parse_lpstat_e(names) {
            if seen.insert(name.clone()) {
                printers.push(Printer { default: default == Some(name.as_str()), name, description: String::new(), two_sided: None });
            }
        }
    }
    printers
}

/// The Print dialog's printers from the Windows spooler's queues (name, and whether the driver
/// takes two-sided settings when that is known): sorted by name, each once, the default marked
/// when it is one of them.
#[cfg(any(test, windows))]
pub(crate) fn printer_list(queues: impl IntoIterator<Item = (String, Option<bool>)>, default: Option<&str>) -> Vec<Printer> {
    let mut queues: Vec<(String, Option<bool>)> = queues.into_iter().filter(|(n, _)| !n.trim().is_empty()).collect();
    queues.sort_by(|a, b| a.0.cmp(&b.0));
    queues.dedup_by(|a, b| a.0 == b.0);
    queues
        .into_iter()
        .map(|(name, two_sided)| Printer { default: default == Some(name.as_str()), name, description: String::new(), two_sided })
        .collect()
}

/// A printer list in the text form craft-print's former PowerShell backend printed: one per line,
/// `*` before the system default, followed by a tab and 2/1 for duplex support. The first `*`
/// wins when a broken spooler marks more than one. [`printers`] no longer uses it; it stays for
/// callers that parse lists in this form.
pub fn parse_windows_printers(out: &str) -> Vec<Printer> {
    let mut printers: Vec<Printer> = out
        .lines()
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .filter(|l| !l.is_empty())
        .map(|l| {
            let (l, two_sided) = match l.rsplit_once('\t') {
                Some((name, "2")) => (name, Some(true)),
                Some((name, "1")) => (name, Some(false)),
                _ => (l, None),
            };
            match l.strip_prefix('*') {
                Some(name) => Printer { name: name.to_string(), description: String::new(), default: true, two_sided },
                None => Printer { name: l.to_string(), description: String::new(), default: false, two_sided },
            }
        })
        .collect();
    let mut seen_default = false;
    for p in &mut printers {
        if p.default {
            p.default = !seen_default;
            seen_default = true;
        }
    }
    printers
}

/// Stops a print job before anything reaches the spooler, from any thread. One token per job:
/// pass it to [`submit_cancellable`] and keep a clone to cancel with.
///
/// On Windows a job first asks the printer's driver for its capabilities, and a networked
/// printer in power save can hold that query for a long time; a driver call can't be
/// interrupted, but a job cancelled meanwhile is never sent when the call returns.
#[derive(Clone, Debug, Default)]
pub struct Cancel(std::sync::Arc<std::sync::atomic::AtomicU8>, std::sync::Arc<std::sync::OnceLock<std::time::Instant>>, Option<std::time::Duration>);

const PENDING: u8 = 0;
const CANCELLED: u8 = 1;
const SENDING: u8 = 2;
const TIMED_OUT: u8 = 3;
const CANCELLED_MESSAGE: &str = "the print job was cancelled before anything was sent to the printer";

/// Why a job that waited `limit` for the spooler and the printer's driver was stopped.
pub fn wait_limit_message(limit: std::time::Duration) -> String {
    let minutes = limit.as_secs().div_ceil(60).max(1);
    let wait = if minutes == 1 { "1 minute".to_string() } else { format!("{minutes} minutes") };
    format!(
        "the printer's driver did not answer within {wait}, so the job was stopped and nothing was sent; check that the printer is on and awake, then print again"
    )
}

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }

    /// A token whose job may wait `limit` for the spooler and the printer's driver
    /// ([`Cancel::start_waiting`]). A job still waiting then is stopped, whether or not anyone
    /// looks ([`Cancel::expire`]): once the driver answers it is never sent, and its submission
    /// fails with [`wait_limit_message`].
    pub fn with_wait_limit(limit: std::time::Duration) -> Self {
        Self(Default::default(), Default::default(), Some(limit))
    }

    /// Cancels the job unless it has started reaching the spooler. `true`: it will never be sent
    /// (its submission returns an error instead). `false`: it was already being sent, which
    /// completes as usual; a job already in the spooler is cancelled from the system's queue.
    pub fn cancel(&self) -> bool {
        use std::sync::atomic::Ordering::{AcqRel, Acquire};
        match self.0.compare_exchange(PENDING, CANCELLED, AcqRel, Acquire) {
            Ok(_) => true,
            Err(state) => state == CANCELLED || state == TIMED_OUT,
        }
    }

    /// Whether [`Cancel::cancel`] stopped the job: it is never sent.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire) == CANCELLED
    }

    /// Whether the job has started reaching the spooler: too late to cancel it here.
    pub fn is_sending(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire) == SENDING
    }

    /// Whether the job was stopped for waiting past its limit ([`Cancel::with_wait_limit`]): it
    /// is never sent. A job someone cancelled first stays cancelled.
    pub fn is_timed_out(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire) == TIMED_OUT
    }

    /// Start the job's wait for the spooler and the printer's driver, once: the submission
    /// functions call this when they begin, and a caller can call it earlier to count from then
    /// (before its own driver questions, or a lock that another job's driver call holds). Not in
    /// a browser, which has neither a spooler nor a clock to count with.
    pub fn start_waiting(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = self.1.set(std::time::Instant::now());
    }

    /// When the job began to wait for the spooler and the printer's driver ([`Cancel::start_waiting`]),
    /// if it has. A driver call can't be interrupted, so a caller that gives up on a job waiting
    /// too long cancels it: it is then never sent, whenever the driver answers.
    pub fn waiting_since(&self) -> Option<std::time::Instant> {
        self.1.get().copied()
    }

    /// Stop the job if it is still waiting past its limit; `true` when it is stopped for that,
    /// now or before. A job cancelled, or already being sent, is left as it is.
    pub fn expire(&self) -> bool {
        use std::sync::atomic::Ordering::{AcqRel, Acquire};
        let waited_too_long = match (self.2, self.waiting_since()) {
            (Some(limit), Some(since)) => since.elapsed() >= limit,
            _ => false,
        };
        if waited_too_long {
            let _ = self.0.compare_exchange(PENDING, TIMED_OUT, AcqRel, Acquire);
        }
        self.is_timed_out()
    }

    /// Why the job may not go on: it was cancelled, or has waited past its limit. Checked as a
    /// submission begins, so a job already stopped is refused for that reason before its PDF is
    /// read or its printer looked up, on every platform alike.
    fn stopped(&self) -> Option<Error> {
        self.expire();
        match self.0.load(std::sync::atomic::Ordering::Acquire) {
            TIMED_OUT => Some(Error::Spool(wait_limit_message(self.2.unwrap_or_default()))),
            CANCELLED => Some(Error::Spool(CANCELLED_MESSAGE.into())),
            _ => None,
        }
    }

    /// The last point before anything reaches the spooler: the job is being sent from here on,
    /// unless it was cancelled or has waited past its limit.
    ///
    /// PSG patch: public, for a caller that sends the job somewhere else itself (Android's print
    /// screen).
    pub fn start_sending(&self) -> Result<(), Error> {
        use std::sync::atomic::Ordering::{AcqRel, Acquire};
        self.expire();
        match self.0.compare_exchange(PENDING, SENDING, AcqRel, Acquire) {
            Ok(_) | Err(SENDING) => Ok(()),
            Err(TIMED_OUT) => Err(Error::Spool(wait_limit_message(self.2.unwrap_or_default()))),
            Err(_) => Err(Error::Spool(CANCELLED_MESSAGE.into())),
        }
    }
}

/// Send a print-ready PDF to the spooler. Returns the spooler's message: CUPS includes a job id;
/// Windows confirms submission only ("spooled 3 sheet(s)").
pub fn submit(pdf: &[u8], job: &Job) -> Result<String, Error> {
    submit_with_progress(pdf, job, &mut |_, _| {})
}

/// [`submit`] with Windows sheet-processing progress: `(processed, sheets)` before the first
/// sheet and after each sheet is successfully added to the native print job. Counts refer to
/// source PDF sheets, regardless of copies or duplex, except for collated copies on a driver
/// that can't collate: every copy's sheets are sent, in one job or a job per copy, and counted
/// together. CUPS reports no progress.
///
/// The callback runs synchronously on the thread calling this function, need not be `Send`,
/// and should return promptly. It is never retained. All sheets processed is not terminal
/// success: only the returned result confirms submission, and a later failure may follow the
/// last progress event. This does not report physical printing; [`submit_cancellable`] can stop
/// the job before it is sent.
pub fn submit_with_progress(pdf: &[u8], job: &Job, progress: &mut dyn FnMut(usize, usize)) -> Result<String, Error> {
    submit_cancellable(pdf, job, progress, &Cancel::new())
}

/// [`submit_with_progress`] that [`Cancel::cancel`] can stop until the job starts reaching the
/// spooler: on Windows once the driver has been asked about the job and the job holds the
/// PrintTicket provider, on macOS and Linux before `lp` starts. A cancelled job returns an error
/// and nothing is sent.
pub fn submit_cancellable(pdf: &[u8], job: &Job, progress: &mut dyn FnMut(usize, usize), cancel: &Cancel) -> Result<String, Error> {
    cancel.start_waiting();
    if let Some(stopped) = cancel.stopped() {
        return Err(stopped);
    }
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    {
        let _ = progress;
        submit_via(std::process::Command::new("lp"), pdf, job, cancel)
    }
    #[cfg(windows)]
    {
        windows::submit_with_progress(pdf, job, progress, cancel)
    }
    #[cfg(not(any(windows, all(unix, not(target_arch = "wasm32")))))]
    {
        let _ = (pdf, job, progress, cancel);
        Err(Error::Spool("printing to a printer isn't available on this platform yet; save the print-ready PDF instead".into()))
    }
}

/// How long `lp` is given to take a job and answer. It reads the job from stdin and hands it to
/// the local scheduler, which takes far less than this even for a long document; a scheduler
/// that has stopped answering (a hung `cupsd`, a remote server that has gone away) would
/// otherwise hold the job, and the progress card, forever.
#[cfg(any(test, all(unix, not(target_arch = "wasm32"))))]
pub(crate) const LP_LIMIT: std::time::Duration = std::time::Duration::from_secs(300);

/// [`submit`] with the spooler command given, so tests can stand in for `lp`.
///
/// The job goes to `lp` on stdin, never through a file: a predictable job folder in a shared
/// temp directory lets another local user read printed documents or swap the file before `lp`
/// reads it.
#[cfg(any(test, all(unix, not(target_arch = "wasm32"))))]
pub(crate) fn submit_via(lp: std::process::Command, pdf: &[u8], job: &Job, cancel: &Cancel) -> Result<String, Error> {
    submit_via_within(lp, pdf, job, cancel, LP_LIMIT)
}

/// [`submit_via`] giving `lp` `limit` to take the job and answer: an `lp` still running then is
/// killed and reaped, so the job stops, and the error says so.
#[cfg(any(test, all(unix, not(target_arch = "wasm32"))))]
pub(crate) fn submit_via_within(
    mut lp: std::process::Command,
    pdf: &[u8],
    job: &Job,
    cancel: &Cancel,
    limit: std::time::Duration,
) -> Result<String, Error> {
    use std::io::{Read, Write};
    use std::process::Stdio;
    /// The most of `lp`'s output that is kept: its reply is one line.
    const REPLY_CAP: u64 = 64 << 10;
    cancel.start_sending()?;
    let mut child = lp
        .args(lp_args(job))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::Spool(format!("the print spooler is not available: {e}")))?;
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    // Read a pipe to its end, keeping the first `REPLY_CAP` bytes and dropping the rest, so `lp`
    // never waits on a full pipe.
    let drain = |pipe: Option<Box<dyn Read + Send>>| -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = (&mut pipe).take(REPLY_CAP).read_to_end(&mut out);
            let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        }
        out
    };
    // Feed the job and read the replies on threads of their own while the deadline is kept here,
    // so neither side can fill a pipe and wait on the other. Dropping `stdin` at the end closes
    // it: the end of the job. Killing `lp` closes its ends of the pipes, which ends all three.
    let waited = std::thread::scope(|s| {
        let spawn = |name: &str| std::thread::Builder::new().name(name.into());
        let feeder = spawn("print job").spawn_scoped(s, move || match stdin {
            Some(mut stdin) => stdin.write_all(pdf),
            None => Err(std::io::Error::other("no pipe to the spooler")),
        });
        let out = spawn("print job reply").spawn_scoped(s, move || drain(stdout.map(|p| Box::new(p) as Box<dyn Read + Send>)));
        let err = spawn("print job errors").spawn_scoped(s, move || drain(stderr.map(|p| Box::new(p) as Box<dyn Read + Send>)));
        let stop = |child: &mut std::process::Child| {
            let _ = child.kill();
            let _ = child.wait();
        };
        let (feeder, out, err) = match (feeder, out, err) {
            (Ok(f), Ok(o), Ok(e)) => (f, o, e),
            (f, o, e) => {
                // No thread to feed it or to read it: stop `lp` rather than leave it with an empty
                // or unread job.
                stop(&mut child);
                let failed = [f.err(), o.err(), e.err()].into_iter().flatten().next();
                let why = failed.map_or_else(String::new, |e| format!(": {e}"));
                return Err(Error::Spool(format!("the print job could not be sent to the spooler{why}")));
            }
        };
        let deadline = std::time::Instant::now() + limit;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) if std::time::Instant::now() >= deadline => {
                    stop(&mut child);
                    break Err(Error::Spool(timed_out_message(limit)));
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
                Err(e) => {
                    stop(&mut child);
                    break Err(Error::Spool(format!("the print spooler is not available: {e}")));
                }
            }
        };
        let (fed, out, err) = (feeder.join(), out.join().unwrap_or_default(), err.join().unwrap_or_default());
        status.map(|status| (status, fed, out, err))
    });
    let (status, fed, stdout, stderr) = waited?;
    if !status.success() {
        // `lp` may refuse before reading the job (an unknown printer); its message says why,
        // and the broken pipe that leaves behind does not.
        let err = String::from_utf8_lossy(&stderr).trim().to_string();
        return Err(Error::Spool(if err.is_empty() { "the print job was refused".into() } else { err }));
    }
    match fed {
        Ok(Ok(())) => Ok(job_message(&stdout)),
        Ok(Err(e)) => Err(Error::Spool(format!("the print job could not be sent to the spooler: {e}"))),
        Err(_) => Err(Error::Spool("the print job could not be sent to the spooler".into())),
    }
}

/// What a job that `lp` held past `limit` reports: it was stopped, and part of it may have
/// reached the queue.
#[cfg(any(test, all(unix, not(target_arch = "wasm32"))))]
pub(crate) fn timed_out_message(limit: std::time::Duration) -> String {
    let secs = limit.as_secs();
    let (n, unit) = if secs >= 60 && secs.is_multiple_of(60) { (secs / 60, "minute") } else { (secs, "second") };
    let wait = format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    format!("the print job was stopped: the print spooler did not answer within {wait}. Check the printer's queue before printing again")
}

/// `lp`'s reply ("request id is Office-12"), without the "(0 file(s))" CUPS adds when the job came
/// on stdin: it reads as if nothing was sent.
#[cfg(any(test, all(unix, not(target_arch = "wasm32"))))]
pub(crate) fn job_message(stdout: &[u8]) -> String {
    let s = String::from_utf8_lossy(stdout);
    let s = s.trim();
    s.strip_suffix("(0 file(s))").map_or(s, str::trim_end).to_string()
}

/// [`command_preview`] for the Windows backend.
fn windows_preview(job: &Job) -> Vec<String> {
    vec![
        "xps-print".into(),
        format!("printer={}", job.printer.as_deref().unwrap_or("(default)")),
        format!("copies={}", job.copies.clamp(1, 999)),
        format!("collate={}", job.collate),
        format!(
            "duplex={}",
            match job.duplex {
                None => "(queue default)",
                Some(Duplex::Off) => "one-sided",
                Some(Duplex::LongEdge) => "two-sided-long-edge",
                Some(Duplex::ShortEdge) => "two-sided-short-edge",
            }
        ),
        format!(
            "scaling={}",
            match job.scaling {
                Scaling::Exact => "exact",
                Scaling::ShrinkToFit => "shrink-to-fit",
            }
        ),
        format!(
            "color={}",
            match (job.grayscale, job.color) {
                (true, _) => "monochrome",
                (false, true) => "color",
                (false, false) => "(driver default)",
            }
        ),
    ]
}

/// The platform backend. No backend is available in the browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Cups,
    WindowsPdf,
}

pub const fn backend() -> Option<Backend> {
    if cfg!(windows) {
        Some(Backend::WindowsPdf)
    } else if cfg!(all(unix, not(target_arch = "wasm32"))) {
        Some(Backend::Cups)
    } else {
        None
    }
}

/// A diagnostic command preview; creates no job file and starts no process.
/// On Windows, where no program is started, it describes the in-process job instead: `xps-print`,
/// then the printer and the PrintTicket's options as `key=value`. Submit with [`submit`],
/// rather than executing this preview. PDF bytes are supplied separately.
pub fn command_preview(job: &Job) -> Result<Vec<String>, Error> {
    match backend() {
        Some(Backend::Cups) => Ok(std::iter::once("lp".to_string()).chain(lp_args(job)).collect()),
        Some(Backend::WindowsPdf) => Ok(windows_preview(job)),
        None => Err(Error::Spool("printing to a printer isn't available on this platform yet; save the print-ready PDF instead".into())),
    }
}
