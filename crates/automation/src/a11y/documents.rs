use super::{Args, Automation, Result, ToolError, Value, child, failed, json, with_warnings, write_atomic};

/// The most points `output_preview` reads in one call (its schema says the same).
pub(crate) const MAX_INK_POINTS: usize = 1000;

impl Automation {
    pub(crate) fn doc_export_outlined_pdf(&self, a: &Args) -> Result<Value> {
        let path = self.resolve(a.str("path")?, true)?;
        let doc = self.doc_to_copy(a)?;
        if doc.path.as_ref().is_some_and(|src| {
            std::path::Path::new(src) == path || std::fs::canonicalize(src).ok().zip(std::fs::canonicalize(&path).ok()).is_some_and(|(a, b)| a == b)
        }) {
            return Err(ToolError::InvalidArgs("choose a different file so the original PDF is kept".into()));
        }
        let bytes = self.session.prepare_outline_export(doc.id).and_then(|job| job.run(|_, _| {})).map_err(failed)?;
        write_atomic(&path, &bytes)?;
        Ok(json!({ "path": path.to_string_lossy(), "bytes": bytes.len() }))
    }

    pub(crate) fn doc_export_office(&self, a: &Args) -> Result<Value> {
        let path = self.resolve(a.str("path")?, true)?;
        let ext = path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let format = pdfcraft_engine::compare::OfficeFormat::from_extension(&ext)
            .ok_or_else(|| ToolError::InvalidArgs(format!("unsupported extension {ext:?} (docx, pptx, xlsx, html, rtf or md)")))?;
        let html_mode = a.opt_str("html_mode")?.unwrap_or("rich");
        let format = match (format, html_mode) {
            (pdfcraft_engine::compare::OfficeFormat::Html, "rich") => pdfcraft_engine::compare::OfficeFormat::Html,
            (pdfcraft_engine::compare::OfficeFormat::Html, "simple") => pdfcraft_engine::compare::OfficeFormat::HtmlSimple,
            (_, "rich") => format,
            (_, _) => return Err(ToolError::InvalidArgs("html_mode is only available for HTML exports (rich or simple)".into())),
        };
        let export = self.doc_to_copy(a)?.export_office_checked(format);
        write_atomic(&path, &export.bytes)?;
        // Text left out to keep a hostile page bounded is said, not silent (#3120).
        let truncated: Vec<usize> = export.truncated_pages.iter().map(|p| p.saturating_add(1)).collect();
        let mut out = json!({ "path": path.to_string_lossy(), "bytes": export.bytes.len(), "format": format.extension(),
            "truncated": !truncated.is_empty(), "truncated_pages": truncated });
        if !export.truncated_pages.is_empty() {
            use pdfcraft_engine::compare::{MAX_FORM_DEPTH, MAX_FORM_VISITS};
            out["warnings"] = json!([format!(
                "pictures past what one export may hold or decode, or forms nested more than {MAX_FORM_DEPTH} deep, or past the first {MAX_FORM_VISITS} forms of a page (forms the page draws itself count too), were left out on the pages in truncated_pages: their text and images are missing from the export, although the viewer may still show them"
            )]);
        }
        Ok(out)
    }

    fn pdfa_level(&self, a: &Args) -> Result<pdfcraft_engine::pdfa::Level> {
        let l = a.opt_str("level")?.unwrap_or("2b");
        pdfcraft_engine::pdfa::Level::from_id(l).ok_or_else(|| ToolError::InvalidArgs(format!("unknown PDF/A level {l:?} (2b or 3b)")))
    }

    pub(crate) fn pdfa_verify(&self, a: &Args) -> Result<Value> {
        let level = self.pdfa_level(a)?;
        let doc = self.doc(a)?;
        let issues: Vec<Value> = doc
            .pdfa_verify(level)
            .iter()
            .map(|i| json!({ "clause": i.clause, "message": i.message, "page": i.page.map(|p| p + 1), "fixable": i.fixable }))
            .collect();
        let d = doc.standards();
        Ok(json!({
            "level": level.label(),
            "compliant": issues.is_empty(),
            "issues": issues,
            "declared": { "pdfa": d.pdfa.map(|(p, c)| format!("PDF/A-{p}{}", c.to_lowercase())), "pdfua": d.pdfua, "output_intents": d.output_intents },
        }))
    }

