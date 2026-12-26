//! Prepress ▸ Preflight: one place to run a profile, a named set of checks, on a document, see
//! what it finds, fix what the profile's own fixup can fix, and copy a report.
//!
//! The profiles are the checks Panopage already has, gathered under one name each: PDF/A-2b and
//! PDF/A-3b (the PDF/A check), PDF/UA-1, PDF/X-4, and Print readiness (image resolution, page
//! boxes, output intents, fonts). Fixing a standard's profile is that standard's Save as; Print
//! readiness only reports. This is not a validator: each profile checks what its module says.

use crate::{Edit, pdfa};

/// A preflight profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    PdfA2b,
    PdfA3b,
    PdfUa1,
    PdfX4,
    PrintReadiness,
}

/// How much a finding matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// The profile's standard is broken.
    Error,
    /// Worth a look before printing.
    Warning,
    /// For information.
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Info => "Info",
        }
    }
}

/// One thing a profile found.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    /// The finding in words, in the language the caller's `words` translated it into.
    pub text: String,
    /// Where the rule comes from ("ISO 19005 6.2.11.4"), when it comes from a standard.
    pub source: Option<String>,
    /// 1-based page, when the finding is about one page.
    pub page: Option<usize>,
    /// Whether the profile's fixup fixes it.
    pub fixable: bool,
}

impl Profile {
    pub const ALL: [Profile; 5] = [Profile::PdfA2b, Profile::PdfA3b, Profile::PdfUa1, Profile::PdfX4, Profile::PrintReadiness];

    /// A stable id (automation).
    pub fn id(self) -> &'static str {
        match self {
            Profile::PdfA2b => "pdfa-2b",
            Profile::PdfA3b => "pdfa-3b",
            Profile::PdfUa1 => "pdfua-1",
            Profile::PdfX4 => "pdfx-4",
            Profile::PrintReadiness => "print-readiness",
        }
    }

    pub fn from_id(id: &str) -> Option<Profile> {
        Profile::ALL.into_iter().find(|p| p.id() == id)
    }

    /// The profile's name (standards keep theirs untranslated).
    pub fn label(self) -> &'static str {
        match self {
            Profile::PdfA2b => "PDF/A-2b",
            Profile::PdfA3b => "PDF/A-3b",
            Profile::PdfUa1 => "PDF/UA-1",
            Profile::PdfX4 => crate::pdfx::VERSION,
            Profile::PrintReadiness => "Print readiness",
        }
    }

    /// The edit that fixes what this profile can fix, if it has one.
    pub fn fixup(self) -> Option<Edit> {
        match self {
            Profile::PdfA2b => Some(Edit::ConvertPdfA { level: pdfa::Level::A2b }),
            Profile::PdfA3b => Some(Edit::ConvertPdfA { level: pdfa::Level::A3b }),
            Profile::PdfUa1 => Some(Edit::ConvertPdfUa),
            Profile::PdfX4 => Some(Edit::ConvertPdfX),
            Profile::PrintReadiness => None,
        }
    }
}

impl crate::Document {
    /// Run `profile`; `words` translates each finding's wording.
    pub fn preflight(&self, profile: Profile, words: pdfcraft_preflight::Words) -> Vec<Finding> {
        let standard = |source: &str, clause: &str| Some(format!("{source} {clause}"));
        match profile {
            Profile::PdfA2b | Profile::PdfA3b => {
                let level = if profile == Profile::PdfA2b { pdfa::Level::A2b } else { pdfa::Level::A3b };
                self.pdfa_verify(level)
                    .iter()
                    .map(|i| Finding {
                        severity: Severity::Error,
                        text: i.said(words),
                        source: standard("ISO 19005", i.clause),
                        page: i.page.map(|p| p + 1),
                        fixable: i.fixable,
                    })
                    .collect()
            }
            Profile::PdfUa1 => self
                .pdfua_verify()
                .iter()
                .map(|i| Finding {
                    severity: Severity::Error,
                    text: i.said(words),
                    source: standard("ISO 14289-1", i.clause),
                    page: None,
                    fixable: i.fixable,
                })
                .collect(),
            Profile::PdfX4 => self
                .pdfx_verify()
                .iter()
                .map(|i| Finding {
                    severity: Severity::Error,
                    text: i.said(words),
                    source: standard("ISO 15930-7", i.clause),
                    page: i.value.as_deref().filter(|_| i.pattern.starts_with("Page {}")).and_then(|v| v.parse().ok()),
                    fixable: i.fixable,
                })
                .collect(),
            Profile::PrintReadiness => {
                let report = self.print_readiness();
                // Fonts that aren't embedded print wrong on a press: errors, as the readiness text
                // says. The PDF/A structural result rides along for information.
                let fonts = report.fonts_not_embedded.iter().map(|font| Finding {
                    severity: Severity::Error,
                    text: words("The font {} isn't embedded").replace("{}", font),
                    source: None,
                    page: None,
                    fixable: false,
                });
                let pdfa = report.pdfa_issues.iter().map(|i| Finding {
                    severity: Severity::Info,
                    text: i.said(words),
                    source: standard("ISO 19005", i.clause),
                    page: i.page.map(|p| p + 1),
                    fixable: false,
                });
                let found: Vec<Finding> = report
                    .findings
                    .into_iter()
                    .map(|f| Finding {
                        severity: match f.severity {
                            "fail" => Severity::Error,
                            "warn" => Severity::Warning,
                            _ => Severity::Info,
                        },
                        text: f.message,
                        source: None,
                        page: f.page.map(|p| p as usize),
                        fixable: false,
                    })
                    .collect();
                fonts.chain(found).chain(pdfa).collect()
            }
        }
    }
}

/// A plain-text report of a preflight run: the file, the profile, a count and each finding.
/// `words` translates the report's own wording.
pub fn report(file: &str, profile: Profile, findings: &[Finding], words: pdfcraft_preflight::Words) -> String {
    let mut out = format!("{}: {}\n{}: {}\n", words("File"), file, words("Profile"), words(profile.label()));
    let errors = findings.iter().filter(|f| f.severity == Severity::Error).count();
    out.push_str(&format!("{}: {errors}\n", words("Errors")));
    out.push_str(&format!("{}: {}\n\n", words("Warnings"), findings.iter().filter(|f| f.severity == Severity::Warning).count()));
    for f in findings {
        out.push_str(&format!("[{}] {}", words(f.severity.label()), f.text));
        if let Some(p) = f.page {
            out.push_str(&format!(" ({} {p})", words("Page")));
        }
        if let Some(s) = &f.source {
            out.push_str(&format!(" · {s}"));
        }
        out.push('\n');
    }
    out
}
