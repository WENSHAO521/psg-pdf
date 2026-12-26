use super::{Arc, DocInfo, DocView, Edit, HashMap, PageText, Pos2, Range, Rect, comments, pos2};

/// A text selection on one page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Selection {
    pub(super) page: usize,
    pub(super) span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Span {
    /// Reading order, between two glyph indices. `head_x` is where a drag's pointer ended (page
    /// view space), which may lie well past the head glyph, as in the empty end of a table row;
    /// `None` when the head came from a click or a command.
    Run { anchor: usize, head: usize, head_x: Option<f32> },
    /// Column select (#740): the glyphs inside a rectangle in page view space, drawn from the
    /// corner the drag started at (`rect[0..2]`) to the pointer (`rect[2..4]`).
    Column { rect: [f32; 4] },
}

impl Selection {
    pub(super) fn run(page: usize, anchor: usize, head: usize) -> Self {
        Self { page, span: Span::Run { anchor, head, head_x: None } }
    }

    fn range(anchor: usize, head: usize) -> Range<usize> {
        anchor.min(head)..anchor.max(head).saturating_add(1)
    }

    /// What a drag over table rows selects by rows, not reading order's detour down each column.
    /// Only a drag (also one after a double- or triple-click) or a ⇧-click has a pointer end; a
    /// clicked word, line or page, Select all and a command's selection keep reading order, which
    /// is the text they stand for.
    fn by_rows(text: &PageText, anchor: usize, head: usize, head_x: Option<f32>) -> Option<Vec<usize>> {
        head_x.and_then(|x| text.visual_between(anchor, head, Some(x)))
    }

    /// One rectangle per selected piece of a line, in view space (highlighting, markup quads).
    pub(super) fn rects(&self, text: &PageText) -> Vec<[f32; 4]> {
        match self.span {
            Span::Run { anchor, head, head_x } => match Self::by_rows(text, anchor, head, head_x) {
                Some(row) => text.glyph_rects(&row),
                None => text.line_rects(Self::range(anchor, head)),
            },
            Span::Column { rect } => text.glyph_rects(&text.glyphs_in(rect)),
        }
    }

    /// The selected text, as Copy puts it on the clipboard.
    pub(super) fn text(&self, text: &PageText) -> String {
        match self.span {
            Span::Run { anchor, head, head_x } => match Self::by_rows(text, anchor, head, head_x) {
                Some(row) => text.column_text(&row),
                None => text.text_of(Self::range(anchor, head)),
            },
            Span::Column { rect } => text.column_text(&text.glyphs_in(rect)),
        }
    }
}

/// The glyphs `clicks` quick clicks select around glyph `a`: two the word, three the line, more
/// the page.
pub(super) fn click_unit(text: &PageText, clicks: u32, a: usize) -> Option<(usize, usize)> {
    match clicks {
        2 => text.word_at(a),
        3 => text.line_at(a),
        _ => text.glyphs.len().checked_sub(1).map(|last| (0, last)),
    }
}

impl DocView {
    /// The text selection as markup quadrilaterals in user space: (page, quads).
    pub(crate) fn selection_quads(&self, info: &DocInfo) -> Option<(usize, Vec<[f64; 8]>)> {
        let s = self.selection?;
        let text = self.texts.get(&s.page)?;
        let page = info.pages.get(s.page)?;
        let quads: Vec<[f64; 8]> = s.rects(text).into_iter().map(|r| page.view_rect_to_quad(r)).collect();
        (!quads.is_empty()).then_some((s.page, quads))
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selection = None;
        self.actions_dismissed = None;
    }

    /// Select text on `page` from glyph `from` to glyph `to` (tests and automation).
    pub fn select_text(&mut self, page: usize, from: usize, to: usize) {
        self.all_text = false;
        self.selection = Some(Selection::run(page, from, to));
    }

    /// Screen position of the centre of glyph `glyph` on `page`, if that page is on screen and its
    /// text layer is loaded (used by UI tests and automation to aim pointer input).
    pub fn glyph_screen_pos(&self, page: usize, glyph: usize) -> Option<Pos2> {
        self.glyph_screen_rect(page, glyph).map(|r| r.center())
    }

    /// The screen rectangle of glyph `glyph` on `page`, when the page is on screen.
    pub fn glyph_screen_rect(&self, page: usize, glyph: usize) -> Option<Rect> {
        let (_, xf) = self.screen_xforms.iter().find(|(p, _)| *p == page)?;
        let g = self.texts.get(&page)?.glyphs.get(glyph)?;
        Some(xf.view_rect(g.rect))
    }

    /// Selected text, if any (⌘C).
    /// The selected text: of the pages read so far, after Select All of the document (Copy reads
    /// the others, [`DocView::pages_without_text`]).
    pub fn selected_text(&self) -> Option<String> {
        if self.all_text {
            return Some(self.whole_text(&HashMap::new())).filter(|x| !x.is_empty());
        }
        let s = self.selection?;
        let t = self.texts.get(&s.page)?;
        Some(s.text(t)).filter(|x| !x.is_empty())
    }