    /// Output preview: a page separated into cyan, magenta, yellow and black ink.
    /// At most [`MAX_INK_POINTS`] points are read in one call.
    pub(crate) fn output_preview(&self, a: &Args) -> Result<Value> {
        let page = self.page(a)?;
        let list = a.get("points").and_then(Value::as_array);
        if list.is_some_and(|l| l.len() > MAX_INK_POINTS) {
            return Err(ToolError::InvalidArgs(format!("points holds at most {MAX_INK_POINTS} points; ask for the rest in another call")));
        }
        let limit = a.opt_num("limit")?.unwrap_or(300.0);
        if !(0.0..=400.0).contains(&limit) {
            return Err(ToolError::InvalidArgs("limit must be from 0 to 400 percent".into()));
        }
        let doc = self.doc(a)?;
        let preview = doc.output_preview(page, a.opt_num("dpi")?.unwrap_or(72.0)).map_err(failed)?;
        let (w, h) = doc.info.pages.get(page).map_or((1.0, 1.0), |p| (f64::from(p.width).max(1.0), f64::from(p.height).max(1.0)));
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let plates = |c: [f64; 4]| json!({ "cyan": round(c[0]), "magenta": round(c[1]), "yellow": round(c[2]), "black": round(c[3]), "total": round(c.iter().sum()) });
        let mut points = Vec::new();
        if let Some(list) = list {
            for p in list {
                let xy = p.as_array().and_then(|v| Some((v.first()?.as_f64()?, v.get(1)?.as_f64()?)));
                let Some((x, y)) = xy else { return Err(ToolError::InvalidArgs("each point is [x, y] in points".into())) };
                // Points from the top-left of the displayed page, as the picture's rows run.
                let px = (x / w * f64::from(preview.width)).floor();
                let py = (y / h * f64::from(preview.height)).floor();
                let at = (px >= 0.0 && py >= 0.0).then(|| preview.coverage_at(px as u32, py as u32)).flatten();
                points.push(at.map_or(Value::Null, plates));
            }
        }
        Ok(json!({
            "page": page + 1,
            "condition": preview.condition,
            "max_total": round(preview.max_total()),
            "limit": limit,
            "share_over_limit": (preview.share_over(limit) * 1000.0).round() / 1000.0,
            "plate_averages": plates(preview.plate_averages()),
            "points": points,
            "note": "Simulated from the page as it is shown: spot inks appear through their process equivalents, and CMYK in the file is converted through screen colour like the rest.",
        }))
    }

    pub(crate) fn print_readiness(&self, a: &Args) -> Result<Value> {
        let report = self.doc(a)?.print_readiness();
        let findings: Vec<Value> =
            report.findings.iter().map(|f| json!({ "id": f.id, "severity": f.severity, "message": f.message, "page": f.page })).collect();
        let pages: Vec<Value> = report
            .pages
            .iter()
            .map(|p| {
                json!({
                    "page": p.page,
                    "media_mm": p.media_mm,
                    "crop_mm": p.crop_mm,
                    "trim_mm": p.trim_mm,
                    "bleed_mm": p.bleed_mm,
                    "trim_set": p.trim_set,
                    "bleed_set": p.bleed_set,
                    "bleed_margin_mm": p.bleed_margin_mm,
                })
            })
            .collect();
        let images: Vec<Value> = report
            .images
            .iter()
            .map(|image| {
                json!({
                    "page": image.page,
                    "name": image.name,
                    "ppi": image.ppi,
                    "pixels": image.pixels,
                    "size_mm": image.size_mm,
                })
            })
            .collect();
        let pdfa: Vec<Value> = report
            .pdfa_issues
            .iter()
            .map(|issue| json!({ "clause": issue.clause, "message": issue.message, "page": issue.page.map(|p| p + 1) }))
            .collect();
        Ok(json!({
            "text": report.text(),
            "findings": findings,
            "pages": pages,
            "images": images,
            "output_intents": report.output_intents,
            "fonts_not_embedded": report.fonts_not_embedded,
            "pdfa_issues": pdfa,
            "resolution_unknown": report.resolution_unknown,
        }))
    }

    pub(crate) fn pdfa_convert(&mut self, a: &Args) -> Result<Value> {
        let level = self.pdfa_level(a)?;
        let id = self.doc(a)?.id;
        let warnings = self.apply_with_warnings(id, pdfcraft_engine::Edit::ConvertPdfA { level })?;
        Ok(with_warnings(self.pdfa_verify(a)?, warnings))
    }

    pub(crate) fn pdfua_verify(&self, a: &Args) -> Result<Value> {
        let doc = self.doc(a)?;
        let issues: Vec<Value> =
            doc.pdfua_verify().iter().map(|i| json!({ "clause": i.clause, "message": i.said(&|s| s.to_string()), "fixable": i.fixable })).collect();
        Ok(json!({ "standard": "PDF/UA-1", "no_problems_found": issues.is_empty(), "issues": issues, "declared": doc.standards().pdfua }))
    }

    pub(crate) fn pdfua_convert(&mut self, a: &Args) -> Result<Value> {
        let id = self.doc(a)?.id;
        let warnings = self.apply_with_warnings(id, pdfcraft_engine::Edit::ConvertPdfUa)?;
        Ok(with_warnings(self.pdfua_verify(a)?, warnings))
    }

