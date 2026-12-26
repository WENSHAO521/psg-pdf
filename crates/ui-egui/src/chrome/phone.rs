//! The bars and panels on a phone ([`crate::on_a_phone`]), laid out as phones' PDF viewers are: the
//! document's name and what is done with the whole of it above the page, and below it, under the
//! thumb, reading, commenting, Fill & Sign, the pages and every other tool. The desktop's tab strip, mode
//! bar, rail and quick bar stay away; their commands are behind Tools and the menu.

use egui::{Align, Color32, Layout, Rect, Sense, Stroke, vec2};
use pdfcraft_engine::commands::command;

use crate::comments::{self, CommentTool};
use crate::fill_sign::FillTool;
use crate::theme::{self, Tokens};
use crate::{LeftPanel, Mode, PdfCraftApp, QuickTool, RightPanel, icons};

/// The least a finger hits well (Android's own rule).
const TOUCH: f32 = 48.0;
const TOP_BAR: f32 = 52.0;
const BOTTOM_BAR: f32 = 56.0;
/// The row of tools: each an icon over its name, which a finger can't hover to learn.
const TOOL_ROW: f32 = 54.0;
const TOOL_CELL: f32 = 66.0;
const NAME: f32 = 10.5;
/// Below this height (a phone on its side with the keyboard up) the page keeps the bars' room.
const LOW: f32 = 260.0;
/// More than Android's own bar covers at the bottom of the screen.
const KEYBOARD: f32 = 100.0;
/// The part of the screen a tool's panel takes, under the page it works on.
const TOOL_SHEET: f32 = 0.45;

/// The tools in the row above the bottom bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Row {
    #[default]
    None,
    Comment,
    Fill,
}

const COMMENT_TOOLS: [CommentTool; 11] = [
    CommentTool::Highlight,
    CommentTool::Underline,
    CommentTool::StrikeOut,
    CommentTool::Ink,
    CommentTool::Note,
    CommentTool::TextBox,
    CommentTool::Eraser,
    CommentTool::FreehandHighlight,
    CommentTool::Rectangle,
    CommentTool::Oval,
    CommentTool::Arrow,
];

const FILL_TOOLS: [FillTool; 8] =
    [FillTool::Signature, FillTool::Initials, FillTool::Text, FillTool::Date, FillTool::Check, FillTool::Cross, FillTool::Dot, FillTool::Line];

/// The panels of the open document, in the order a reader wants them.
const PANELS: [(RightPanel, &str, &str); 7] = [
    (RightPanel::Pages, "files", "Page thumbnails"),
    (RightPanel::Bookmarks, "bookmark", "Bookmarks"),
    (RightPanel::Comments, "message-square-text", "Comments"),
    (RightPanel::Attachments, "paperclip", "Attachments"),
    (RightPanel::Signatures, "signature", "Signatures"),
    (RightPanel::Layers, "layers", "Layers"),
    (RightPanel::Fields, "text-cursor-input", "Form fields"),
];

/// Home or a way back to it, the document's name, and Find, Save, Share and the menu.
pub(crate) fn top_bar(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::top("phone_top")
        .exact_size(TOP_BAR)
        .frame(egui::Frame::NONE.fill(t.chrome).inner_margin(egui::Margin::symmetric(4, 2)).stroke(Stroke::new(1.0, Color32::TRANSPARENT)))
        .show(ui, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let open = app.active.is_some();
                if open || app.combine_showing() {
                    if icons::button(ui, "chevron-left", TOUCH, false, tl!("Home")).clicked() {
                        app.go_home();
                    }
                } else {
                    ui.add_space(12.0);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    menu(app, ui);
                    if open {
                        document_actions(app, ui);
                    } else {
                        if icons::button(ui, "settings", TOUCH, false, tl!("Preferences")).clicked() {
                            app.execute("app.preferences");
                        }
                        if icons::button(ui, "plus", TOUCH, false, tl!("Open")).clicked() {
                            app.open_dialog();
                        }
                    }
                    title(app, ui, &t);
                });
            });
        });
}

