use super::edit::{actions_menu, edit_panel, stamp_palette};
use super::{
    Align2, Availability, Color32, CornerRadius, LeftPanel, PdfCraftApp, Rect, Sense, Stroke, TOOL_GROUPS, Tokens, ToolGroup, catalog, icons, theme,
    vec2, widgets,
};

const COLLAPSED_TOOLS: usize = 14;

pub fn left_panel(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    // Organize closed another way (the grid's Close, or a page opened from it) closes the tool too,
    // as its panel's Close does, back to the workspace's own panel.
    if app.left == LeftPanel::Tool("organize") && app.active.and_then(|i| app.views.get(i)).is_some_and(|v| !v.organize) {
        app.left = crate::organize_panel::workspace_panel(app.mode);
    }
    egui::Frame::NONE
        .fill(t.panel)
        .inner_margin(super::right::PANEL_MARGIN)
        .corner_radius(crate::side_panels::sheet_radius(ui.ctx()))
        .stroke(Stroke::new(1.0, egui::Color32::TRANSPARENT))
        .show(ui, |ui| match app.left {
            // Organize pages has its own panel whenever the grid shows (with a document open).
            _ if app.active.is_some() && crate::organize_panel::showing(app) => crate::organize_panel::panel(app, ui, &t),
            LeftPanel::AllTools => all_tools(app, ui, &t),
            LeftPanel::Tool(id) => match catalog::group(id) {
                Some(g) => tool_detail(app, ui, &t, g),
                None => app.left = LeftPanel::AllTools,
            },
            LeftPanel::CalculationOrder => crate::calc_order_ui::panel(app, ui, &t),
        });
}

/// Size of a panel header's buttons (Close, Expand, Back, a panel's own actions), on both sides.
pub(crate) const PANEL_ACTION: f32 = psg_brand::size::CONTROL;
/// Size of a panel's title.
pub(crate) const PANEL_TITLE: f32 = psg_brand::text::HEADING;

/// A panel's title row, as every side panel draws it (left and right alike): a Back button
/// (`back`: its tooltip) before the title when given, the title left-aligned, then at the right
/// end an Expand button (`expand`: its tooltip) when given, and Close. Returns whether Back or
/// Expand, and Close, were clicked.
pub(crate) fn panel_header(ui: &mut egui::Ui, t: &Tokens, title: &str, back: Option<&str>, expand: Option<&str>) -> (bool, bool) {
    let mut lead = false;
    let mut close = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = psg_brand::space::XS;
        if let Some(tip) = back
            && icons::button(ui, "chevron-left", PANEL_ACTION, false, tip).clicked()
        {
            lead = true;
        }
        // Reserve the buttons at the right before laying out the translated title. Long tool
        // names must never expand the fixed-width sidebar or push Close off-screen.
        let buttons = if expand.is_some() { 2.0 } else { 1.0 };
        let gap = ui.spacing().item_spacing.x;
        let title_width = (ui.available_width() - buttons * (PANEL_ACTION + gap)).max(1.0);
        ui.allocate_ui_with_layout(vec2(title_width, PANEL_ACTION), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(title_width);
            ui.add(egui::Label::new(egui::RichText::new(tl!(title)).font(theme::semibold(PANEL_TITLE)).color(t.text)).truncate())
                .on_hover_text(tl!(title));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, "x", PANEL_ACTION, false, tl!("Close panel")).clicked() {
                close = true;
            }
            if let Some(tip) = expand
                && icons::button(ui, "maximize-2", PANEL_ACTION, false, tip).clicked()
            {
                lead = true;
            }
        });
    });
    // No rule under the header (the "paper" frame has no hairlines): a gap instead.
    ui.add_space(psg_brand::space::M);
    (lead, close)
}

/// Width kept free at the right of a scrolling list for the floating scrollbar.
const SCROLLBAR_GUTTER: f32 = 18.0;

/// The scrollbar floats over the right edge: keeps the rows of the scroll area `ui` is in (and
/// their rounded hover wash) clear of it.
pub(super) fn clear_of_scrollbar(ui: &mut egui::Ui) {
    ui.set_max_width((ui.available_width() - SCROLLBAR_GUTTER).max(0.0));
}