    pub(crate) fn pdfx_verify(&self, a: &Args) -> Result<Value> {
        let doc = self.doc(a)?;
        let issues: Vec<Value> =
            doc.pdfx_verify().iter().map(|i| json!({ "clause": i.clause, "message": i.said(&|s| s.to_string()), "fixable": i.fixable })).collect();
        Ok(json!({ "standard": pdfcraft_engine::pdfx::VERSION, "no_problems_found": issues.is_empty(), "issues": issues }))
    }

    pub(crate) fn pdfx_convert(&mut self, a: &Args) -> Result<Value> {
        let id = self.doc(a)?.id;
        let warnings = self.apply_with_warnings(id, pdfcraft_engine::Edit::ConvertPdfX)?;
        Ok(with_warnings(self.pdfx_verify(a)?, warnings))
    }

    pub(crate) fn search_index_status(&self, a: &Args) -> Result<Value> {
        let doc = self.doc(a)?;
        let status = doc.search_index_status();
        let mut out = match &status {
            None => json!({ "embedded": false }),
            Some(s) => json!({
                "embedded": true, "made": s.made, "pages": s.pages, "current": s.is_current(),
                "changed_pages": s.changed.iter().map(|p| p + 1).collect::<Vec<_>>(),
            }),
        };
        if let Some(query) = a.opt_str("query")? {
            out["pages_with_query"] = json!(doc.search_index_pages(query).map(|p| p.into_iter().map(|p| p + 1).collect::<Vec<_>>()));
        }
        Ok(out)
    }

    pub(crate) fn search_index_embed(&mut self, a: &Args) -> Result<Value> {
        let doc = self.doc(a)?;
        doc.check_copying().map_err(|e| ToolError::Failed(e.to_string()))?;
        let (id, source, fingerprints) = (doc.id, doc.export_source(), doc.page_fingerprints());
        let index = pdfcraft_engine::search_index::build(source, fingerprints, self.session.pdf_date_now(), |_| true).map_err(ToolError::Failed)?;
        self.session
            .apply(id, pdfcraft_engine::Edit::EmbedSearchIndex { index: std::sync::Arc::new(index) })
            .map_err(|e| ToolError::Failed(e.to_string()))?;
        self.search_index_status(a)
    }

    pub(crate) fn search_index_remove(&mut self, a: &Args) -> Result<Value> {
        let id = self.doc(a)?.id;
        self.session.apply(id, pdfcraft_engine::Edit::RemoveSearchIndex).map_err(|e| ToolError::Failed(e.to_string()))?;
        self.search_index_status(a)
    }

    pub(crate) fn preflight_run(&mut self, a: &Args) -> Result<Value> {
        use pdfcraft_engine::preflight_run::{Profile, report};
        let id = a.str("profile")?;
        let profile = Profile::from_id(id).ok_or_else(|| ToolError::InvalidArgs(format!("unknown preflight profile {id:?}")))?;
        let mut warnings = Vec::new();
        if a.opt_bool("fix")?.unwrap_or(false) {
            let Some(edit) = profile.fixup() else {
                return Err(ToolError::InvalidArgs(format!("{} has no fixup; it only reports", profile.id())));
            };
            let doc = self.doc(a)?.id;
            warnings = self.apply_with_warnings(doc, edit)?;
        }
        let doc = self.doc(a)?;
        let english = |w: &str| w.to_string();
        let findings = doc.preflight(profile, &english);
        let list: Vec<Value> = findings
            .iter()
            .map(|f| json!({ "severity": f.severity.label().to_lowercase(), "text": f.text, "source": f.source, "page": f.page, "fixable": f.fixable }))
            .collect();
        let text = report(&doc.name, profile, &findings, &english);
        Ok(with_warnings(json!({ "profile": profile.id(), "findings": list, "report": text }), warnings))
    }

    pub(crate) fn action_list(&self) -> Result<Value> {
        use pdfcraft_engine::actions::{Step, builtin};
        let step_json = |s: &Step| json!({ "step": s.id(), "arg": s.arg() });
        let actions: Vec<Value> = builtin()
            .iter()
            .map(|a| json!({ "name": a.name, "description": a.description, "steps": a.steps.iter().map(step_json).collect::<Vec<_>>() }))
            .collect();
        let steps: Vec<Value> = Step::all().iter().map(|s| json!({ "step": s.id(), "label": s.label(), "takes_arg": s.arg().is_some() })).collect();
        Ok(json!({ "actions": actions, "steps": steps }))
    }

