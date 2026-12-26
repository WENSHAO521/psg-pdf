//! Action Wizard: named sequences of steps run over files (Acrobat's guided actions), the
//! built-in actions, and running an action over many files (batch processing).

use std::sync::Arc;

use crate::{DocId, Edit, EditError, Session};

/// One step of an action.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Scan & OCR ▸ Recognize text (pages without text).
    RecognizeText,
    /// Reduce file size.
    ReduceFileSize,
    /// Remove hidden information (every category).
    RemoveHiddenInformation,
    /// Sanitize document.
    Sanitize,
    FlattenComments,
    FlattenFields,
    /// Add a text watermark (diagonal, 50% opaque).
    AddWatermark(String),
    /// Add a footer with this centre text (tokens such as `<<Page 1 of n>>` work).
    AddFooter(String),
    /// Add a header with this centre text.
    AddHeader(String),
    /// Set the document title.
    SetTitle(String),
    /// Prepare a form: detect fields.
    DetectFormFields,
    /// Run a JavaScript (console context).
    RunJavaScript(String),
    /// Tag an untagged document's text, and its form fields when it has any.
    TagDocument,
    /// Set the document language (an IETF tag such as `en-US`). Empty keeps the document's own.
    SetLanguage(String),
    /// Give the document a title (its own, else the file name) and show it in the title bar.
    ShowTitle,
    /// Make every page's tab order follow the document structure.
    TabOrderFromStructure,
    /// Run the accessibility check and log what passed, failed and needs a person.
    CheckAccessibility,
    /// Save as PDF/A at this level (`2b` or `3b`; empty is 2b). A file that still breaks the
    /// standard afterwards fails, so nothing is passed on as archived that isn't.
    SaveAsPdfA(String),
}

impl Step {
    /// Every step, with an empty argument where it takes one (for the step picker).
    pub fn all() -> Vec<Step> {
        vec![
            Step::RecognizeText,
            Step::ReduceFileSize,
            Step::RemoveHiddenInformation,
            Step::Sanitize,
            Step::FlattenComments,
            Step::FlattenFields,
            Step::AddWatermark(String::new()),
            Step::AddHeader(String::new()),
            Step::AddFooter(String::new()),
            Step::SetTitle(String::new()),
            Step::DetectFormFields,
            Step::RunJavaScript(String::new()),
            Step::TagDocument,
            Step::SetLanguage(String::new()),
            Step::ShowTitle,
            Step::TabOrderFromStructure,
            Step::CheckAccessibility,
            Step::SaveAsPdfA(String::new()),
        ]
    }