/// The All tools sidebar's families, in order, each named like the workspace it belongs to:
/// (English heading, the catalogue's tool ids). A tool the catalogue adds later and no family
/// names is listed under the last one, so it is never left out (`tool_families`).
const TOOL_FAMILIES: [(&str, &[&str]); 5] = [
    ("Edit", &["edit", "comment", "fill_sign", "stamp", "form", "measure", "ai"]),
    ("Convert", &["export", "create", "scan", "compress"]),
    ("Organize", &["combine", "organize", "compare"]),
    ("Protect", &["protect", "redact", "certificate"]),
    ("Publish", &["print_production", "accessibility", "standards", "search_index", "actions", "javascript"]),
];

/// The catalogue's tool groups under [`TOOL_FAMILIES`]' headings: each family's tools in the
/// catalogue's order, and any tool no family names under the last.
pub(crate) fn tool_families() -> Vec<(&'static str, Vec<&'static ToolGroup>)> {
    let mut families: Vec<(&'static str, Vec<&'static ToolGroup>)> = TOOL_FAMILIES.iter().map(|(h, _)| (*h, Vec::new())).collect();
    let last = families.len() - 1;
    for g in TOOL_GROUPS {
        let i = TOOL_FAMILIES.iter().position(|(_, ids)| ids.contains(&g.id)).unwrap_or(last);
        if let Some((_, tools)) = families.get_mut(i) {
            tools.push(g);
        }
    }
    families
}

/// Height of a row of the All tools sidebar.
pub(super) const TOOL_ROW: f32 = 36.0;
/// The size of a tool's icon in the sidebar, and its left inset.
const TOOL_ICON: f32 = 18.0;
const TOOL_INSET: f32 = 8.0;
/// Where a row's label starts: the inset, the icon and a gap.
const TOOL_LABEL_X: f32 = TOOL_INSET + TOOL_ICON + 10.0;

/// The All tools sidebar: the title with Expand (the full view) and Close, then the tools under
/// their families' headings: the first [`COLLAPSED_TOOLS`] of the catalogue until View more shows
/// them all.
fn all_tools(app: &mut PdfCraftApp, ui: &mut egui::Ui, t: &Tokens) {
    // Labels distinct from the Combine grid's Expand and Collapse, which can show beside them.
    // On a phone the list has the whole screen already.
    let tip = (!app.phone).then(|| tl!("Expand all tools"));
    let (expand, close) = panel_header(ui, t, "All tools", None, tip);
    if expand {
        app.expand_all_tools();
    }
    if close {
        app.left_open = false;
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        clear_of_scrollbar(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        // A finger needs more room than a pointer.
        let height = if app.touch { TOOL_ROW + 8.0 } else { TOOL_ROW };
        let shown: Vec<&str> =
            TOOL_GROUPS.iter().take(if app.all_tools_expanded { TOOL_GROUPS.len() } else { COLLAPSED_TOOLS }).map(|g| g.id).collect();
        for (heading, tools) in tool_families() {
            let tools: Vec<_> = tools.into_iter().filter(|g| shown.contains(&g.id)).collect();
            if tools.is_empty() {
                continue;
            }
            family_heading(ui, t, tl!(heading));
            for g in tools {
                let (resp, pin_clicked) = tool_row(ui, t, g, app.is_tool_pinned(g.id), height);
                if pin_clicked {
                    app.toggle_pin_tool(g.id);
                } else if resp.clicked() {
                    app.select_tool(g.id);
                }
            }
        }
        ui.add_space(psg_brand::space::XS);
        let (icon, more) = if app.all_tools_expanded { ("chevron-up", "View less") } else { ("chevron-down", "View more") };
        if expander_row(ui, t, icon, tl!(more), app.all_tools_expanded, height).clicked() {
            app.all_tools_expanded = !app.all_tools_expanded;
        }
    });
}

/// A family's heading in the All tools sidebar: small, quiet text over its tools, lined up with
/// their labels' left edge.
fn family_heading(ui: &mut egui::Ui, t: &Tokens, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let font = theme::semibold(psg_brand::text::SMALL);
    row_label(ui, text, font, t.text_muted, egui::pos2(rect.left() + TOOL_INSET, rect.bottom() - 9.0), rect.width() - TOOL_INSET);
}

