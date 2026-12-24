//! Home tab: recommended tools, open card, pinned folders and recent files (local only, never
//! another app's list).

use egui::{Align2, CornerRadius, Rect, Sense, vec2};
use pdfcraft_engine::catalog;

use crate::theme::{self, Tokens};
use crate::{PdfCraftApp, icons, panels::human_size, widgets};

pub mod folders_ui;

/// The quick actions under Home's drop zone: tool panels people open a document for.
const QUICK: [&str; 5] = ["create", "combine", "export", "fill_sign", "scan"];

const RECOMMENDED: [&str; 5] = ["organize", "comment", "form", "edit", "protect"];

/// A soft shadow that rises on hover and settles when the card is pressed.
pub(crate) fn card_lift(ui: &egui::Ui, t: &Tokens, rect: Rect, press: theme::Press) {
    let lift = press.hover * (1.0 - press.down);
    if lift > 0.04 {
        let shadow = egui::Shadow { offset: [0, 3], blur: (14.0 * lift) as u8, spread: 0, color: t.page_shadow.gamma_multiply(0.85 * lift) };
        ui.painter().add(shadow.as_shape(rect, CornerRadius::same(crate::theme::radius::DIALOG)));
    }
}

/// The room between tool cards.
const CARD_GAP: f32 = 14.0;

/// How wide a tool card is in a row `room` wide. A phone's rows are filled, by two cards or by one,
/// where cards of one size would leave half of the screen empty.
fn card_width(phone: bool, room: f32) -> f32 {
    let half = (room - CARD_GAP) / 2.0;
    match (phone, half >= 145.0) {
        (false, _) => 190.0,
        (true, true) => half.floor(),
        (true, false) => room.floor(),
    }
}

/// Render a single tool card with the standard lift, styling, icon, title, description, and action.
/// If `allow_unpin` is true, an unpin button is always accessible in the top right corner.
fn tool_card(
    app: &mut PdfCraftApp,
    ui: &mut egui::Ui,
    t: &Tokens,
    g: &'static catalog::ToolGroup,
    width: f32,
    allow_unpin: bool,
) -> Option<&'static str> {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 104.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!(g.label)));
    let press = theme::Press::track(ui, &resp);
    card_lift(ui, t, rect, press);
    let fill = press.fill(t.card, t.hover, t.pressed);
    // Fill alone: no hairlines in the "paper" frame.
    ui.painter().rect_filled(rect, CornerRadius::same(crate::theme::radius::DIALOG), fill);
    let body = rect.translate(press.offset());
    icons::paint(ui, Rect::from_min_size(body.min + vec2(14.0, 14.0), vec2(22.0, 22.0)), g.icon, 21.0, theme::tool_tint(t, false));

    let mut unpin_clicked = false;
    if allow_unpin {
        let unpin_rect = Rect::from_center_size(body.right_top() + vec2(-18.0, 18.0), vec2(22.0, 22.0));
        let unpin_resp = ui.interact(unpin_rect, ui.scope_id().with(("unpin_card_btn", g.id)), Sense::click());
        unpin_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Unpin tool")));
        if unpin_resp.hovered() {
            ui.painter().rect_filled(unpin_rect, CornerRadius::same(crate::theme::radius::SMALL), t.pressed);
        }
        icons::paint(ui, unpin_rect.shrink(4.0), "x", 14.0, t.icon);
        if unpin_resp.on_hover_text(tl!("Unpin from Home")).clicked() {
            unpin_clicked = true;
        }
    }

    let mut title_job = egui::text::LayoutJob::simple_singleline(tl!(g.label).to_owned(), theme::semibold(crate::theme::size::BODY), t.text);
    title_job.wrap = egui::text::TextWrapping { max_width: body.width() - 58.0, max_rows: 1, break_anywhere: true, ..Default::default() };
    let title = ui.fonts_mut(|f| f.layout_job(title_job));
    let title_elided = title.elided;
    ui.painter().galley(body.min + vec2(44.0, 25.0 - title.size().y * 0.5), title, t.text);
    let blurb = g.sections.first().map(|s| s.items.iter().take(3).map(|i| tl!(i.label)).collect::<Vec<_>>().join(" · ")).unwrap_or_default();
    // Fixed-height cards must leave room for their action in every language.
    let mut job = egui::text::LayoutJob::simple(blurb.clone(), theme::regular(crate::theme::size::SMALL), t.text_muted, body.width() - 28.0);
    job.wrap.max_rows = 2;
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let blurb_elided = galley.elided;
    ui.painter().galley(body.min + vec2(14.0, 46.0), galley, t.text_muted);
    ui.painter().text(
        body.left_bottom() + vec2(14.0, -14.0),
        Align2::LEFT_CENTER,
        tl!("Use now"),
        theme::medium(crate::theme::size::SMALL),
        t.accent_text,
    );
    let resp = if title_elided || blurb_elided { resp.on_hover_text(format!("{}\n{blurb}", tl!(g.label))) } else { resp };
    if unpin_clicked {
        Some(g.id)
    } else {
        if theme::hand(resp).clicked() {
            app.select_tool(g.id);
        }
        None
    }
}

