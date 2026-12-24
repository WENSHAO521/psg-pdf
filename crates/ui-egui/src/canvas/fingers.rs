//! What lies under a finger on the pages, and what fingers do there that a mouse has no event for
//! (`platform::touch` reads the touches).

use egui::{Pos2, Rect, pos2, vec2};

use super::selection::{Selection, Span};
use super::{DocView, Fit, PageText, PageXform};
use crate::touch::{Ask, Held, Under};
use crate::{PdfCraftApp, QuickTool, comments};

/// How near a finger has to be to a selection handle, in points.
const HANDLE_REACH: f32 = 24.0;
const HANDLE_RADIUS: f32 = 8.0;
/// Room around the selected comment for its own handles.
const COMMENT_REACH: f32 = 18.0;
/// A double tap zooms this much past the page's width.
const DOUBLE_TAP_ZOOM: f32 = 2.0;

/// How far from the words a finger may start and still mean them, in points: half a line, or the
/// gap between two.
const TEXT_REACH: f32 = 14.0;

/// Whether a finger at `pos` means the page's text there.
pub(super) fn near_text(text: &PageText, xf: &PageXform, pos: Pos2) -> bool {
    let (x, y) = xf.screen_to_view(pos);
    text.nearest(x, y).and_then(|n| text.glyphs.get(n)).is_some_and(|glyph| xf.view_rect(glyph.rect).expand(TEXT_REACH).contains(pos))
}

impl PdfCraftApp {
    /// The touches on the pages, read as a phone's viewer reads them ([`Self::touch`]).
    pub(crate) fn read_touch(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let now = raw.time.unwrap_or_else(|| ctx.input(|i| i.time));
        let seen: Vec<_> = raw.events.iter().filter_map(|e| if let egui::Event::Touch { phase, pos, .. } = e { Some((*phase, *pos)) } else { None }).collect();
        let mut reader = std::mem::take(&mut self.fingers);
        // Asked where a touch begins, which is where all of it acts.
        let on = std::cell::Cell::new(self.fingers_on);
        let (asks, wake) = reader.read(&mut raw.events, now, |pos| {
            let view = self.view_at(pos);
            on.set(view.map(DocView::view_key));
            view.map_or(Under::Elsewhere, |view| self.under_finger(ctx, view, pos))
        });
        self.fingers = reader;
        if !seen.is_empty() {
            log::info!("DEBUGTOUCH now {now:.3} dt {:.3} {seen:?} asks {asks:?} on {:?} under {:?}", ctx.input(|i| i.unstable_dt), on.get(), seen.first().and_then(|(_, p)| self.view_at(*p).map(|v| self.under_finger(ctx, v, *p))));
        }
        self.fingers_on = on.get();
        if let Some(seconds) = wake {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(seconds.max(0.0)));
        }
        if asks.contains(&Ask::Abandon) {
            crate::touch::abandon_press(ctx);
            for view in &mut self.views {
                // As Escape does: the markup a selection's end would make is not made.
                if view.selection_drag {
                    view.clear_selection();
                }
                view.cancel_pointer_gestures();
            }
        }
        let Some(view) = self.views.iter_mut().find(|view| Some(view.view_key()) == self.fingers_on) else { return };
        for ask in asks {
            match ask {
                Ask::Abandon => {}
                Ask::Word(pos) => {
                    // The press that follows is then the double click's second.
                    view.clicks = 1;
                    view.last_press_time = now;
                    view.last_press_pos = Some(pos);
                }
                Ask::ToggleZoom(pos) => view.toggle_zoom_at(pos),
                Ask::MoveSelectionEnd { start, to } => view.move_selection_end(start, to),
            }
        }
    }

    /// The view whose pages are at `pos`: split view and a comparison show two.
    fn view_at(&self, pos: Pos2) -> Option<&DocView> {
        self.views_on_screen().into_iter().filter_map(|i| self.views.get(i)).find(|view| view.viewport_rect().contains(pos))
    }

    fn under_finger(&self, ctx: &egui::Context, view: &DocView, pos: Pos2) -> Under {
        // A bar, menu or window over the pages, or a panel beside them.
        let covered = ctx.layer_id_at(pos).is_some_and(|layer| layer.order != egui::Order::Background);
        if covered || self.modal_open() || self.palette_open || egui::Popup::is_any_open(ctx) {
            return Under::Elsewhere;
        }
        if view.organize {
            return Under::Page { held: Held::PickUp };
        }
        if self.quick_tool == QuickTool::Select
            && let Some((start, end)) = view.selection_handles()
        {
            let reach = |handle: Pos2| Some(handle.distance(pos)).filter(|d| *d <= HANDLE_REACH);
            match (reach(start), reach(end)) {
                (Some(s), Some(e)) => return Under::SelectionEnd { start: s < e },
                (Some(_), None) => return Under::SelectionEnd { start: true },
                (None, Some(_)) => return Under::SelectionEnd { start: false },
                (None, None) => {}
            }
        }
        if self.on_selected_comment(view, pos) {
            return Under::Drag;
        }
        let places_on_a_tap = match self.quick_tool {
            QuickTool::Select | QuickTool::Hand | QuickTool::Stamp(_) | QuickTool::CustomStamp(_) => true,
            QuickTool::Fill(tool) => tool != crate::fill_sign::FillTool::Line,
            QuickTool::Comment(tool) => tool == comments::CommentTool::Note,
            _ => false,
        };
        if !places_on_a_tap {
            return Under::Drag;
        }
        let word = self.quick_tool == QuickTool::Select && view.word_under(pos);
        Under::Page { held: if word { Held::Word } else { Held::Menu } }
    }

    /// Whether a drag here is the selected comment's: it, or a handle around it.
    fn on_selected_comment(&self, view: &DocView, pos: Pos2) -> bool {
        let Some((page, index)) = view.comments.selected else { return false };
        let (Some(doc), Some(xf)) = (self.session.get(view.id), view.page_xform(page)) else { return false };
        doc.info.annotations.iter().find(|a| a.page == page && a.index == index).is_some_and(|a| {
            // Text markup doesn't move.
            a.quads.is_empty() && xf.user_rect(&doc.info, page, a.rect).expand(COMMENT_REACH).contains(pos)
        })
    }
}