/// A row that shows or hides more of a list: a chevron where the tools have their icons and the
/// label in the muted text colour, the height of a tool row ([`TOOL_ROW`] for a pointer). A button
/// for assistive tech, which also says whether the list is expanded.
pub(crate) fn expander_row(ui: &mut egui::Ui, t: &Tokens, icon: &str, label: &str, expanded: bool, height: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, expanded, label));
    let press = theme::Press::track(ui, &resp);
    press.wash(ui, rect, psg_brand::radius::CONTROL, false);
    let body = rect.translate(press.offset());
    icons::paint(
        ui,
        Rect::from_min_size(body.min + vec2(TOOL_INSET, (height - TOOL_ICON) / 2.0), vec2(TOOL_ICON, TOOL_ICON)),
        icon,
        16.0,
        t.text_muted,
    );
    row_label(
        ui,
        label,
        theme::medium(psg_brand::text::BODY),
        t.text_muted,
        body.left_center() + vec2(TOOL_LABEL_X, 0.0),
        rect.width() - TOOL_LABEL_X,
    );
    theme::hand(resp)
}

/// Draw a one-line row label without painting into the status chip or beyond the sidebar.
/// Accessibility retains the complete name through the row's WidgetInfo.
pub(super) fn row_label(ui: &mut egui::Ui, text: &str, font: egui::FontId, color: Color32, left_center: egui::Pos2, max_width: f32) -> bool {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping { max_width: max_width.max(1.0), max_rows: 1, break_anywhere: true, ..Default::default() };
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let elided = galley.elided;
    ui.painter().galley(left_center - vec2(0.0, galley.size().y / 2.0), galley, color);
    elided
}

/// Draw one tool-group row with its icon, label, badge and availability hint.
fn tool_row(ui: &mut egui::Ui, t: &Tokens, g: &ToolGroup, is_pinned: bool, height: f32) -> (egui::Response, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!(g.label)));
    let press = theme::Press::track(ui, &resp);
    press.wash(ui, rect, psg_brand::radius::CONTROL, false);
    let body = rect.translate(press.offset());
    let icon = Rect::from_min_size(body.min + vec2(TOOL_INSET, (height - TOOL_ICON) / 2.0), vec2(TOOL_ICON, TOOL_ICON));
    icons::paint(ui, icon, g.icon, TOOL_ICON, theme::tool_tint(t, false));

    let pin_rect = Rect::from_center_size(body.right_center() - vec2(14.0, 0.0), vec2(22.0, 22.0));
    let pin_resp = ui.interact(pin_rect, ui.scope_id().with(("pin_toggle_row", g.id)), Sense::click());
    let pin_hovered = pin_resp.hovered();
    let mut pin_clicked = false;

    let pin_space = 26.0;
    let badge_or_hint_reserved = match (g.badge, g.availability) {
        (Some(b), _) => {
            ui.fonts_mut(|f| f.layout_no_wrap(tl!(b).to_owned(), theme::semibold(crate::theme::size::BADGE), Color32::WHITE).size().x) + 18.0
        }
        (None, Availability::Planned(m)) if resp.hovered() => {
            let hint = format!("{} · {m}", tl!("Planned"));
            ui.fonts_mut(|f| f.layout_no_wrap(hint, theme::medium(crate::theme::size::CAPTION), t.text_faint).size().x) + 10.0
        }
        _ => 0.0,
    };
    let right_reserved = pin_space + badge_or_hint_reserved + 8.0;
    let clipped = row_label(
        ui,
        tl!(g.label),
        theme::regular(psg_brand::text::BODY),
        t.text,
        body.left_center() + vec2(TOOL_LABEL_X, 0.0),
        rect.width() - TOOL_LABEL_X - right_reserved,
    );
    match (g.badge, g.availability) {
        (Some(b), _) => {
            let font = theme::semibold(crate::theme::size::BADGE);
            let badge = tl!(b);
            let w = ui.fonts_mut(|f| f.layout_no_wrap(badge.to_string(), font.clone(), Color32::WHITE).size().x);
            let r = Rect::from_center_size(body.right_center() - vec2(pin_space + w / 2.0 + 4.0, 0.0), vec2(w + 10.0, 16.0));
            ui.painter().rect_filled(r, CornerRadius::same(crate::theme::radius::SMALL), t.badge_new);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, badge, font, Color32::WHITE);
        }
        // Planned tools: a quiet milestone hint instead of a chip, so the list stays calm.
        (None, Availability::Planned(m)) if resp.hovered() => {
            ui.painter().text(
                body.right_center() - vec2(pin_space + 4.0, 0.0),
                Align2::RIGHT_CENTER,
                format!("{} · {m}", tl!("Planned")),
                theme::medium(crate::theme::size::CAPTION),
                t.text_faint,
            );
        }
        _ => {}
    }

    let row_hovered = ui.rect_contains_pointer(rect) || resp.hovered();
    if is_pinned || row_hovered || pin_hovered {
        if pin_hovered {
            ui.painter().rect_filled(pin_rect, CornerRadius::same(crate::theme::radius::SMALL), t.pressed);
        }
        let pin_tint = if is_pinned {
            t.accent_text
        } else if pin_hovered {
            t.text
        } else {
            t.text_faint
        };
        icons::paint(ui, pin_rect.shrink(3.0), "pin", 15.0, pin_tint);
        let tip = if is_pinned { tl!("Unpin from Home") } else { tl!("Pin to Home") };
        pin_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
        if theme::hand(pin_resp).on_hover_text(tip).clicked() {
            pin_clicked = true;
        }
    }

    let tip = match g.availability {
        Availability::Ready => tl!("Available").to_string(),
        Availability::Planned(m) => format!("{} {m} — {}", tl!("Planned for milestone"), tl!("open to see what it will include")),
        Availability::Provider => tl!("Optional: needs an AI provider you configure").into(),
    };
    let tip = if clipped { format!("{} — {tip}", tl!(g.label)) } else { tip };
    (theme::hand(resp).on_hover_text(tip), pin_clicked)
}