/// What the bars have no button for. The desktop's menus open sideways, where a phone has no room,
/// so this is one list; whatever isn't in it is found by name with its first entry.
const MENU: [&[&str]; 3] = [
    &["view.palette", "file.open", "file.save", "file.save_as", "print.dialog", "file.properties"],
    &["view.full_screen", "view.layout.single", "view.layout.two_up", "view.continuous", "view.theme"],
    &["app.preferences", "help.check_updates", "help.about"],
];

fn menu(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let resp = icons::button(ui, "menu", TOUCH, false, tl!("Menu"));
    let chosen = egui::Popup::menu(&resp).show(|ui| {
        ui.set_width(270.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let room = (ui.ctx().content_rect().height() - TOP_BAR - 24.0).max(TOUCH);
        egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).show(ui, |ui| {
            let mut chosen = None;
            for (n, group) in MENU.into_iter().enumerate() {
                if n > 0 {
                    ui.separator();
                }
                for spec in group.iter().filter_map(|id| command(id)).filter(|spec| app.command_enabled(spec)) {
                    if menu_row(ui, spec.icon, tl!(spec.label)).clicked() {
                        chosen = Some(spec.id);
                        ui.close();
                    }
                }
            }
            chosen
        })
    });
    if let Some(id) = chosen.and_then(|shown| shown.inner.inner) {
        app.run_command(id);
    }
}

fn menu_row(ui: &mut egui::Ui, icon: &str, label: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), TOUCH - 4.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    theme::Press::track(ui, &resp).wash(ui, rect, 6, false);
    icons::paint(ui, Rect::from_center_size(rect.left_center() + vec2(22.0, 0.0), vec2(18.0, 18.0)), icon, 18.0, t.icon);
    crate::widgets::paint_left(ui, rect.left_center() + vec2(44.0, 0.0), label, theme::regular(theme::size::BODY), t.text, rect.width() - 52.0);
    resp
}

/// From the right: Share, Save while there is something to save, Find.
fn document_actions(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    if app.share.is_some() && icons::button(ui, "send", TOUCH, false, tl!("Share")).clicked() {
        app.share_document();
    }
    if app.active.is_some_and(|i| app.has_unsaved_work(i)) && icons::button(ui, "save", TOUCH, false, tl!("Save")).clicked() {
        app.run_command("file.save");
    }
    if icons::button(ui, "search", TOUCH, false, tl!("Search")).clicked() {
        app.choose_right_panel(None);
        app.run_command("edit.find");
    }
}

/// The document's name; a tap lists the open documents.
fn title(app: &mut PdfCraftApp, ui: &mut egui::Ui, t: &Tokens) {
    let size = ui.available_size();
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let name = match app.active.and_then(|i| crate::canvas::tab_label(app, i)) {
        Some(name) => name,
        None if app.combine_showing() => tl!("Combine files").to_string(),
        None => crate::brand::APP_NAME.to_string(),
    };
    let several = app.views.len() > 1;
    let room = rect.width() - if several { 22.0 } else { 4.0 };
    crate::widgets::paint_left(ui, rect.left_center(), &name, theme::semibold(theme::size::BODY), t.text, room.max(0.0));
    if several {
        icons::paint(ui, Rect::from_min_size(rect.right_center() - vec2(20.0, 8.0), vec2(16.0, 16.0)), "chevron-down", 16.0, t.icon);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
    if app.views.is_empty() {
        return;
    }
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_max_width(320.0);
        ui.spacing_mut().interact_size.y = TOUCH - 8.0;
        let mut close = None;
        for i in 0..app.views.len() {
            let Some(name) = crate::canvas::tab_label(app, i) else { continue };
            ui.horizontal(|ui| {
                let width = (ui.available_width().min(300.0) - TOUCH).max(80.0);
                let row = egui::Button::selectable(app.active == Some(i), name).truncate().min_size(vec2(width, TOUCH - 8.0));
                if ui.add_sized(vec2(width, TOUCH - 8.0), row).clicked() {
                    app.active = Some(i);
                    app.combine_tab.focused = false;
                    ui.close();
                }
                if icons::button(ui, "x", TOUCH - 8.0, false, tl!("Close")).clicked() {
                    close = Some(i);
                }
            });
        }
        if let Some(i) = close {
            app.request_close_tab(i);
            ui.close();
        }
    });
}