    /// A stable id (agents, saved actions).
    pub fn id(&self) -> &'static str {
        match self {
            Step::RecognizeText => "recognize_text",
            Step::ReduceFileSize => "reduce_file_size",
            Step::RemoveHiddenInformation => "remove_hidden_information",
            Step::Sanitize => "sanitize",
            Step::FlattenComments => "flatten_comments",
            Step::FlattenFields => "flatten_fields",
            Step::AddWatermark(_) => "add_watermark",
            Step::AddHeader(_) => "add_header",
            Step::AddFooter(_) => "add_footer",
            Step::SetTitle(_) => "set_title",
            Step::DetectFormFields => "detect_form_fields",
            Step::RunJavaScript(_) => "run_javascript",
            Step::TagDocument => "tag_document",
            Step::SetLanguage(_) => "set_language",
            Step::ShowTitle => "show_title",
            Step::TabOrderFromStructure => "tab_order_from_structure",
            Step::CheckAccessibility => "check_accessibility",
            Step::SaveAsPdfA(_) => "save_as_pdfa",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Step::RecognizeText => "Recognize text",
            Step::ReduceFileSize => "Reduce file size",
            Step::RemoveHiddenInformation => "Remove hidden information",
            Step::Sanitize => "Sanitize document",
            Step::FlattenComments => "Flatten comments",
            Step::FlattenFields => "Flatten form fields",
            Step::AddWatermark(_) => "Add watermark",
            Step::AddHeader(_) => "Add header",
            Step::AddFooter(_) => "Add footer",
            Step::SetTitle(_) => "Set document title",
            Step::DetectFormFields => "Detect form fields",
            Step::RunJavaScript(_) => "Run a JavaScript",
            Step::TagDocument => "Automatically tag PDF",
            Step::SetLanguage(_) => "Set document language",
            Step::ShowTitle => "Show the document title",
            Step::TabOrderFromStructure => "Set tab order from structure",
            Step::CheckAccessibility => "Check for accessibility",
            Step::SaveAsPdfA(_) => "Save as PDF/A",
        }
    }

    /// The step's text argument, if it takes one.
    pub fn arg(&self) -> Option<&str> {
        match self {
            Step::AddWatermark(s)
            | Step::AddHeader(s)
            | Step::AddFooter(s)
            | Step::SetTitle(s)
            | Step::RunJavaScript(s)
            | Step::SetLanguage(s)
            | Step::SaveAsPdfA(s) => Some(s),
            _ => None,
        }
    }

    pub fn arg_mut(&mut self) -> Option<&mut String> {
        match self {
            Step::AddWatermark(s)
            | Step::AddHeader(s)
            | Step::AddFooter(s)
            | Step::SetTitle(s)
            | Step::RunJavaScript(s)
            | Step::SetLanguage(s)
            | Step::SaveAsPdfA(s) => Some(s),
            _ => None,
        }
    }

    /// Build a step from its id and argument.
    pub fn from_id(id: &str, arg: &str) -> Option<Step> {
        let mut s = Step::all().into_iter().find(|s| s.id() == id)?;
        if let Some(a) = s.arg_mut() {
            *a = arg.to_string();
        }
        Some(s)
    }
}

/// A named action.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub name: String,
    pub description: String,
    pub steps: Vec<Step>,
    /// One of PdfCraft's own actions (can't be edited or deleted).
    pub builtin: bool,
}

/// The built-in actions.
pub fn builtin() -> Vec<Action> {
    let a = |name: &str, description: &str, steps: Vec<Step>| Action { name: name.into(), description: description.into(), steps, builtin: true };
    vec![
        a(
            "Prepare for Distribution",
            "Remove hidden information and flatten comments and form fields, so recipients see only the pages.",
            vec![Step::RemoveHiddenInformation, Step::FlattenComments, Step::FlattenFields],
        ),
        a("Optimize Scanned Documents", "Make scans searchable, then make them smaller.", vec![Step::RecognizeText, Step::ReduceFileSize]),
        a("Add Page Numbers", "Number every page in the footer.", vec![Step::AddFooter("Page <<1>> of <<n>>".into())]),
        a("Mark as Confidential", "A diagonal CONFIDENTIAL watermark on every page.", vec![Step::AddWatermark("CONFIDENTIAL".into())]),
        a("Sanitize Documents", "Remove hidden information, metadata, scripts and embedded content, and rewrite the files.", vec![Step::Sanitize]),
        a(
            "Make Accessible",
            "Recognize text on scanned pages, tag the document, show its title, make the tab order follow the tags, then check it for accessibility.",
            vec![
                Step::RecognizeText,
                Step::TagDocument,
                Step::SetLanguage(String::new()),
                Step::ShowTitle,
                Step::TabOrderFromStructure,
                Step::CheckAccessibility,
            ],
        ),
        a(
            "Archive Documents",
            "Save as PDF/A-2b for long-term keeping. A file that still breaks the standard fails, with what is left to fix.",
            vec![Step::SaveAsPdfA(String::new())],
        ),
    ]
}