/// Draw the detail view for one tool group, dispatching its commands and tool-specific panels.
fn tool_detail(app: &mut PdfCraftApp, ui: &mut egui::Ui, t: &Tokens, g: &'static ToolGroup) {
    if g.id == "edit" {
        edit_panel(app, ui, t, g);
        return;
    }
    let (back, close) = panel_header(ui, t, g.label, Some(tl!("Back to all tools")), None);
    if back {
        app.left = LeftPanel::AllTools;
        app.enter_mode(crate::Mode::AllTools);
    }
    if close {
        app.left_open = false;
    }
    if let Availability::Planned(m) = g.availability {
        egui::Frame::NONE
            .fill(t.accent_soft)
            .corner_radius(CornerRadius::same(crate::theme::radius::CARD))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(format!("{} {m}. {}", tl!("Coming in milestone"), tl!("Items marked Ready work today.")))
                        .color(t.text)
                        .font(theme::regular(crate::theme::size::SMALL)),
                );
            });
    }
    if g.id == "measure" {
        crate::measure_ui::panel(app, ui, t);
        return;
    }
    // AI assistant: the provider in use, its actions and the conversation.
    if g.id == "ai" {
        super::ai::panel(app, ui, t);
        return;
    }
    // Add a stamp: the palette.
    if g.id == "stamp" {
        stamp_palette(app, ui, t);
        return;
    }
    // Prepare a form: Preview fills the form as a reader would; Edit goes back.
    if g.id == "form" {
        if let Some(view) = app.active.and_then(|i| app.views.get_mut(i)) {
            ui.add(widgets::checkbox(&mut view.prepare.show_tab_numbers, tl!("Show tab numbers")));
            ui.add_space(4.0);
        }
        ui.horizontal(|ui| {
            let label = if app.form_preview { "Edit fields" } else { "Preview" };
            if widgets::pill_button(ui, tl!(label), app.form_preview).on_hover_text(tl!("Try the form as people filling it in will see it")).clicked()
            {
                app.form_preview = !app.form_preview;
                if app.form_preview {
                    app.quick_tool = crate::QuickTool::Select;
                }
            }
        });
        ui.add_space(6.0);
    }
    let mut run = None;
    // Redact a PDF has Acrobat's footer: Clear all / Redact all.
    let footer = g.id == "redact";
    let marks = if footer { app.active_ids().and_then(|(_, id)| app.session.get(id)).map_or(0, |d| d.redaction_marks()) } else { 0 };
    let list_h = if footer { (ui.available_height() - 52.0).max(80.0) } else { ui.available_height() };
    egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(list_h).show(ui, |ui| {
        clear_of_scrollbar(ui);
        ui.add_space(2.0);
        for s in g.sections {
            widgets::section_title(ui, tl!(s.title));
            for item in s.items {
                if g.id == "fill_sign" && (item.command.starts_with("sign.fill.signature") || item.command.starts_with("sign.fill.initials")) {
                    continue;
                }
                // A planned item works in a later milestone: it shows greyed, says when on hover,
                // and can't be pressed, rather than pressing into a notice that it doesn't work.
                let planned = matches!(item.availability, Availability::Planned(_));
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), if planned { Sense::hover() } else { Sense::click() });
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !planned, tl!(item.label)));
                let ready = item.availability == Availability::Ready;
                let press = theme::Press::track(ui, &resp);
                if !planned {
                    press.wash(ui, rect, 6, false);
                }
                let body = rect.translate(press.offset());
                let fg = if ready { t.text } else { t.text_muted };
                icons::paint(
                    ui,
                    Rect::from_min_size(body.min + vec2(6.0, 8.0), vec2(18.0, 18.0)),
                    item.icon,
                    17.0,
                    if ready { theme::tool_tint(t, false) } else { t.text_faint },
                );
                let (chip, fill, cfg) = match item.availability {
                    Availability::Ready => {
                        let tone = psg_desktop_ui::Palette::new(crate::brand::PRODUCT, t.dark()).tone(psg_brand::Tone::Success);
                        (tl!("Ready"), tone.soft, tone.text)
                    }
                    Availability::Planned(m) => (m, t.pressed, t.text_muted),
                    Availability::Provider => ("AI", t.pressed, t.text_muted),
                };
                let font = theme::semibold(crate::theme::size::BADGE);
                let chip_label = tl!(chip).to_string();
                let w = crate::widgets::text_width(ui, &chip_label, &font);
                let r = Rect::from_center_size(body.right_center() - vec2(w / 2.0 + 10.0, 0.0), vec2(w + 10.0, 16.0));
                row_label(
                    ui,
                    tl!(item.label),
                    theme::regular(crate::theme::size::BODY),
                    fg,
                    body.left_center() + vec2(34.0, 0.0),
                    r.left() - body.left() - 42.0,
                );
                ui.painter().rect_filled(r, CornerRadius::same(crate::theme::radius::SMALL), fill);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, chip_label, font, cfg);
                if let Availability::Planned(m) = item.availability {
                    resp.on_hover_text(format!("{} {m}", tl!("Planned for milestone")));
                    continue;
                }
                let resp = theme::hand(resp).on_hover_text(format!("{} — {}", tl!(item.label), item.command));
                // An entry with further commands opens a menu; its caret goes before the chip.
                if item.actions.is_empty() {
                    if resp.clicked() {
                        run = Some(item.command);
                    }
                } else if let Some(cmd) = actions_menu(app, ui, &resp, item, r.left_center() - vec2(10.0, 0.0), fg) {
                    run = Some(cmd);
                }
            }
        }
        if g.id == "fill_sign" {
            widgets::section_title(ui, tl!("Sign yourself"));
            if let Some(cmd) = crate::fill_sign::signature_entries(ui, app, t) {
                run = Some(cmd);
            }
            // Where the signing happens, not only in Preferences, and once: not also in the Sign
            // menu over the page, where it was easy to miss (#2149).
            ui.add(widgets::checkbox(&mut app.flatten_fill_sign_on_save, tl!("Lock into the page when saving")));
        }
    });
    if footer {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if marks > 0 {
                ui.label(
                    egui::RichText::new(if marks == 1 {
                        crate::i18n::fmt(tl!("1 mark"), &[])
                    } else {
                        crate::i18n::fmt(tl!("{n} marks"), &[("n", &marks.to_string())])
                    })
                    .color(t.text_muted),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::pill_button_enabled(ui, marks > 0, tl!("Redact all"), true).clicked() {
                    run = Some("redact.apply");
                }
                if widgets::pill_button_enabled(ui, marks > 0, tl!("Clear all"), false).clicked() {
                    run = Some("redact.clear");
                }
            });
        });
    }
    if let Some(cmd) = run {
        app.run_command(cmd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every tool of the catalogue is listed once, under one family, and every id a family names
    /// is a tool of the catalogue.
    #[test]
    fn every_tool_is_in_one_family() {
        let listed: Vec<&str> = tool_families().iter().flat_map(|(_, tools)| tools.iter().map(|g| g.id)).collect();
        assert_eq!(listed.len(), TOOL_GROUPS.len());
        for g in TOOL_GROUPS {
            assert_eq!(listed.iter().filter(|id| **id == g.id).count(), 1, "{}", g.id);
        }
        for (heading, ids) in TOOL_FAMILIES {
            for id in ids {
                assert!(catalog::group(id).is_some(), "{heading} names {id}, which the catalogue lacks");
            }
        }
    }
}