/// The five things a phone's viewer has under the thumb, and the row of the chosen one's tools. A
/// bar that stays away uses up its id, as an edge does in [`crate::app`]'s `keep_clear`: the page's
/// text fields keep theirs, and the focus, when the keyboard takes the bars' place.
pub(crate) fn bottom_bars(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    // The keyboard takes half of the screen; what is typed into needs the other half.
    let keyboard = ui.input(|i| i.viewport_rect().bottom() - i.content_rect().bottom()) > KEYBOARD;
    if app.active.is_none() || keyboard || ui.available_height() < LOW {
        ui.skip_ahead_auto_ids(2);
        return;
    }
    // A tool taken up from Tools or the menu shows among its like.
    match app.quick_tool {
        QuickTool::Comment(_) if !panel_open(app) => app.phone_row = Row::Comment,
        QuickTool::Fill(_) if !panel_open(app) => app.phone_row = Row::Fill,
        _ => {}
    }
    let t = Tokens::get(ui.ctx());
    let frame = egui::Frame::NONE.fill(t.chrome).stroke(Stroke::new(1.0, Color32::TRANSPARENT));
    let height = if ui.ctx().viewport_rect().height() >= crate::MIN_WINDOW_SIZE[0] { BOTTOM_BAR } else { TOUCH };
    egui::Panel::bottom("phone_bottom").exact_size(height).resizable(false).frame(frame).show(ui, |ui| sections(app, ui, &t));
    if app.phone_row != Row::None && !panel_open(app) {
        egui::Panel::bottom("phone_tools").exact_size(TOOL_ROW).resizable(false).frame(frame).show(ui, |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    match app.phone_row {
                        Row::Comment => comment_tools(app, ui),
                        Row::Fill => fill_tools(app, ui),
                        Row::None => {}
                    }
                });
            });
        });
    } else {
        ui.skip_ahead_auto_ids(1);
    }
}