/// Draw the Home page. It is centred on documents: the way to open one and the recent files come
/// first, then the tools, pinned tools and watched folders, and last the product card and the
/// privacy note.
/// Home's head, as the Panopage "paper" frame has it: the welcome, the headline, a drop zone with
/// the page's one primary action, and a row of quick actions, all centred on the window.
fn hero(app: &mut PdfCraftApp, ui: &mut egui::Ui, t: &Tokens) {
    let full = ui.available_width();
    let centred = |ui: &mut egui::Ui, width: f32, height: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
        let (rect, _) = ui.allocate_exact_size(vec2(full, height), Sense::hover());
        let inner = Rect::from_center_size(rect.center(), vec2(width.min(full), height));
        // A child that doesn't move the cursor: the row's own allocation above did.
        add(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center))));
    };
    if app.phone {
        // The files come first on a phone: the button to open one, then the recent ones.
        centred(ui, full, 44.0, &mut |ui| {
            let button = psg_desktop_ui::widgets::ButtonKind::Primary;
            ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                if psg_desktop_ui::widgets::button_large(ui, button, tl!("Open file")).clicked() {
                    app.open_dialog();
                }
            });
        });
        return;
    }
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(tl!("Welcome to Panopage")).color(t.text_muted).font(theme::medium(crate::theme::size::HEADING)));
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tl!("Open, organize and publish your PDFs.")).color(t.text).font(theme::semibold(crate::theme::size::DISPLAY)));
        ui.label(
            egui::RichText::new(tl!("An open-source PDF workbench — local, private, and scriptable."))
                .color(t.text_muted)
                .font(theme::regular(crate::theme::size::BODY)),
        );
    });
    ui.add_space(18.0);
    // The drop zone: a card without an outline (no hairlines in the "paper" frame). A PDF dropped
    // anywhere on the window opens; this says so and holds the Open button.
    let zone_w = full.min(760.0);
    let font = theme::regular(crate::theme::size::HEADING);
    let prompt = tl!("Drop a PDF here, or");
    let prompt_w = widgets::text_width(ui, prompt, &font);
    // The button's own width: its label in the button font, its padding, and its least width.
    let button_w = (widgets::text_width(ui, tl!("Open file"), &theme::semibold(crate::theme::size::BODY)) + 2.0 * ui.spacing().button_padding.x)
        .max(2.0 * psg_brand::size::CONTROL_LARGE);
    let content_w = 22.0 + 10.0 + prompt_w + 10.0 + button_w;
    // Where the page is narrower than the prompt and the button side by side (a small window
    // with the tool list open), the button goes under the prompt, which wraps.
    let stacked = content_w > zone_w - 24.0;
    let zone_h = if stacked { 150.0 } else { 112.0 };
    let (row, _) = ui.allocate_exact_size(vec2(full, zone_h), Sense::hover());
    let zone = Rect::from_center_size(row.center(), vec2(zone_w, zone_h));
    ui.painter().rect_filled(zone, CornerRadius::same(psg_brand::radius::SHEET), t.card);
    let open_button = |app: &mut PdfCraftApp, ui: &mut egui::Ui| {
        // The page's one primary action (PSG Desktop Design System).
        let open = psg_desktop_ui::widgets::button_large(ui, psg_desktop_ui::widgets::ButtonKind::Primary, tl!("Open file"));
        if theme::hand(open).on_hover_text(crate::commands::command_tip(ui.ctx(), tl!("Open a PDF ({key})"), "file.open")).clicked() {
            app.open_dialog();
        }
    };
    if stacked {
        let content = zone.shrink2(vec2(12.0, 14.0));
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Center)));
        let (icon, _) = ui.allocate_exact_size(egui::Vec2::splat(22.0), Sense::hover());
        icons::paint(ui, icon, "cloud-upload", 22.0, t.icon);
        ui.add(egui::Label::new(egui::RichText::new(prompt).font(font.clone()).color(t.text_muted)).wrap());
        open_button(app, ui);
    } else {
        let content = Rect::from_center_size(zone.center(), vec2(content_w.min(zone_w - 24.0), 44.0));
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::left_to_right(egui::Align::Center)));
        ui.spacing_mut().item_spacing.x = 10.0;
        let (icon, _) = ui.allocate_exact_size(egui::Vec2::splat(22.0), Sense::hover());
        icons::paint(ui, icon, "cloud-upload", 22.0, t.icon);
        ui.label(egui::RichText::new(prompt).font(font.clone()).color(t.text_muted));
        open_button(app, ui);
    }
    ui.add_space(14.0);
    // Quick actions: each a pill that opens its tool's panel.
    let groups: Vec<&'static catalog::ToolGroup> = QUICK.iter().filter_map(|id| catalog::group(id)).collect();
    let chip_font = theme::medium(crate::theme::size::BODY);
    let widths: Vec<f32> = groups.iter().map(|g| 14.0 + 16.0 + 8.0 + widgets::text_width(ui, tl!(g.label), &chip_font) + 16.0).collect();
    // As many to a centred row as the page has room for, so a narrow window wraps them rather
    // than cutting the last ones off at its edge.
    let room = ui.available_width();
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.0;
    for (k, w) in widths.iter().enumerate() {
        if used > 0.0 && used + 10.0 + w > room {
            rows.push(Vec::new());
            used = 0.0;
        }
        used += if used > 0.0 { 10.0 + w } else { *w };
        if let Some(row) = rows.last_mut() {
            row.push(k);
        }
    }
    for row in rows {
        let total = row.iter().map(|k| widths[*k]).sum::<f32>() + 10.0 * (row.len().saturating_sub(1)) as f32;
        centred(ui, total, 40.0, &mut |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for &k in &row {
                let (g, w) = (groups[k], widths[k]);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 36.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!(g.label)));
                let press = theme::Press::track(ui, &resp);
                ui.painter().rect_filled(rect, CornerRadius::same(crate::theme::radius::PILL), press.fill(t.card, t.hover, t.pressed));
                let body = rect.translate(press.offset());
                let icon = Rect::from_center_size(egui::pos2(body.left() + 14.0 + 8.0, body.center().y), egui::Vec2::splat(16.0));
                icons::paint(ui, icon, g.icon, 16.0, t.icon);
                ui.painter().text(egui::pos2(icon.right() + 8.0, body.center().y), Align2::LEFT_CENTER, tl!(g.label), chip_font.clone(), t.text);
                if theme::hand(resp).clicked() {
                    app.select_tool(g.id);
                }
            }
        });
    }
}