    /// The selection's page, its text layer and the selected glyphs in copy order, for Copy with
    /// formatting. `None` after Select All of the document and for a column selection or a table's
    /// rows, which copy plain text (rows and tab-separated cells are not paragraphs).
    pub(crate) fn selected_glyphs(&self) -> Option<(usize, Arc<PageText>, Vec<usize>)> {
        if self.all_text {
            return None;
        }
        let s = self.selection?;
        let t = self.texts.get(&s.page)?;
        let glyphs = match s.span {
            Span::Run { anchor, head, head_x } if Selection::by_rows(t, anchor, head, head_x).is_none() => {
                Selection::range(anchor, head).take(t.glyphs.len()).collect()
            }
            // A table's rows, like a column, are tab-separated cells.
            Span::Run { .. } | Span::Column { .. } => return None,
        };
        Some((s.page, t.clone(), glyphs))
    }

    /// Select every page without navigating; shared by Organize and the Pages sidebar.
    pub fn select_all_pages(&mut self) -> bool {
        self.selected = (0..self.page_count).collect();
        self.select_anchor = (self.page_count > 0).then_some(self.current);
        !self.selected.is_empty()
    }

    /// Select all words on the current page, or every page in Organize.
    pub fn select_all(&mut self) -> bool {
        if self.organize {
            return self.select_all_pages();
        }
        // Scrolling continuously, Select All takes the whole document's text (#2639); one page at
        // a time, the page shown.
        // Like the page's, true once some text is selected: the pages whose text isn't read yet are
        // read when the selection is copied.
        if self.continuous && self.page_count > 1 {
            self.selection = None;
            self.all_text = true;
            return self.selected_text().is_some();
        }
        self.all_text = false;
        let page = self.current;
        let Some(t) = self.texts.get(&page) else { return false };
        if t.glyphs.is_empty() {
            return false;
        }
        self.selection = Some(Selection::run(page, 0, t.glyphs.len() - 1));
        true
    }

    /// Pages whose text [`DocView::whole_text`] still needs: not read yet, nor failed.
    pub(crate) fn pages_without_text(&self) -> Vec<usize> {
        (0..self.page_count).filter(|p| !self.texts.contains_key(p) && !self.text_failed.contains(p)).collect()
    }

    /// The whole document's text in page order, one page after another on new lines, from the
    /// pages' text read so far and `more` (pages read for this, keyed by page).
    pub(crate) fn whole_text(&self, more: &HashMap<usize, Arc<PageText>>) -> String {
        let mut out = String::new();
        for p in 0..self.page_count {
            let Some(t) = self.texts.get(&p).or_else(|| more.get(&p)) else { continue };
            let text = t.text_of(0..t.glyphs.len());
            if text.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&text);
        }
        out
    }
}

#[derive(Clone, Copy)]
enum SelectionAction {
    Note,
    Markup(comments::CommentTool),
    Replace,
    Copy,
    Translate,
}

/// The selection bar's width before it has been laid out once (English labels).
const SELECTION_BAR_GUESS: f32 = 520.0;

/// Which of the selection bar's actions may run.
#[derive(Clone, Copy)]
pub(super) struct SelectionAllows {
    /// Comments may be added (and are shown).
    pub comment: bool,
    /// The document allows copying its text.
    pub copy: bool,
    /// An AI provider is set up, so Translate is offered (when copying is allowed).
    pub translate: bool,
}

/// The selection bar's height on a touch screen, with room to the words under it.
const TOUCH_BAR: f32 = 62.0;

/// The top of the selected words on screen.
fn rect_above(selection: &Selection, xf: &super::PageXform, text: &PageText) -> f32 {
    selection.rects(text).first().map_or(0.0, |first| xf.view_rect(*first).top())
}

/// The selection bar on a touch screen: icons a finger hits, Copy first as on every phone, which
/// fit a narrow screen in any language.
fn selection_icons(ui: &mut egui::Ui, comment: bool, copy: bool, translate: bool) -> Option<SelectionAction> {
    let mut items = vec![
        ("copy", tl!("Copy"), copy, SelectionAction::Copy),
        ("highlighter", tl!("Highlight"), comment, SelectionAction::Markup(comments::CommentTool::Highlight)),
        ("underline", tl!("Underline"), comment, SelectionAction::Markup(comments::CommentTool::Underline)),
        ("strikethrough", tl!("Strikethrough"), comment, SelectionAction::Markup(comments::CommentTool::StrikeOut)),
        ("message-square-plus", tl!("Add comment"), comment, SelectionAction::Note),
    ];
    if translate {
        items.push(("languages", tl!("Translate"), copy, SelectionAction::Translate));
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        items.into_iter().fold(None, |chosen, (icon, label, enabled, action)| {
            let clicked = ui.add_enabled_ui(enabled, |ui| crate::icons::button(ui, icon, 44.0, false, label)).inner.clicked();
            if clicked { Some(action) } else { chosen }
        })
    })
    .inner
}