fn sections(app: &mut PdfCraftApp, ui: &mut egui::Ui, t: &Tokens) {
    let row = ui.max_rect();
    let pages = app.right.is_some();
    let tools = app.mode != Mode::Read && app.left_open;
    let own = !pages && !tools;
    let items = [
        ("book-open", tl!("Read"), own && app.phone_row == Row::None),
        ("highlighter", tl!("Comments"), own && app.phone_row == Row::Comment),
        ("signature", tl!("Fill & Sign"), own && app.phone_row == Row::Fill),
        ("files", tl!("Pages"), pages),
        ("layout-grid", tl!("Tools"), !pages && tools),
    ];
    let width = row.width() / items.len() as f32;
    // On its side a phone has no height for the names.
    let labels = ui.ctx().viewport_rect().height() >= crate::MIN_WINDOW_SIZE[0];
    for (n, (icon, label, on)) in items.into_iter().enumerate() {
        let cell = Rect::from_min_size(row.min + vec2(n as f32 * width, 0.0), vec2(width, row.height()));
        let resp = ui.interact(cell, ui.scope_id().with(("section", n)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
        let press = theme::Press::track(ui, &resp);
        press.wash(ui, cell.shrink(4.0), 8, false);
        let color = if on { t.accent_text } else { t.icon };
        if labels {
            named_icon(ui, cell, icon, 22.0, label, color);
        } else {
            icons::paint(ui, Rect::from_center_size(cell.center(), vec2(22.0, 22.0)), icon, 22.0, color);
        }
        if resp.clicked() {
            choose(app, n);
        }
    }
}

/// An icon with its name under it, cut with "…" at the cell's edge.
fn named_icon(ui: &egui::Ui, cell: Rect, icon: &str, size: f32, name: &str, color: Color32) {
    icons::paint(ui, Rect::from_center_size(cell.center() - vec2(0.0, 8.0), vec2(size, size)), icon, size, color);
    let mut line = egui::text::LayoutJob::simple_singleline(name.to_string(), theme::regular(NAME), color);
    line.wrap = egui::text::TextWrapping::truncate_at_width(cell.width() - 4.0);
    let galley = ui.fonts_mut(|f| f.layout_job(line));
    let place = egui::Align2::CENTER_CENTER.anchor_size(cell.center() + vec2(0.0, 13.0), galley.size());
    ui.painter().galley(place.min, galley, color);
}

fn choose(app: &mut PdfCraftApp, section: usize) {
    if section == 3 {
        app.choose_right_panel(if app.right.is_some() { None } else { Some(RightPanel::Pages) });
        return;
    }
    app.right = None;
    if section == 4 {
        // A tool's panel leads back to the list of them all; the list closes.
        if app.mode != Mode::Read && app.left_open {
            if app.left == LeftPanel::AllTools {
                app.left_open = false;
            }
            app.left = LeftPanel::AllTools;
        } else {
            app.phone_row = Row::None;
            app.switch_mode(Mode::AllTools, app.left == LeftPanel::AllTools);
            app.left_open = true;
        }
        app.right = None;
        return;
    }
    app.switch_mode(Mode::Read, true);
    app.quick_tool = QuickTool::Select;
    app.phone_row = match section {
        1 => Row::Comment,
        2 => Row::Fill,
        _ => Row::None,
    };
    if let Some(view) = app.active.and_then(|i| app.views.get_mut(i)) {
        view.organize = false;
    }
}

fn tool_button(app: &mut PdfCraftApp, ui: &mut egui::Ui, id: &str, icon: &str, label: &str, on: bool) {
    let allowed = command(id).is_some_and(|spec| app.command_enabled(spec));
    let (cell, resp) = ui.allocate_exact_size(vec2(TOOL_CELL, TOOL_ROW - 4.0), if allowed { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, allowed, on, label));
    let t = Tokens::get(ui.ctx());
    let press = theme::Press::track(ui, &resp);
    press.wash(ui, cell.shrink(2.0), 8, on);
    let color = if !allowed {
        t.text_faint
    } else if on {
        t.accent_text
    } else {
        t.icon
    };
    named_icon(ui, cell, icon, 20.0, label, color);
    if resp.clicked() {
        if on {
            app.quick_tool = QuickTool::Select;
        } else {
            app.execute(id);
        }
        // Choosing a comment tool opens the Comments panel on the desktop: here it would cover the page.
        app.right = None;
    }
}

fn undo_redo(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    tool_button(app, ui, "edit.undo", "undo-2", tl!("Undo"), false);
    tool_button(app, ui, "edit.redo", "redo-2", tl!("Redo"), false);
}

fn comment_tools(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    if let QuickTool::Comment(tool) = app.quick_tool
        && let Some(color) = comments::quick_bar_controls(ui, tool, &mut app.comment_prefs)
    {
        app.colour_selection(color, |a| comments::made_by(a, tool));
    }
    for tool in COMMENT_TOOLS {
        let on = app.quick_tool == QuickTool::Comment(tool);
        tool_button(app, ui, tool.command(), tool.icon(), tl!(tool.label()), on);
    }
    undo_redo(app, ui);
}

fn fill_tools(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    for tool in FILL_TOOLS {
        let on = app.quick_tool == QuickTool::Fill(tool);
        // Beside each other the two need a picture each.
        let icon = if tool == FillTool::Initials { "pen-line" } else { tool.icon() };
        tool_button(app, ui, tool.command(), icon, tl!(tool.label()), on);
    }
    undo_redo(app, ui);
}

fn panel_open(app: &PdfCraftApp) -> bool {
    let tools = app.mode != Mode::Read && app.left_open;
    // Home has no panels of a document and lists the tools itself; a tool chosen there has its own.
    if app.active.is_some() { tools || app.right.is_some() } else { tools && app.left != LeftPanel::AllTools && !app.combine_showing() }
}

/// The open panel, if one is: over the whole page (the pages, the bookmarks, the list of tools), or
/// under it, for a tool that works on the page. True when it leaves no page.
pub(crate) fn panel(app: &mut PdfCraftApp, ui: &mut egui::Ui) -> bool {
    if !panel_open(app) {
        return false;
    }
    let t = Tokens::get(ui.ctx());
    let frame = egui::Frame::NONE.fill(t.panel);
    if app.active.is_some() && app.right.is_some() {
        egui::Panel::top("phone_panels").exact_size(TOUCH).frame(frame).show(ui, |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (panel, icon, label) in PANELS {
                        if icons::button(ui, icon, TOUCH, app.right == Some(panel), tl!(label)).clicked() {
                            app.choose_right_panel(Some(panel));
                        }
                    }
                });
            });
        });
        let before = app.active.and_then(|i| app.views.get(i)).is_some_and(|v| v.going_somewhere());
        egui::CentralPanel::default().frame(frame).show(ui, |ui| crate::panels::right_panel(app, ui));
        // A page, bookmark or comment chosen there is what to look at now.
        if !before && app.active.and_then(|i| app.views.get(i)).is_some_and(|v| v.going_somewhere()) {
            app.right = None;
        }
        return true;
    }
    if app.left == LeftPanel::AllTools {
        egui::CentralPanel::default().frame(frame).show(ui, |ui| crate::panels::left_panel(app, ui));
        return true;
    }
    let height = (ui.available_height() * TOOL_SHEET).round();
    egui::Panel::bottom("phone_tool").exact_size(height).resizable(false).frame(frame).show(ui, |ui| {
        crate::panels::left_panel(app, ui);
    });
    false
}

