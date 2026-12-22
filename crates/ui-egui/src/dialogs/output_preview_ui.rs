//! Print production ▸ Output preview: the current page separated into cyan, magenta, yellow and
//! black ink, each plate shown or hidden, with the total ink under the pointer and the areas
//! above a total-ink limit marked. A simulation from the page as it is shown.

use pdfcraft_engine::output_preview::OutputPreview;

use crate::{PdfCraftApp, theme, widgets};

/// The limits offered for total area coverage, in percent.
const LIMITS: [f64; 5] = [260.0, 280.0, 300.0, 320.0, 340.0];

/// What a separation was drawn for: the document, its edit generation and the page.
type PreviewKey = (pdfcraft_engine::DocId, u64, usize);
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
}

impl Default for Draft {
    fn default() -> Self {
        Draft { shown: [true; 4], warn: false, limit: 300.0, preview: None, texture: None }
    }
}

impl Draft {
    pub(crate) fn clear(&mut self) {
        self.preview = None;
        self.texture = None;
    }
}

/// The dialog. Returns whether it closes.
pub(crate) fn body(ui: &mut egui::Ui, app: &mut PdfCraftApp) -> bool {
    let t = crate::theme::Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(tl!("Output preview")).font(theme::semibold(theme::size::LARGE_HEADING)));
    ui.add_space(4.0);
    let Some((index, id)) = app.active_ids() else { return true };
    let page = app.views.get(index).map_or(0, |v| v.current);
    let Some(doc) = app.session.get(id) else { return true };
    let key = (id, doc.edit_generation(), page);
    let d = &mut app.output_preview_draft;
    if d.preview.as_ref().is_none_or(|(k, _)| *k != key) {
        d.preview = Some((key, doc.output_preview(page, 72.0)));
        d.texture = None;
    }
    let mut close = false;
    let preview = match d.preview.as_ref().map(|(_, p)| p) {
        Some(Ok(p)) => p.clone(),
        Some(Err(e)) => {
            ui.label(egui::RichText::new(e.as_str()).color(t.text_muted));
            return widgets::pill_button(ui, tl!("Close"), false).clicked();
        }
        None => return true,
    };
    ui.label(
        egui::RichText::new(crate::i18n::fmt(
            tl!("Page {n}, separated for {condition}."),
            &[("n", &(page + 1).to_string()), ("condition", &preview.condition)],
        ))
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
    let look = (d.shown, limit.map(f64::to_bits));
    if d.texture.as_ref().is_none_or(|(k, _)| *k != look) {
        let rgba = preview.rgba(d.shown, limit);
        let image = egui::ColorImage::from_rgba_unmultiplied([preview.width as usize, preview.height as usize], &rgba);
        d.texture = Some((look, ui.ctx().load_texture("output-preview", image, egui::TextureOptions::LINEAR)));
    }
    ui.add_space(6.0);
    let avail = ui.available_width().min(520.0);
    let scale = (avail / preview.width.max(1) as f32).min(360.0 / preview.height.max(1) as f32);
    let size = egui::vec2(preview.width as f32 * scale, preview.height as f32 * scale);
    let mut hover = None;
    if let Some((_, tex)) = &d.texture {
        let response = ui.add(egui::Image::new((tex.id(), size)).sense(egui::Sense::hover()));
        if let Some(p) = response.hover_pos() {
            let rel = (p - response.rect.min) / scale;
            hover = preview.coverage_at(rel.x.max(0.0) as u32, rel.y.max(0.0) as u32);
        }
    }
    let line = |c: [f64; 4]| {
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
    };
    ui.add_space(4.0);
    match hover {
        Some(c) => ui.label(crate::i18n::fmt(tl!("Under the pointer: {ink}"), &[("ink", &line(c))])),
        None => ui.label(egui::RichText::new(tl!("Point at the page to read its ink.")).color(t.text_faint)),
    };
    ui.label(crate::i18n::fmt(tl!("Page average: {ink}"), &[("ink", &line(preview.plate_averages()))]));
    ui.label(crate::i18n::fmt(tl!("Highest total ink: {t}%"), &[("t", &format!("{:.0}", preview.max_total()))]));
    if d.warn {
        let share = preview.share_over(d.limit) * 100.0;
        ui.label(crate::i18n::fmt(
            tl!("Above {limit}%: {share}% of the page"),
            &[("limit", &format!("{:.0}", d.limit)), ("share", &format!("{share:.1}"))],
        ));
    }
    ui.add_space(8.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if widgets::pill_button(ui, tl!("Close"), true).clicked() {
            close = true;
        }
    });
    close
}