impl DocView {
    fn word_under(&self, pos: Pos2) -> bool {
        self.screen_xforms.iter().find(|(_, xf)| xf.rect.contains(pos)).is_some_and(|(page, xf)| {
            let (x, y) = xf.screen_to_view(pos);
            self.texts.get(page).is_some_and(|text| text.glyph_at(x, y).is_some())
        })
    }

    /// Zooms in where the page was tapped, or back out to its width.
    fn toggle_zoom_at(&mut self, pos: Pos2) {
        // The page's width in the window, whichever way the zoom was set.
        let Some((_, xf)) = self.screen_xforms.iter().find(|(_, xf)| xf.rect.contains(pos)) else { return };
        let fits = self.zoom * (self.viewport_w - 2.0 * self.side()) / xf.rect.width().max(1.0);
        if self.zoom > fits * 1.1 {
            self.set_fit(Fit::Width);
        } else {
            self.zoom_at(fits * DOUBLE_TAP_ZOOM, pos);
        }
    }

    /// Where the selected text's two handles are on screen: under its first glyph and its last one.
    fn selection_handles(&self) -> Option<(Pos2, Pos2)> {
        let (page, first, last) = self.selection_ends()?;
        let (first, last) = (self.glyph_screen_rect(page, first)?, self.glyph_screen_rect(page, last)?);
        Some((first.left_bottom() + vec2(0.0, HANDLE_RADIUS), last.right_bottom() + vec2(0.0, HANDLE_RADIUS)))
    }

    fn selection_ends(&self) -> Option<(usize, usize, usize)> {
        let Selection { page, span: Span::Run { anchor, head, .. } } = self.selection? else { return None };
        Some((page, anchor.min(head), anchor.max(head)))
    }

    /// Moves one end of the selected text to the glyph above the finger, not past the other end.
    fn move_selection_end(&mut self, start: bool, to: Pos2) {
        let Some((page, first, last)) = self.selection_ends() else { return };
        let (Some(xf), Some(text)) = (self.page_xform(page), self.texts.get(&page)) else { return };
        // The handle hangs below the line it belongs to.
        let height = self.glyph_screen_rect(page, if start { first } else { last }).map_or(0.0, |r| r.height());
        let (x, y) = xf.screen_to_view(pos2(to.x, to.y - HANDLE_RADIUS - height / 2.0));
        let Some(glyph) = text.nearest(x, y) else { return };
        self.selection = Some(if start { Selection::run(page, glyph.min(last), last) } else { Selection::run(page, first, glyph.max(first)) });
    }

    /// Draws the selected text's handles.
    pub(super) fn paint_selection_handles(&self, ui: &egui::Ui, area: Rect) {
        let color = crate::theme::Tokens::get(ui.ctx()).accent;
        let Some((start, end)) = self.selection_handles() else { return };
        let painter = ui.painter().with_clip_rect(area);
        for (handle, side) in [(start, -1.0), (end, 1.0)] {
            // A drop: round, with its corner at the text.
            let centre = handle + vec2(side * HANDLE_RADIUS, 0.0);
            painter.circle_filled(centre, HANDLE_RADIUS, color);
            painter.rect_filled(Rect::from_two_pos(centre, handle - vec2(0.0, HANDLE_RADIUS)), 0.0, color);
        }
    }
}