/// Where the reader is, over the page's foot: "3 / 12". A tap asks for a page.
pub(crate) fn page_pill(app: &mut PdfCraftApp, ui: &egui::Ui, area: Rect) {
    let shown = app.active_ids().and_then(|(index, id)| {
        let view = app.views.get(index).filter(|v| !v.organize)?;
        Some((index, view.current, app.session.get(id)?.info.pages.len()))
    });
    let Some((index, current, count)) = shown else {
        // The question is modal, so it can't be left unasked.
        app.phone_page = None;
        return;
    };
    let t = Tokens::get(ui.ctx());
    let text = format!("{} / {count}", (current + 1).min(count));
    let clicked = egui::Area::new(egui::Id::unique("phone-page"))
        .order(egui::Order::Middle)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(area.center_bottom() - vec2(0.0, 10.0))
        .show(ui.ctx(), |ui| {
            let galley = ui.painter().layout_no_wrap(text.clone(), theme::medium(theme::size::SMALL), t.text);
            let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(28.0, 14.0), Sense::click());
            let line = Stroke::new(1.0, t.border);
            ui.painter().rect(rect, rect.height() / 2.0, t.card, line, egui::StrokeKind::Inside);
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, t.text);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {text}", tl!("Page"))));
            resp.clicked()
        })
        .inner;
    if clicked {
        app.phone_page = Some(String::new());
    }
    ask_page(app, ui.ctx(), index, count);
}

/// The page asked for, typed on the phone's number keys.
fn ask_page(app: &mut PdfCraftApp, ctx: &egui::Context, index: usize, count: usize) {
    let Some(mut typed) = app.phone_page.take() else { return };
    let mut done = false;
    let shown = egui::Modal::new(egui::Id::unique("phone-go-to-page")).show(ctx, |ui| {
        ui.set_width(220.0);
        let field = ui.add_sized(
            vec2(ui.available_width(), TOUCH),
            egui::TextEdit::singleline(&mut typed).hint_text(format!("1-{count}")).align(egui::Align2::CENTER_CENTER),
        );
        field.request_focus();
        ui.horizontal(|ui| {
            done |= crate::widgets::pill_button(ui, tl!("OK"), true).clicked();
            if crate::widgets::pill_button(ui, tl!("Cancel"), false).clicked() {
                ui.close();
            }
        });
        done |= ui.input(|i| i.key_pressed(egui::Key::Enter));
    });
    if done {
        if let (Ok(page), Some(view)) = (typed.trim().parse::<usize>(), app.views.get_mut(index)) {
            view.go_to_page(page.clamp(1, count.max(1)) - 1);
        }
    } else if !shown.should_close() {
        app.phone_page = Some(typed);
    }
}