/// What running an action on one file did.
#[derive(Clone, Debug, PartialEq)]
pub struct FileResult {
    pub name: String,
    pub bytes: Arc<Vec<u8>>,
    /// One line per step.
    pub log: Vec<String>,
    /// What the last Check for accessibility step found, when the action has one.
    pub accessibility: Option<CheckCounts>,
}

/// How many accessibility rules passed, failed and need a person to check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckCounts {
    pub passed: usize,
    pub failed: usize,
    pub manual: usize,
}

/// What an action's log says of the images a Reduce File Size step left, if there are any.
fn images_refused_note(images: usize) -> Option<String> {
    (images > 0).then(|| format!("Reduce file size: {images} image(s) stayed as they were, past what one run may decode"))
}

/// Apply one action step to document `id`, adding what it did to `log`; returns the new
/// document when the step replaced it.
fn apply_step(s: &mut Session, id: DocId, step: &Step, log: &mut Vec<String>, checked: &mut Option<CheckCounts>) -> Result<Option<DocId>, EditError> {
    let pages = s.get(id).map_or(0, |d| d.info.pages.len());
    let all: Vec<usize> = (0..pages).collect();
    let edit = match step {
        Step::RecognizeText => {
            // Pages that already have text are left alone: when every page has, there is nothing
            // to read, and no need for the recognition models.
            if s.ocr_job(id, &[], crate::ocr::OcrSettings::default()).is_some_and(|job| !job.needs_reading()) {
                log.push(format!("{}: every page already has text", step.label()));
                return Ok(None);
            }
            let found = s.recognize_text(id, &[], crate::ocr::OcrSettings::default()).map_err(EditError::Invalid)?;
            log.push(format!("Recognize text: {} words", found.iter().map(|p| p.words.len()).sum::<usize>()));
            return Ok(None);
        }
        Step::ReduceFileSize => {
            let (bytes, report) = s.optimized_bytes(id, &crate::optimize::Settings::default(), &[])?;
            let before = s.get(id).map_or(0, |d| d.bytes.len());
            log.push(format!("Reduce file size: {} → {} bytes", before, bytes.len()));
            log.extend(images_refused_note(report.optimize.images_refused));
            let name = s.get(id).map(|d| d.name.clone()).unwrap_or_default();
            s.close(id);
            let new = s.open(name, None, bytes, None).map_err(|e| EditError::Reopen(e.to_string()))?;
            return Ok(Some(new));
        }
        Step::RemoveHiddenInformation => Edit::RemoveHidden { which: crate::HIDDEN.to_vec() },
        Step::Sanitize => Edit::Sanitize,
        Step::FlattenComments => Edit::Flatten { comments: true, fields: false },
        Step::FlattenFields => Edit::Flatten { comments: false, fields: true },
        Step::AddWatermark(t) => {
            Edit::AddWatermark { pages: all, settings: crate::Watermark { text: t.clone(), ..Default::default() }, replace: false, file: None }
        }
        Step::AddHeader(t) | Step::AddFooter(t) => {
            let mut settings = crate::HeaderFooter::default();
            settings.text[if matches!(step, Step::AddHeader(_)) { 1 } else { 4 }] = t.clone();
            Edit::AddHeaderFooter { pages: all, settings, replace: false }
        }
        Step::SetTitle(t) => Edit::SetInfo { key: "Title".into(), value: t.clone() },
        Step::DetectFormFields => {
            let n = s.auto_detect_fields(id, &[])?.len();
            log.push(format!("Detect form fields: {n}"));
            return Ok(None);
        }
        Step::RunJavaScript(js) => {
            let o = s.run_javascript(id, js, None)?;
            log.push(match o.error {
                Some(e) => format!("Run a JavaScript: {e}"),
                None => "Run a JavaScript".into(),
            });
            return Ok(None);
        }
        Step::TagDocument => {
            tag_document(s, id, log);
            return Ok(None);
        }
        Step::SetLanguage(lang) => {
            let lang = lang.trim();
            if lang.is_empty() {
                let own = s.get(id).and_then(|d| d.initial_view().language).filter(|l| !l.trim().is_empty());
                log.push(match own {
                    Some(own) => format!("{}: kept {own}", step.label()),
                    None => format!("{}: none given, and the document has none", step.label()),
                });
                return Ok(None);
            }
            fix(s, id, crate::a11y::Rule::PrimaryLanguage, Some(lang))?
        }
        Step::ShowTitle => fix(s, id, crate::a11y::Rule::Title, None)?,
        Step::TabOrderFromStructure => fix(s, id, crate::a11y::Rule::TabOrder, None)?,
        Step::CheckAccessibility => {
            let report = s
                .get(id)
                .and_then(|d| d.accessibility_check(&crate::a11y::Options::default()))
                .ok_or_else(|| EditError::Invalid("the document can't be read for the accessibility check".into()))?;
            log.push(check_summary(&report));
            *checked = Some(counts(&report));
            return Ok(None);
        }
        Step::SaveAsPdfA(level) => {
            let level = pdfa_level(level)?;
            s.apply(id, Edit::ConvertPdfA { level })?;
            let left = s.get(id).map(|d| d.pdfa_verify(level)).unwrap_or_default();
            if let Some(why) = pdfa_left(level, &left) {
                return Err(EditError::Invalid(why));
            }
            log.push(format!("Save as {}", level.label()));
            return Ok(None);
        }
    };
    // A step that finds nothing to do is not a failure. Any other error fails the file, so nothing is
    // published for it: the file would otherwise be passed on without the step it was asked to apply.
    let removes = matches!(step, Step::RemoveHiddenInformation | Step::Sanitize);
    match s.apply(id, edit) {
        Ok(()) => log.push(step.label().to_string()),
        Err(EditError::Redact(pdfcraft_redact::RedactError::NothingToApply)) if removes => log.push(format!("{}: nothing to remove", step.label())),
        Err(EditError::Redact(pdfcraft_redact::RedactError::NothingToApply)) => log.push(format!("{}: nothing to do", step.label())),
        Err(e) => return Err(e),
    }
    Ok(None)
}