pub fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let side = if app.phone { 16 } else { 36 };
        egui::Frame::NONE.inner_margin(egui::Margin { left: side, right: side, top: side.min(28), bottom: 28 }).show(ui, |ui| {
            hero(app, ui, &t);
            ui.add_space(22.0);

            let mut clear = false;
            // Preferences can turn the list off (#5572).
            if app.recent_limit > 0 {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(tl!("Recent")).font(theme::semibold(crate::theme::size::LARGE_HEADING)));
                    if !app.recent.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let resp = widgets::ghost_button(ui, "trash-2", tl!("Clear"));
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Clear Recent Files")));
                            clear = resp.on_hover_text(tl!("Clear Recent Files")).clicked();
                        });
                    }
                });
                ui.add_space(8.0);
                if app.recent.is_empty() && !app.touch {
                    ui.label(egui::RichText::new(tl!("Files you open in Panopage appear here. Drop a PDF anywhere to open it.")).color(t.text_muted));
                }
            }
            let mut open = None;
            let mut remove = None;
            for r in app.recent.iter().take(app.recent_limit) {
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &r.name));
                let press = theme::Press::track(ui, &resp);
                // The row, not its response: the pointer stays "in" the row over its remove button.
                let hovered = ui.rect_contains_pointer(rect);
                if hovered && press.hover < 0.04 && press.down < 0.04 {
                    // The remove button sits in the row, so the row response may not be hovered.
                    ui.painter().rect_filled(rect, CornerRadius::same(crate::theme::radius::CARD), t.hover);
                } else {
                    press.wash(ui, rect, 8, false);
                }
                // A finger hovers over nothing: the button is always there for it.
                if hovered || app.touch {
                    // Remove just this file from the list (#430); the file itself is untouched.
                    let x_rect = Rect::from_center_size(rect.right_center() - vec2(26.0, 0.0), vec2(28.0, 28.0));
                    let x = ui.interact(x_rect, ui.scope_id().with(("remove-recent", &r.path)), Sense::click());
                    let label = crate::i18n::fmt(tl!("Remove {name} from Recent"), &[("name", &r.name)]);
                    x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                    if x.hovered() {
                        ui.painter().rect_filled(x_rect, CornerRadius::same(crate::theme::radius::CONTROL), t.pressed);
                    }
                    icons::paint(ui, x_rect.shrink(6.0), "x", 16.0, t.icon);
                    if x.on_hover_text(tl!("Remove from Recent")).clicked() {
                        remove = Some(r.path.clone());
                    }
                }
                let body = rect.translate(press.offset());
                icons::paint(
                    ui,
                    Rect::from_min_size(body.min + vec2(10.0, 11.0), vec2(24.0, 24.0)),
                    "file-text",
                    22.0,
                    egui::Color32::from_rgb(0xE0, 0x3E, 0x3E),
                );
                let size =
                    format!("{}  ·  {}", crate::i18n::trn(crate::i18n::current(), r.pages as u64, "{n} page", "{n} pages"), human_size(r.size));
                // Under the name on a phone, which has no room beside it. Else on the right, where the
                // remove button keeps its room, with the path under the name.
                let (under, end) = if app.phone {
                    (size.as_str(), body.right() - 48.0)
                } else {
                    let place = body.right_center() - vec2(48.0, 0.0);
                    let detail = ui.painter().text(place, Align2::RIGHT_CENTER, &size, theme::regular(crate::theme::size::SMALL), t.text_muted);
                    (if cfg!(target_os = "android") { "" } else { r.path.as_str() }, detail.left() - 16.0)
                };
                // The name and path stop short of the page count; hovering shows the whole path.
                let width = end - (body.left() + 46.0);
                widgets::row_text(ui, body.min + vec2(46.0, 15.0), r.name.as_str(), theme::medium(crate::theme::size::BODY), t.text, width);
                widgets::row_text(ui, body.min + vec2(46.0, 32.0), under, theme::regular(crate::theme::size::CAPTION), t.text_faint, width);
                if theme::hand(resp).on_hover_text(if cfg!(target_os = "android") { &r.name } else { &r.path }).clicked() {
                    open = Some(r.path.clone());
                }
            }
            if let Some(p) = open {
                app.open_recent(&p);
            }
            if let Some(p) = remove {
                app.recent.retain(|r| r.path != p);
            }
            if clear {
                app.execute("file.clear_recent");
            }
            ui.add_space(26.0);
            // A sheet in the panel colour holding white cards, without outlines.
            egui::Frame::NONE.fill(t.panel).corner_radius(CornerRadius::same(psg_brand::radius::SHEET)).inner_margin(egui::Margin::same(18)).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(tl!("Recommended tools")).font(theme::semibold(crate::theme::size::HEADING)));
                    ui.add_space(10.0);
                    let width = card_width(app.phone, ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(CARD_GAP, CARD_GAP);
                        for id in RECOMMENDED {
                            if app.is_tool_pinned(id) {
                                continue;
                            }
                            let Some(g) = catalog::group(id) else { continue };
                            tool_card(app, ui, &t, g, width, false);
                        }
                    });
                },
            );

            ui.add_space(26.0);
            let mut unpin_tool = None;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tl!("Pinned Tools")).font(theme::semibold(crate::theme::size::LARGE_HEADING)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::ghost_button(ui, "pin", tl!("Pin a tool…")).clicked() {
                        app.dialog = Some(crate::Dialog::PinTool);
                    }
                });
            });
            ui.add_space(4.0);
            if app.pinned_tools.is_empty() {
                ui.label(egui::RichText::new(tl!("Pin your favorite tools here for quick access.")).color(t.text_muted));
            } else {
                ui.add_space(6.0);
                let pinned = app.pinned_tools.clone();
                let width = card_width(app.phone, ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(CARD_GAP, CARD_GAP);
                    for id in &pinned {
                        let Some(g) = catalog::group(id) else { continue };
                        if let Some(to_unpin) = tool_card(app, ui, &t, g, width, true) {
                            unpin_tool = Some(to_unpin);
                        }
                    }
                });
            }
            if let Some(id) = unpin_tool {
                app.unpin_tool(id);
            }

            // Android lends no folder to list (`pin_folder_dialog`).
            #[cfg(not(target_arch = "wasm32"))]
            if !cfg!(target_os = "android") {
                ui.add_space(26.0);
                crate::folders_ui::section(app, ui);
            }

            ui.add_space(26.0);
            if !app.community_card_closed {
                egui::Frame::NONE.fill(t.card).corner_radius(CornerRadius::same(psg_brand::radius::SHEET)).inner_margin(egui::Margin::same(14)).show(
                    ui,
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            widgets::psg_mark(ui, 28.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(crate::brand::lockup()).font(theme::semibold(crate::theme::size::HEADING)));
                                    crate::brand::badge(ui);
                                });
                                ui.label(egui::RichText::new(crate::brand::byline()).color(t.text_muted));
                                ui.label(egui::RichText::new(crate::brand::BASED_ON).color(t.text_muted));
                            });
                            // Closed for this run only: the card is back on the next launch.
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                if icons::button(ui, "x", 24.0, false, tl!("Close")).clicked() {
                                    app.community_card_closed = true;
                                }
                            });
                        });
                        ui.add_space(8.0);
                        if let Some(cmd) = widgets::community_links(ui) {
                            app.execute(cmd);
                        }
                    },
                );
                ui.add_space(22.0);
            }

            ui.add_space(20.0);
            widgets::section_title(ui, tl!("Privacy"));
            ui.label(
                egui::RichText::new(tl!("Panopage works offline. No telemetry, no account, and no cloud processing unless you add a provider."))
                    .color(t.text_muted),
            );
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review_home_harness() -> egui_kittest::Harness<'static, PdfCraftApp> {
        crate::i18n::set_current(crate::i18n::Lang::EN);
        let mut app = PdfCraftApp::new();
        app.pinned_tools = vec!["edit".into()];
        let mut fonts = false;
        egui_kittest::Harness::builder().with_size(vec2(1500.0, 1200.0)).build_ui_state(
            move |ui, app| {
                if !fonts {
                    ui.ctx().set_fonts(theme::font_definitions());
                    fonts = true;
                }
                show(app, ui);
            },
            app,
        )
    }

    #[test]
    fn review_pinned_recommended_tools_appear_once() {
        use egui_kittest::kittest::Queryable;
        let mut h = review_home_harness();
        h.run_steps(3);
        assert_eq!(h.get_all_by_label("Edit a PDF").count(), 1);
    }

    #[test]
    fn review_a_pinned_tool_can_be_unpinned_without_hover() {
        use egui_kittest::kittest::Queryable;
        let mut h = review_home_harness();
        h.run_steps(3);
        h.get_by_label("Unpin tool").click();
        h.run_steps(2);
        assert!(h.state().pinned_tools.is_empty());
    }

    #[test]
    fn translated_card_description_leaves_room_for_the_action() {
        if !crate::i18n::needs_catalogs() {
            return;
        }
        let de = crate::i18n::Lang::from_code("de").unwrap();
        crate::i18n::set_current(de);
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::font_definitions());
        let mut app = PdfCraftApp::new();
        let blurb = catalog::group("form")
            .unwrap()
            .sections
            .first()
            .unwrap()
            .items
            .iter()
            .take(3)
            .map(|item| crate::i18n::tr(de, item.label))
            .collect::<Vec<_>>()
            .join(" · ");
        let output = ctx
            .run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1440.0, 900.0))), ..Default::default() }, |ui| {
                show(&mut app, ui)
            });
        crate::i18n::set_current(crate::i18n::Lang::EN);
        let text_shapes: Vec<_> =
            output.shapes.iter().filter_map(|shape| if let egui::Shape::Text(text) = &shape.shape { Some(text) } else { None }).collect();
        let description = text_shapes.iter().find(|text| text.galley.job.text == blurb).unwrap();
        let action = text_shapes
            .iter()
            .find(|text| text.galley.job.text == crate::i18n::tr(de, "Use now") && (text.pos.x - description.pos.x).abs() < 0.1)
            .unwrap();
        assert!(description.galley.rows.len() <= 2);
        assert!(
            description.pos.y + description.galley.size().y + 4.0 <= action.pos.y,
            "the translated description must leave a visible gap before its action"
        );
        output.drop_without_applying_deltas();
    }
}