    /// `action_run`: run a named action or a list of steps on each file in `paths`, writing the
    /// results into `folder`; each file is processed in its own session that keeps this
    /// session's JavaScript preference.
    pub(crate) fn action_run(&mut self, a: &Args) -> Result<Value> {
        use pdfcraft_engine::actions::{Action, Step, builtin, run_on};
        let action = if let Some(name) = a.opt_str("action")? {
            builtin()
                .into_iter()
                .find(|x| x.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| ToolError::InvalidArgs(format!("no built-in action {name:?}")))?
        } else {
            let items = a.get("steps").and_then(Value::as_array).ok_or_else(|| ToolError::InvalidArgs("give action or steps".into()))?;
            let steps = items
                .iter()
                .map(|it| {
                    let id = it["step"].as_str().unwrap_or("");
                    Step::from_id(id, it["arg"].as_str().unwrap_or("")).ok_or_else(|| ToolError::InvalidArgs(format!("unknown step {id:?}")))
                })
                .collect::<Result<Vec<_>>>()?;
            Action { name: "Custom".into(), description: String::new(), steps, builtin: false }
        };
        let folder = self.resolve(a.str("folder")?, true)?;
        std::fs::create_dir_all(&folder).map_err(|e| failed(e.to_string()))?;
        // Each file runs in its own session; it keeps this one's JavaScript preference.
        let javascript = self.session.javascript();
        let mut out = Vec::new();
        for p in a.strs("paths")? {
            let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "document.pdf".into());
            let result = self
                .resolve(p, false)
                .map_err(|e| e.to_string())
                .and_then(|src| crate::read_input_bytes(&src).map_err(|e| e.to_string()))
                .and_then(|bytes| run_on(&action, &name, std::sync::Arc::new(bytes), javascript, |_, _| {}));
            out.push(match result {
                Ok(r) => {
                    let target = crate::batch::publish(&child(&folder, &name), &r.bytes)?;
                    let mut file = json!({ "path": p, "output": target.to_string_lossy(), "log": r.log });
                    if let Some(c) = r.accessibility {
                        file["accessibility"] = json!({ "passed": c.passed, "failed": c.failed, "manual": c.manual });
                    }
                    file
                }
                Err(e) => json!({ "path": p, "error": e }),
            });
        }
        Ok(json!({ "action": action.name, "files": out }))
    }

    fn compare_ids(&self, a: &Args) -> Result<(pdfcraft_engine::DocId, pdfcraft_engine::DocId)> {
        let new = self.doc(a)?.id;
        let other = a.int("other")?;
        let old = u64::try_from(other)
            .ok()
            .and_then(|o| self.session.get(pdfcraft_engine::DocId(o)))
            .map(|d| d.id)
            .ok_or_else(|| ToolError::InvalidArgs(format!("no open document {other}")))?;
        Ok((old, new))
    }

    pub(crate) fn doc_compare(&self, a: &Args) -> Result<Value> {
        use pdfcraft_engine::compare::Kind;
        let (old, new) = self.compare_ids(a)?;
        let c = self.session.compare(old, new).map_err(failed)?;
        let limit = a.opt_int("limit")?.unwrap_or(500).max(1) as usize;
        let r2 = |r: &[f64; 4]| r.map(|v| (v * 100.0).round() / 100.0);
        let side =
            |s: &pdfcraft_engine::compare::Side| json!({ "text": s.text, "page": s.page + 1, "rects": s.rects.iter().map(r2).collect::<Vec<_>>() });
        let list: Vec<Value> = c
            .changes
            .iter()
            .take(limit)
            .map(|ch| json!({ "kind": ch.kind.label().to_lowercase(), "old": side(&ch.old), "new": side(&ch.new) }))
            .collect();
        let visual: Vec<Value> = if a.opt_bool("visual")?.unwrap_or(false) {
            self.session.compare_visual(old, new, 72.0).map_err(failed)?.iter().map(|(p, r)| json!({ "page": p + 1, "rect": r2(r) })).collect()
        } else {
            Vec::new()
        };
        Ok(json!({
            "visual": visual,
            "identical": c.identical(),
            "replaced": c.count(Kind::Replaced),
            "inserted": c.count(Kind::Inserted),
            "deleted": c.count(Kind::Deleted),
            "old_words": c.old_words,
            "new_words": c.new_words,
            "changes": list,
        }))
    }

    pub(crate) fn doc_compare_report(&self, a: &Args) -> Result<Value> {
        let (old, new) = self.compare_ids(a)?;
        let bytes = self.session.compare_report(old, new).map_err(failed)?;
        let path = self.resolve(a.str("path")?, true)?;
        write_atomic(&path, &bytes)?;
        Ok(json!({ "path": path.to_string_lossy(), "bytes": bytes.len() }))
    }

    pub(crate) fn doc_compare_mark(&mut self, a: &Args) -> Result<Value> {
        let (old, new) = self.compare_ids(a)?;
        let (n, out) = self.session.with_own_js_output(new, |s| s.mark_differences(old, new)).map_err(failed)?;
        Ok(with_warnings(json!({ "comments": n }), out.errors))
    }
}