/// The edit an accessibility check's automatic fix for `rule` makes.
fn fix(s: &Session, id: DocId, rule: crate::a11y::Rule, value: Option<&str>) -> Result<Edit, EditError> {
    s.get(id).ok_or_else(|| EditError::Invalid("the document was lost".into()))?.accessibility_fix(rule, value).map_err(EditError::Invalid)
}

/// Tag the document's text, then its form fields. A document that is already tagged, or has no
/// text or no fields, is logged and left as it is; so is one that can't be tagged, whose check
/// then fails the "Tagged PDF" rule. Only the check says whether the file is accessible.
fn tag_document(s: &mut Session, id: DocId, log: &mut Vec<String>) {
    let label = Step::TagDocument.label();
    let already = crate::a11y::AutoTagError::AlreadyTagged.to_string();
    let no_text = crate::a11y::AutoTagError::NoText.to_string();
    match s.apply(id, Edit::AutoTagText) {
        Ok(()) => log.push(format!("{label}: text tagged")),
        Err(EditError::Accessibility(e)) if e == already => log.push(format!("{label}: already tagged")),
        Err(EditError::Accessibility(e)) if e == no_text => log.push(format!("{label}: no text to tag")),
        Err(e) => log.push(format!("{label}: the text could not be tagged ({e})")),
    }
    if s.get(id).is_some_and(|d| d.form.is_empty()) {
        return;
    }
    match s.apply(id, Edit::AutoTagFormFields) {
        Ok(()) => log.push(format!("{label}: form fields tagged")),
        // Every field was tagged already.
        Err(EditError::Accessibility(e)) if e.contains("no untagged") => {}
        Err(e) => log.push(format!("{label}: the form fields could not be tagged ({e})")),
    }
}

