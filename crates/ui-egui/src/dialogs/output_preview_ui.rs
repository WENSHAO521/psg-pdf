//! Print production ▸ Output preview: the current page separated into cyan, magenta, yellow and
//! black ink, each plate shown or hidden, with the total ink under the pointer (or at a marker
//! moved with the arrow keys) and the areas above a total-ink limit marked. A simulation from the
//! page as it is shown, separated on a worker so a heavy page doesn't hold up the window.

use std::sync::mpsc;

use pdfcraft_engine::output_preview::{OutputPreview, PreviewJob};

use crate::{PdfCraftApp, theme, widgets};

/// The limits offered for total area coverage, in percent.
const LIMITS: [f64; 5] = [260.0, 280.0, 300.0, 320.0, 340.0];

/// The widest and tallest the page is drawn in the dialog, in points.
const MAX_SIZE: egui::Vec2 = egui::vec2(520.0, 360.0);

/// What a separation was drawn for: the document, its edit generation, the page, and how the page
/// is shown (which layers are visible, whether comments are hidden), as a hash.
type PreviewKey = (pdfcraft_engine::DocId, u64, usize, u64);
/// What a picture was drawn with: the plates shown and the ink limit marked (as bits).
type LookKey = ([bool; 4], Option<u64>);

pub(crate) struct Draft {
    pub(crate) shown: [bool; 4],
    pub(crate) warn: bool,
    pub(crate) limit: f64,
    /// The separation for one (document, edit generation, page), and its picture for the plates
    /// and limit it was drawn with.
    preview: Option<(PreviewKey, Result<OutputPreview, String>)>,
    texture: Option<(LookKey, egui::TextureHandle)>,
    /// The separation being made on a worker, for its key.
    job: Option<(PreviewKey, mpsc::Receiver<Result<OutputPreview, String>>)>,
    /// The marker moved with the arrow keys (or put down with a click), as a share of the
    /// picture's width and height from its top-left.
    marker: Option<egui::Vec2>,
}

impl Default for Draft {
    fn default() -> Self {
        Draft { shown: [true; 4], warn: false, limit: 300.0, preview: None, texture: None, job: None, marker: None }
    }
}

impl Draft {
    pub(crate) fn clear(&mut self) {
        self.preview = None;
        self.texture = None;
        // Dropping the receiver lets a worker still running end with nobody waiting on it.
        self.job = None;
        self.marker = None;
    }

    /// Take a finished separation in, and start one for `key` if none is made or being made.
    fn update(&mut self, key: PreviewKey, job: impl FnOnce() -> Result<PreviewJob, String>, ctx: &egui::Context, inline: bool) {
        self.receive(key);
        let made = self.preview.as_ref().is_some_and(|(k, _)| *k == key);
        let making = self.job.as_ref().is_some_and(|(k, _)| *k == key);
        if made || making {
            return;
        }
        let job = match job() {
            Ok(job) => job,
            Err(e) => {
                self.preview = Some((key, Err(e)));
                self.texture = None;
                return;
            }
        };
        let (sender, receiver) = mpsc::channel();
        self.job = Some((key, receiver));
        let ctx = ctx.clone();
        let work = move || {
            let _ = sender.send(job.run());
            ctx.request_repaint();
        };
        #[cfg(not(target_arch = "wasm32"))]
        if !inline {
            if let Err(error) = std::thread::Builder::new().name("output-preview".into()).spawn(work) {
                self.job = None;
                self.preview = Some((key, Err(error.to_string())));
            }
            return;
        }
        let _ = inline;
        work();
        self.receive(key);
    }

    fn receive(&mut self, key: PreviewKey) {
        let Some((job_key, receiver)) = &self.job else { return };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(tl!("The output preview stopped unexpectedly.").into()),
        };
        if *job_key == key {
            self.preview = Some((key, result));
            self.texture = None;
        }
        self.job = None;
    }
}

/// One reading of ink, as the dialog shows it.
fn ink_line(c: [f64; 4]) -> String {
    crate::i18n::fmt(
        tl!("C {c}%  M {m}%  Y {y}%  K {k}%  Total {t}%"),
        &[
            ("c", &format!("{:.0}", c[0])),
            ("m", &format!("{:.0}", c[1])),
            ("y", &format!("{:.0}", c[2])),
            ("k", &format!("{:.0}", c[3])),
            ("t", &format!("{:.0}", c.iter().sum::<f64>())),
        ],
    )
}

