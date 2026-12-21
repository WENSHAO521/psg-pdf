//! Fix reading order: each tag that draws on a page, boxed and numbered in the order a screen
//! reader reaches it. A number's click selects its tag in the Tags panel, where Move tag
//! earlier and Move tag later change the order.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind};
use pdfcraft_cos::ObjRef;
use pdfcraft_engine::{DocId, ReadingBlock};

use crate::canvas::PageToolContext;
use crate::theme;

const BOX: Color32 = Color32::from_rgb(0x1B, 0x63, 0xE0);
const BADGE: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x42);

/// Pages whose order is kept at once: more than a screen shows, so scrolling back is quick.
const KEPT_PAGES: usize = 16;

#[derive(Clone, Debug, Default)]
pub(crate) struct OrderView {
    /// The boxes and numbers are drawn on the pages.
    pub(crate) shown: bool,
    /// The tag selected in the Tags panel, drawn stronger.
    pub(crate) selected: Option<ObjRef>,
    /// A number clicked on a page, for the Tags panel to select.
    pub(crate) picked: Option<ObjRef>,
    /// Each page's order for one (document, edit generation): reading it interprets the page.
    cache: Option<(DocId, u64)>,
    pages: HashMap<usize, Arc<Vec<ReadingBlock>>>,
}

impl OrderView {
    /// The tags on `page`, read again only after an edit.
    pub(crate) fn blocks(&mut self, doc: &pdfcraft_engine::Document, page: usize) -> Arc<Vec<ReadingBlock>> {
        let key = (doc.id, doc.edit_generation());
        if self.cache != Some(key) {
            self.cache = Some(key);
            self.pages.clear();
        }
        if let Some(blocks) = self.pages.get(&page) {
            return blocks.clone();
        }
        if self.pages.len() >= KEPT_PAGES {
            self.pages.clear();
        }
        let blocks = Arc::new(doc.reading_order(page).unwrap_or_default());
        self.pages.insert(page, blocks.clone());
        blocks
    }
}

/// Where the number of the block at `r` goes: inside its top-left corner, no bigger than the
/// block lets it be.
fn badge(r: Rect, zoom: f32) -> (Pos2, f32) {
    let radius = (8.0 * zoom).clamp(6.5, 10.0);
    (r.left_top(), radius)
}

/// Draw `page`'s reading order and pick the tag whose number was clicked.
pub(crate) fn paint_page(cx: PageToolContext<'_>, view: &mut OrderView) {
    if !view.shown {
        return;
    }
    let PageToolContext { ui, resp, xf, ptr, page, doc, info, .. } = cx;
    let blocks = view.blocks(doc, page);
    if blocks.is_empty() {
        return;
    }
    let painter = ui.painter();
    let zoom = xf.zoom().clamp(0.5, 3.0);
    let placed: Vec<(usize, ObjRef, Rect)> =
        blocks.iter().enumerate().filter_map(|(k, b)| b.rect.map(|r| (k, b.object, xf.user_rect_f64(info, page, r)))).collect();
    for (_, object, r) in &placed {
        let selected = view.selected == Some(*object);
        let fill = if selected { BOX.gamma_multiply(0.18) } else { BOX.gamma_multiply(0.06) };
        painter.rect_filled(*r, CornerRadius::ZERO, fill);
        painter.rect_stroke(*r, CornerRadius::ZERO, Stroke::new(if selected { 2.0 } else { 1.0 }, BOX), StrokeKind::Outside);
    }
    let mut hit = None;
    for (k, object, r) in &placed {
        let (c, radius) = badge(*r, zoom);
        let fill = if view.selected == Some(*object) { BOX } else { BADGE };
        painter.circle(c, radius, fill, Stroke::new(1.5, Color32::WHITE));
        painter.text(c, Align2::CENTER_CENTER, (k + 1).to_string(), theme::semibold(radius * 1.1), Color32::WHITE);
        if ptr.released.is_some_and(|p| p.distance(c) <= radius + 2.0) {
            hit = Some(*object);
        }
    }
    // A click on a number selects its tag; a block's own area is the page's, so text there is
    // still selected as usual.
    if resp.clicked()
        && let Some(object) = hit
    {
        view.picked = Some(object);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_sits_on_the_blocks_top_left_corner_at_any_zoom() {
        let r = Rect::from_min_max(Pos2::new(10.0, 20.0), Pos2::new(110.0, 60.0));
        let (c, small) = badge(r, 0.1);
        assert_eq!(c, Pos2::new(10.0, 20.0));
        assert!((small - 6.5).abs() < f32::EPSILON);
        assert!((badge(r, 9.0).1 - 10.0).abs() < f32::EPSILON);
    }
}