fn counts(report: &crate::a11y::Report) -> CheckCounts {
    use crate::a11y::Status;
    CheckCounts { passed: report.count(Status::Passed), failed: report.count(Status::Failed), manual: report.count(Status::Manual) }
}

/// One line on what the accessibility check found.
fn check_summary(report: &crate::a11y::Report) -> String {
    use crate::a11y::Status;
    let failed: Vec<&str> = report.results.iter().filter(|r| r.status == Status::Failed).map(|r| r.rule.name()).collect();
    let mut line = format!(
        "{}: {} passed, {} failed, {} need a manual check",
        Step::CheckAccessibility.label(),
        report.count(Status::Passed),
        failed.len(),
        report.count(Status::Manual)
    );
    if !failed.is_empty() {
        line.push_str(&format!(" (failed: {})", failed.join(", ")));
    }
    line
}

/// A Save as PDF/A step's level: `2b` or `3b`, and 2b when none is given.
fn pdfa_level(arg: &str) -> Result<crate::pdfa::Level, EditError> {
    let arg = arg.trim();
    if arg.is_empty() {
        return Ok(crate::pdfa::Level::A2b);
    }
    crate::pdfa::Level::from_id(arg).ok_or_else(|| EditError::Invalid(format!("unknown PDF/A level \"{arg}\"; use 2b or 3b")))
}

/// Why a file isn't PDF/A after Save as PDF/A, when problems remain: how many, and the first few.
fn pdfa_left(level: crate::pdfa::Level, left: &[crate::pdfa::Issue]) -> Option<String> {
    let first = left.first()?;
    let mut why = if left.len() == 1 {
        format!("1 problem remains for {}: {}", level.label(), first.message)
    } else {
        let some: Vec<&str> = left.iter().take(3).map(|i| i.message.as_str()).collect();
        format!("{} problems remain for {}: {}", left.len(), level.label(), some.join("; "))
    };
    if left.len() > 3 {
        why.push_str("; …");
    }
    Some(why)
}

/// Run `action` on one file. `javascript` is the caller's [`Session::javascript`] preference:
/// when off, neither open-time scripts nor "Run a JavaScript" steps run. `progress(step, steps)`
/// is called before each step.
pub fn run_on(
    action: &Action,
    name: &str,
    bytes: Arc<Vec<u8>>,
    javascript: bool,
    mut progress: impl FnMut(usize, usize),
) -> Result<FileResult, String> {
    let mut s = Session::new();
    // Before the open: open-time (XFA) scripts read it there.
    s.set_javascript(javascript);
    let mut id = s.open(name, None, bytes, None).map_err(|e| e.to_string())?;
    if let Some(why) = s.get(id).and_then(|d| d.read_only_reason.clone()) {
        return Err(why);
    }
    let (mut log, mut accessibility) = (Vec::new(), None);
    for (i, step) in action.steps.iter().enumerate() {
        progress(i, action.steps.len());
        if let Some(new) = apply_step(&mut s, id, step, &mut log, &mut accessibility).map_err(|e| format!("{}: {e}", step.label()))? {
            id = new;
        }
    }
    let d = s.get(id).ok_or("the document was lost")?;
    // A signed file keeps its signatures: incremental. Otherwise a clean full rewrite.
    let bytes = if d.is_signed() { s.save_bytes(id) } else { s.save_full_bytes(id) }.map_err(|e| e.to_string())?;
    Ok(FileResult { name: name.to_string(), bytes, log, accessibility })
}

#[cfg(test)]
mod tests {
    use super::images_refused_note;

    /// A log line only for images that stayed, saying how many.
    #[test]
    fn the_log_says_when_images_stayed_as_they_were() {
        assert_eq!(images_refused_note(0), None);
        assert!(images_refused_note(1).is_some_and(|note| note.contains("1 image(s)")));
        assert!(images_refused_note(3).is_some_and(|note| note.contains("3 image(s)")));
    }
}