/// The dialog. Returns whether it closes.
pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp) -> bool {
    let t = crate::theme::Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(tl!("Output preview")).font(theme::semibold(theme::size::LARGE_HEADING)));
    ui.add_space(4.0);
    let Some((index, id)) = app.active_ids() else { return true };
    let page = app.views.get(index).map_or(0, |v| v.current);
    let Some(doc) = app.session.get(id) else { return true };
    // Showing or hiding a layer or the comments changes the page but not the edit generation.
    let shown_as = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        doc.comments_hidden().hash(&mut h);
        for l in &doc.info.layers {
            (l.id, l.visible).hash(&mut h);
        }
        h.finish()
    };
    let key = (id, doc.edit_generation(), page, shown_as);
    // The page's shape, known before it is separated, so the dialog keeps its size meanwhile.
    let (pw, ph) = doc.info.pages.get(page).map_or((1.0, 1.0), |p| (p.width.max(1.0), p.height.max(1.0)));
    let d = &mut app.output_preview_draft;
    d.update(key, || doc.output_preview_job(page, 72.0), ui.ctx(), app.run_inline);
    let mut close = false;
    let preview = match d.preview.as_ref().filter(|(k, _)| *k == key).map(|(_, p)| p) {
        Some(Ok(p)) => Some(p.clone()),
        Some(Err(e)) => {
            ui.label(egui::RichText::new(e.as_str()).color(t.text_muted));
            return widgets::pill_button(ui, tl!("Close"), false).clicked();
        }
        None => None,
    };
    let n = (page + 1).to_string();
    ui.label(
        egui::RichText::new(match &preview {
            Some(p) => crate::i18n::fmt(tl!("Page {n}, separated for {condition}."), &[("n", &n), ("condition", &p.condition)]),
            None => crate::i18n::fmt(tl!("Separating page {n}…"), &[("n", &n)]),
        })
        .color(t.text_muted)
        .font(theme::regular(theme::size::SMALL)),
    );
    ui.label(
        egui::RichText::new(tl!("Simulated from the page as shown: spot inks appear through their process equivalents."))
            .color(t.text_faint)
            .font(theme::regular(theme::size::SMALL)),
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let names = [tl!("Cyan"), tl!("Magenta"), tl!("Yellow"), tl!("Black")];
        for (shown, name) in d.shown.iter_mut().zip(names) {
            ui.add(widgets::checkbox(shown, name));
        }
    });
    ui.horizontal(|ui| {
        ui.add(widgets::checkbox(&mut d.warn, tl!("Mark total ink above")));
        let label = |v: f64| format!("{v:.0}%");
        craft_ui::ComboBox::from_id_salt("output-preview-limit").selected_text(label(d.limit)).show_ui(ui, |ui| {
            for v in LIMITS {
                ui.selectable_value(&mut d.limit, v, label(v));
            }
        });
    });
    let limit = d.warn.then_some(d.limit);
    if let Some(preview) = &preview {
        let look = (d.shown, limit.map(f64::to_bits));
        if d.texture.as_ref().is_none_or(|(k, _)| *k != look) {
            let rgba = preview.rgba(d.shown, limit);
            let image = egui::ColorImage::from_rgba_unmultiplied([preview.width as usize, preview.height as usize], &rgba);
            d.texture = Some((look, ui.ctx().load_texture("output-preview", image, egui::TextureOptions::LINEAR)));
        }
    }
    ui.add_space(6.0);
    let avail = ui.available_width().min(MAX_SIZE.x);
    let scale = (avail / pw).min(MAX_SIZE.y / ph);
    let size = egui::vec2(pw * scale, ph * scale);
    let mut hover = None;
    let mut at_marker = None;
    match (&preview, &d.texture) {
        (Some(preview), Some((_, tex))) => {
            // Focusable, so the ink can be read from the keyboard: the arrow keys move a marker
            // (with Shift in bigger steps), and the reading there is part of the picture's name.
            let response = ui.add(egui::Image::new((tex.id(), size)).sense(egui::Sense::click()));
            if response.clicked()
                && let Some(p) = response.interact_pointer_pos()
            {
                d.marker = Some(((p - response.rect.min) / size).clamp(egui::Vec2::ZERO, egui::Vec2::splat(1.0)));
            }
            if response.has_focus() {
                let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
                ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
                let (dx, dy, big) = ui.input(|i| {
                    let axis = |minus, plus| f32::from(u8::from(i.key_pressed(plus))) - f32::from(u8::from(i.key_pressed(minus)));
                    (axis(egui::Key::ArrowLeft, egui::Key::ArrowRight), axis(egui::Key::ArrowUp, egui::Key::ArrowDown), i.modifiers.shift)
                });
                let step = if big { 0.1 } else { 0.02 };
                if d.marker.is_none() || dx != 0.0 || dy != 0.0 {
                    let at = d.marker.unwrap_or(egui::vec2(0.5, 0.5)) + egui::vec2(dx, dy) * step;
                    d.marker = Some(at.clamp(egui::Vec2::ZERO, egui::Vec2::splat(1.0)));
                }
            }
            let read = |share: egui::Vec2| {
                let x = (share.x * preview.width as f32).min(preview.width.saturating_sub(1) as f32);
                let y = (share.y * preview.height as f32).min(preview.height.saturating_sub(1) as f32);
                preview.coverage_at(x.max(0.0) as u32, y.max(0.0) as u32)
            };
            if let Some(p) = response.hover_pos() {
                hover = read((p - response.rect.min) / size);
            }
            if let Some(share) = d.marker {
                at_marker = read(share);
                let c = response.rect.min + share * size;
                let stroke = egui::Stroke::new(1.5, t.accent);
                ui.painter().circle_stroke(c, 6.0, stroke);
                ui.painter().line_segment([c - egui::vec2(10.0, 0.0), c + egui::vec2(10.0, 0.0)], stroke);
                ui.painter().line_segment([c - egui::vec2(0.0, 10.0), c + egui::vec2(0.0, 10.0)], stroke);
            }
            let name = tl!("Ink preview of the page. Use the arrow keys to read the ink at a point.");
            let label = match at_marker {
                Some(c) => format!("{name} {}", crate::i18n::fmt(tl!("At the marker: {ink}"), &[("ink", &ink_line(c))])),
                None => name.to_string(),
            };
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &label));
        }
        _ => {
            // Keep the page's place while it is separated, so nothing under it moves.
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.painter().rect_filled(rect, 0.0, t.pasteboard);
        }
    }
    ui.add_space(4.0);
    // The readings keep four rows' room, so the dialog stays one size as they come and change.
    let row = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), row * 4.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_height(row * 4.0);
        let Some(preview) = &preview else { return };
        match (hover, at_marker) {
            (Some(c), _) => ui.label(crate::i18n::fmt(tl!("Under the pointer: {ink}"), &[("ink", &ink_line(c))])),
            (None, Some(c)) => ui.label(crate::i18n::fmt(tl!("At the marker: {ink}"), &[("ink", &ink_line(c))])),
            (None, None) => ui.label(egui::RichText::new(tl!("Point at the page to read its ink.")).color(t.text_faint)),
        };
        ui.label(crate::i18n::fmt(tl!("Page average: {ink}"), &[("ink", &ink_line(preview.plate_averages()))]));
        ui.label(crate::i18n::fmt(tl!("Highest total ink: {t}%"), &[("t", &format!("{:.0}", preview.max_total()))]));
        if d.warn {
            let share = preview.share_over(d.limit) * 100.0;
            ui.label(crate::i18n::fmt(
                tl!("Above {limit}%: {share}% of the page"),
                &[("limit", &format!("{:.0}", d.limit)), ("share", &format!("{share:.1}"))],
            ));
        }
    });
    ui.add_space(8.0);
    // In a row of its own: a right-to-left layout straight in the dialog takes all the height it
    // is offered and grows the dialog every frame.
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::pill_button(ui, tl!("Close"), true).clicked() {
                close = true;
            }
        });
    });
    close
}