/// Actions on an existing text selection, next to the selected words.
pub(super) fn selection_actions(
    ui: &mut egui::Ui,
    viewport: Rect,
    view: &mut DocView,
    info: &DocInfo,
    prefs: &comments::CommentPrefs,
    allow: SelectionAllows,
    touch: bool,
) -> bool {
    let SelectionAllows { comment: can_comment, copy: can_copy, translate: can_translate } = allow;
    if touch {
        view.paint_selection_handles(ui, viewport);
    }
    if ui.input(|input| input.pointer.is_decidedly_dragging()) {
        return false;
    }
    let Some(selection) = view.selection else {
        view.actions_dismissed = None;
        return false;
    };
    if view.actions_dismissed == Some(selection) {
        return false;
    }
    let Some(text) = view.texts.get(&selection.page) else { return false };
    let Some(xf) = view.page_xform(selection.page) else { return false };
    let Some(last) = selection.rects(text).last().copied() else { return false };
    let selected = selection.text(text);
    if selected.is_empty() {
        return false;
    }
    let rect = xf.view_rect(last);
    if !viewport.intersects(rect) {
        return false;
    }
    let id = egui::Id::unique(("text-selection-actions", view.view_key()));
    // The bar stays inside the pages' area, by the width it had last frame (its labels make it
    // wider in some languages), so it never covers a side panel; a first guess before it has one.
    let width = egui::AreaState::load(ui.ctx(), id).and_then(|a| a.size).map_or(SELECTION_BAR_GUESS, |s| s.x);
    let x = rect.left().clamp(viewport.left() + 8.0, (viewport.right() - width - 8.0).max(viewport.left() + 8.0));
    // Under a finger the bar goes over the words, clear of the handles that hang below them.
    let above = rect_above(&selection, &xf, text);
    let y = if touch && above - TOUCH_BAR > viewport.top() {
        above - TOUCH_BAR
    } else if touch {
        rect.bottom() + 30.0
    } else if rect.bottom() + 48.0 < viewport.bottom() {
        rect.bottom() + 6.0
    } else {
        (rect.top() - 44.0).max(viewport.top() + 6.0)
    };
    let mut chosen = None;
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(pos2(x, y)).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            if touch {
                chosen = selection_icons(ui, can_comment, can_copy, can_translate);
                return;
            }
            ui.horizontal(|ui| {
                for (label, action) in [
                    (tl!("Add comment"), SelectionAction::Note),
                    (tl!("Highlight"), SelectionAction::Markup(comments::CommentTool::Highlight)),
                    (tl!("Underline"), SelectionAction::Markup(comments::CommentTool::Underline)),
                    (tl!("Strikethrough"), SelectionAction::Markup(comments::CommentTool::StrikeOut)),
                    (tl!("Replace text"), SelectionAction::Replace),
                ] {
                    if ui.add_enabled(can_comment, egui::Button::new(label)).clicked() {
                        chosen = Some(action);
                    }
                }
                if ui.add_enabled(can_copy, egui::Button::new(tl!("Copy"))).clicked() {
                    chosen = Some(SelectionAction::Copy);
                }
                // With an AI provider added: translate the words in the AI assistant panel.
                // The hover says where the words go before anything is sent.
                if can_translate
                    && ui
                        .add_enabled(can_copy, egui::Button::new(tl!("Translate")))
                        .on_hover_text(tl!("Sends the selected text to the AI provider set up in Preferences"))
                        .clicked()
                {
                    chosen = Some(SelectionAction::Translate);
                }
            });
        });
    });
    let Some(action) = chosen else { return false };
    if let SelectionAction::Translate = action {
        // Like Copy, the words stay selected; the app sends them once the view borrow ends.
        view.actions_dismissed = Some(selection);
        view.translate_selection = Some(selected);
        return false;
    }
    if let SelectionAction::Copy = action {
        // Copying closes the bar but keeps the words selected, for ⌘C or a second action.
        view.actions_dismissed = Some(selection);
        return true;
    }
    let Some((page, quads)) = view.selection_quads(info) else { return false };
    let last = quads.last().copied().unwrap_or_default();
    let at = [last[2].max(last[6]), last[1].max(last[3])];
    view.clear_selection();
    match action {
        SelectionAction::Note | SelectionAction::Replace => {
            let kind = if matches!(action, SelectionAction::Replace) {
                view.comments.replace = Some(quads);
                comments::ComposerKind::Replace
            } else {
                comments::ComposerKind::TextNote { quads }
            };
            view.comments.composer = Some(comments::Composer { page, at, kind, text: String::new(), focus: true });
        }
        SelectionAction::Markup(tool) => {
            // Every markup button carries a markup tool; anything else adds nothing.
            let Some(kind) = tool.markup() else { return false };
            view.pending_edit = Some(Edit::AddAnnotation(pdfcraft_engine::NewAnnotation {
                page,
                shape: pdfcraft_engine::Shape::TextMarkup { kind, quads },
                style: prefs.style(tool),
                contents: String::new(),
                author: prefs.author.clone(),
            }));
        }
        // Copy and Translate are dispatched through the app after the view borrow ends.
        SelectionAction::Copy | SelectionAction::Translate => {}
    }
    false
}
