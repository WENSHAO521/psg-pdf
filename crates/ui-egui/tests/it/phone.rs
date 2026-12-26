//! The interface on a phone: its own bars, and fingers that scroll, zoom, tap and hold as they do
//! in a phone's PDF viewer (`chrome::phone`, `platform::touch`).

use eframe::App as _;
use egui::accesskit::Role;
use egui::{Event, Pos2, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::{Dialog, PdfCraftApp, QuickTool, RightPanel};

const UPRIGHT: egui::Vec2 = egui::Vec2::new(411.0, 890.0);
/// Every kind of screen a document is read on, in points: phones, a fold's outer and inner screen,
/// tablets, and slices of a split screen, upright and on their side.
const SCREENS: [(f32, f32); 11] = [
    (400.0, 711.0),
    (411.0, 890.0),
    (400.0, 1026.0),
    (411.0, 438.0),
    (690.0, 829.0),
    (600.0, 960.0),
    (800.0, 1280.0),
    (711.0, 400.0),
    (890.0, 411.0),
    (960.0, 600.0),
    (1280.0, 800.0),
];

fn sample(pages: usize) -> Vec<u8> {
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string()];
    let kids: String = (0..pages).map(|i| format!("{} 0 R ", 4 + 2 * i)).collect();
    objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count {pages} /MediaBox [0 0 300 400] >>"));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    for i in 0..pages {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>", 5 + 2 * i));
        let text = format!("BT /F1 24 Tf 40 200 Td (Page number {}) Tj ET", i + 1);
        objects.push(format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len()));
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    out
}

/// Panopage as the Android app starts it, with a document of 12 pages open for reading.
fn phone(size: egui::Vec2) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(size).with_step_dt(1.0 / 60.0).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.touch = true;
        for (option, value) in [("language", "en"), ("default-mode", "read"), ("mode", "read"), ("default-zoom", "fit-width"), ("left", "closed")] {
            app.set_option(option, value).unwrap();
        }
        app.open_bytes("sample.pdf", None, sample(12)).unwrap();
        app
    });
    settle(&mut h);
    h
}

/// Until the pages are drawn and their text is read.
fn settle(h: &mut Harness<'_, PdfCraftApp>) {
    for _ in 0..200 {
        h.run_steps(3);
        if !h.state().render_pending() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// One frame of touches, through the app's input hook as eframe calls it.
fn touches(h: &mut Harness<'_, PdfCraftApp>, touches: &[(u64, TouchPhase, Pos2)]) {
    let ctx = h.ctx.clone();
    let events =
        touches.iter().map(|(id, phase, pos)| Event::Touch { device_id: TouchDeviceId(0), id: TouchId(*id), phase: *phase, pos: *pos, force: None });
    let mut raw = egui::RawInput { time: Some(ctx.input(|i| i.time) + 1.0 / 60.0), events: events.collect(), ..Default::default() };
    h.state_mut().raw_input_hook(&ctx, &mut raw);
    for event in raw.events {
        h.event(event);
    }
    h.step();
}

fn tap(h: &mut Harness<'_, PdfCraftApp>, at: Pos2) {
    touches(h, &[(1, TouchPhase::Start, at)]);
    touches(h, &[(1, TouchPhase::End, at)]);
    touches(h, &[]);
    h.run_steps(3);
}

fn swipe(h: &mut Harness<'_, PdfCraftApp>, from: Pos2, to: Pos2) {
    touches(h, &[(1, TouchPhase::Start, from)]);
    for step in 1..=10 {
        touches(h, &[(1, TouchPhase::Move, from.lerp(to, step as f32 / 10.0))]);
    }
    touches(h, &[(1, TouchPhase::End, to)]);
    for _ in 0..120 {
        touches(h, &[]);
    }
}

fn hold(h: &mut Harness<'_, PdfCraftApp>, at: Pos2) {
    touches(h, &[(1, TouchPhase::Start, at)]);
    for _ in 0..40 {
        touches(h, &[]);
    }
}

/// Taps a button by its name, as a finger does.
fn press(h: &mut Harness<'_, PdfCraftApp>, name: &str) {
    let at = h.get_all_by_label(name).last().unwrap().rect().center();
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(4);
}

fn page_and_zoom(h: &Harness<'_, PdfCraftApp>) -> (usize, f32) {
    let view = &h.state().views[0];
    (view.current, view.zoom)
}

#[test]
fn a_finger_scrolls_the_pages_and_selects_nothing() {
    let mut h = phone(UPRIGHT);
    swipe(&mut h, pos2(200.0, 700.0), pos2(200.0, 150.0));
    assert!(h.state().views[0].current >= 1, "the page moved on");
    assert_eq!(h.state().views[0].selected_text(), None);
    let top = h.state().views[0].current;
    swipe(&mut h, pos2(200.0, 150.0), pos2(200.0, 800.0));
    assert!(h.state().views[0].current < top, "and back");
}

#[test]
fn two_fingers_zoom_and_a_double_tap_goes_back() {
    let mut h = phone(UPRIGHT);
    let (_, fits) = page_and_zoom(&h);
    let (a, b) = (pos2(150.0, 300.0), pos2(250.0, 300.0));
    touches(&mut h, &[(1, TouchPhase::Start, a), (2, TouchPhase::Start, b)]);
    for step in 1..=10 {
        touches(&mut h, &[(2, TouchPhase::Move, b + vec2(10.0 * step as f32, 0.0))]);
    }
    touches(&mut h, &[(1, TouchPhase::End, a), (2, TouchPhase::End, b + vec2(100.0, 0.0))]);
    h.run_steps(3);
    assert!((page_and_zoom(&h).1 / fits - 2.0).abs() < 0.05, "twice as far apart, twice as large: {}", page_and_zoom(&h).1 / fits);
    let middle = pos2(200.0, 400.0);
    for _ in 0..2 {
        touches(&mut h, &[(1, TouchPhase::Start, middle)]);
        touches(&mut h, &[(1, TouchPhase::End, middle)]);
    }
    h.run_steps(4);
    assert!((page_and_zoom(&h).1 - fits).abs() < 0.01, "a double tap fits the page's width again");
}

#[test]
fn a_long_press_selects_a_word_and_its_handle_extends_it() {
    let mut h = phone(UPRIGHT);
    let at = h.state().views[0].glyph_screen_pos(0, 1).unwrap();
    hold(&mut h, at);
    touches(&mut h, &[(1, TouchPhase::End, at)]);
    h.run_steps(3);
    assert_eq!(h.state().views[0].selected_text().as_deref(), Some("Page"));
    assert!(h.query_by_role_and_label(Role::Button, "Copy").is_some(), "what can be done with it is offered");
    let end = h.state().views[0].glyph_screen_rect(0, 3).unwrap().right_bottom() + vec2(6.0, 10.0);
    let word_two = h.state().views[0].glyph_screen_pos(0, 10).unwrap();
    swipe(&mut h, end, word_two + vec2(0.0, 24.0));
    assert_eq!(h.state().views[0].selected_text().as_deref(), Some("Page number"));
}

#[test]
fn a_tool_that_draws_draws_with_one_finger() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Comments");
    press(&mut h, "Draw");
    assert_ne!(h.state().quick_tool, QuickTool::Select);
    assert_eq!(h.state().right, None, "no panel covers the page");
    let before = page_and_zoom(&h);
    swipe(&mut h, pos2(100.0, 300.0), pos2(300.0, 420.0));
    let (_, id) = h.state().active_ids().unwrap();
    assert_eq!(h.state().session.get(id).unwrap().info.annotations.len(), 1);
    assert_eq!(page_and_zoom(&h), before, "the page stayed where it was");
}

#[test]
fn a_finger_highlights_the_words_it_passes_over() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Comments");
    press(&mut h, "Highlight");
    let (from, to) = (h.state().views[0].glyph_screen_pos(0, 1).unwrap(), h.state().views[0].glyph_screen_pos(0, 8).unwrap());
    // Beginning above the line's letters, as a finger does.
    swipe(&mut h, from - vec2(0.0, 24.0), to);
    let (_, id) = h.state().active_ids().unwrap();
    assert_eq!(h.state().session.get(id).unwrap().info.annotations.len(), 1);
}

#[test]
fn a_touch_android_takes_away_draws_nothing_and_lets_go() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Comments");
    press(&mut h, "Draw");
    let drawn = |h: &Harness<'_, PdfCraftApp>| h.state().active_ids().and_then(|(_, id)| Some(h.state().session.get(id)?.info.annotations.len()));
    touches(&mut h, &[(1, TouchPhase::Start, pos2(100.0, 300.0))]);
    touches(&mut h, &[(1, TouchPhase::Move, pos2(160.0, 330.0))]);
    touches(&mut h, &[(1, TouchPhase::Move, pos2(220.0, 360.0))]);
    assert!(h.ctx.input(|i| i.pointer.primary_down()));
    touches(&mut h, &[(1, TouchPhase::Cancel, pos2(220.0, 360.0))]);
    assert!(!h.ctx.input(|i| i.pointer.any_down()));
    h.run_steps(5);
    assert_eq!(drawn(&h), Some(0));
    swipe(&mut h, pos2(100.0, 500.0), pos2(300.0, 520.0));
    assert_eq!(drawn(&h), Some(1), "the next one draws from where it starts");
}

#[test]
fn a_finger_scrolls_the_pane_it_is_on() {
    let mut h = phone(vec2(1280.0, 800.0));
    h.state_mut().split_tab(0, false);
    settle(&mut h);
    let active = h.state().active.unwrap();
    let other = 1 - active;
    let before = h.state().views[active].current;
    // The other pane isn't the active one until a press, which a scroll doesn't make.
    let at = h.state().views[other].viewport_rect().center();
    for _ in 0..3 {
        swipe(&mut h, at + vec2(0.0, 200.0), at - vec2(0.0, 200.0));
    }
    assert!(h.state().views[other].current > 0, "it scrolled");
    assert_eq!(h.state().views[active].current, before);
    assert!(h.state().views[other].selected_text().is_none(), "and selected nothing");
}

#[test]
fn a_tap_places_a_mark_where_a_finger_still_scrolls() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Fill & Sign");
    press(&mut h, "Checkmark");
    swipe(&mut h, pos2(200.0, 600.0), pos2(200.0, 450.0));
    let marks = |h: &Harness<'_, PdfCraftApp>| h.state().active_ids().and_then(|(_, id)| Some(h.state().session.get(id)?.info.annotations.len()));
    assert_eq!(marks(&h), Some(0));
    tap(&mut h, pos2(200.0, 250.0));
    assert_eq!(marks(&h), Some(1));
}

#[test]
fn the_page_count_leads_to_a_page() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Page 1 / 12");
    h.event(Event::Text("7".into()));
    h.run_steps(2);
    press(&mut h, "OK");
    assert_eq!(h.state().views[0].current, 6);
}

/// With a keyboard connected, a shortcut must not reach the document behind the question.
#[test]
fn the_page_question_keeps_the_keyboard_from_the_document() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Page 1 / 12");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::W);
    h.run_steps(3);
    assert_eq!(h.state().views.len(), 1, "the document stays open");
    press(&mut h, "Cancel");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::W);
    h.run_steps(3);
    assert!(h.state().views.is_empty(), "the shortcut works again");
}

/// Asked for where no page shows, the question must not stay open unseen: it holds the keyboard.
#[test]
fn the_page_question_ends_when_the_page_goes() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Page 1 / 12");
    h.state_mut().leave_document();
    h.run_steps(3);
    h.state_mut().open_bytes("other.pdf", None, sample(1)).unwrap();
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::W);
    h.run_steps(3);
    assert_eq!(h.state().views.len(), 1);
}

#[test]
fn the_bars_lead_to_the_pages_the_tools_and_back() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Pages");
    assert_eq!(h.state().right, Some(RightPanel::Pages));
    press(&mut h, "Bookmarks");
    assert_eq!(h.state().right, Some(RightPanel::Bookmarks));
    assert!(h.state_mut().leave_document(), "Back closes the panel");
    assert_eq!((h.state().right, h.state().active), (None, Some(0)));
    press(&mut h, "Tools");
    assert!(h.query_by_label_contains("Combine files").is_some(), "every tool is a tap or two away");
    assert!(h.state_mut().leave_document());
    h.run_steps(3);
    assert!(h.query_by_label_contains("Combine files").is_none());
    assert!(h.state_mut().leave_document(), "then Back goes Home");
    assert_eq!(h.state().active, None);
    assert!(!h.state_mut().leave_document(), "and from there out of the app");
}

#[test]
fn everything_to_press_is_on_every_screen() {
    for (width, height) in SCREENS {
        let mut h = phone(vec2(width, height));
        // Android's clock above and its Home gesture below, and a camera beside a phone on its side.
        let camera = if height < 480.0 { 36.0 } else { 0.0 };
        let covered = egui::epaint::MarginF32 { left: camera, right: 0.0, top: 30.0, bottom: 24.0 };
        h.input_mut().safe_area_insets = Some(egui::SafeAreaInsets(covered));
        h.run_steps(4);
        let screen = (egui::Rect::from_min_size(Pos2::ZERO, vec2(width, height)) - covered).expand(1.0);
        let phone = width.min(height) < 480.0;
        let bars: &[&str] = if phone { &["Home", "Search", "Read", "Comments", "Fill & Sign", "Pages", "Tools"] } else { &["Home", "Next page"] };
        for name in bars {
            let button = h.get_all_by_role_and_label(Role::Button, name).next().unwrap().rect();
            assert!(screen.contains_rect(button), "{width}x{height}: {name} is off the screen: {button:?}");
        }
        for (dialog, button) in [(Dialog::Preferences, "OK"), (Dialog::Print, "Cancel")] {
            h.state_mut().dialog = Some(dialog);
            h.run_steps(6);
            let rect = h.get_by_role_and_label(Role::Button, button).rect();
            assert!(screen.contains_rect(rect), "{width}x{height}: {dialog:?}'s {button} is off the screen: {rect:?}");
            h.state_mut().dialog = None;
            h.run_steps(2);
        }
    }
}

/// "Landscape" stood letter over letter at the end of its row.
#[test]
fn a_choice_with_no_room_beside_the_others_goes_under_them() {
    let mut h = phone(UPRIGHT);
    h.state_mut().dialog = Some(Dialog::Print);
    h.run_steps(6);
    for choice in h.query_all_by_role(Role::RadioButton).map(|n| n.rect()) {
        assert!(choice.height() < 40.0 && choice.left() > 8.0 && choice.right() < UPRIGHT.x - 8.0, "{choice:?}");
    }
}

/// The on-screen keyboard covers the page, not the search field.
#[test]
fn the_keyboard_leaves_what_is_typed_in_view() {
    for size in [UPRIGHT, vec2(890.0, 411.0)] {
        let mut h = phone(size);
        press(&mut h, "Search");
        let clear = size.y * 0.5;
        let covered = egui::epaint::MarginF32 { left: 0.0, right: 0.0, top: 30.0, bottom: size.y - clear };
        h.input_mut().safe_area_insets = Some(egui::SafeAreaInsets(covered));
        h.run_steps(4);
        let field = h.get_all_by_role(Role::TextInput).next().unwrap().rect();
        assert!(field.top() >= 30.0 && field.bottom() <= clear, "{size:?}: the search field is covered: {field:?}");
    }
}

/// Android's keyboard rises and falls over some frames after it is asked to. The bars that make room
/// for it numbered the page's widgets anew: the field lost the focus, the keyboard was sent away,
/// the bars came back, and so on, flickering.
#[test]
fn a_text_field_keeps_the_focus_while_the_keyboard_moves() {
    let cover = |h: &mut Harness<'_, PdfCraftApp>, bottom: f32| {
        h.input_mut().safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 { left: 0.0, right: 0.0, top: 30.0, bottom }));
        h.step();
    };
    // The panel's button is numbered as most fields are; Search's field has a name of its own.
    for (home, panel) in [(0.0, None), (24.0, None), (0.0, Some(RightPanel::Comments)), (24.0, Some(RightPanel::Comments))] {
        let mut h = phone(UPRIGHT);
        cover(&mut h, home);
        h.state_mut().right = panel;
        h.run_steps(4);
        if panel.is_some() {
            h.get_by_role_and_label(Role::Button, "Attachments").focus();
            h.run_steps(2);
        } else {
            press(&mut h, "Search");
        }
        let field = h.ctx.memory(|m| m.focused());
        assert!(field.is_some());
        let raised = (0..=10).map(|n| home + 30.0 * n as f32);
        for bottom in raised.clone().chain(raised.rev()) {
            cover(&mut h, bottom);
            assert_eq!(h.ctx.memory(|m| m.focused()), field, "{panel:?} with {bottom} covered (Home bar {home})");
        }
    }
}

/// The desktop's view of tiles, over the page and with its cursor in the search, is for a window
/// that a side panel leaves room in.
#[test]
fn all_tools_is_one_list_and_leaves_the_keyboard_down() {
    let mut h = phone(UPRIGHT);
    press(&mut h, "Tools");
    assert!(h.query_by_label("Expand all tools").is_none());
    h.state_mut().set_option("tools", "full").unwrap();
    h.run_steps(4);
    assert!(!h.state().all_tools_full);
    assert_eq!(h.ctx.memory(|m| m.focused()), None);
    // A tablet has the tiles; its keyboard waits for a tap on the search.
    let mut h = phone(vec2(1280.0, 800.0));
    h.state_mut().set_option("tools", "full").unwrap();
    h.run_steps(4);
    assert!(h.state().all_tools_full);
    assert_eq!(h.ctx.memory(|m| m.focused()), None);
}

/// The desktop's prompt was wider than a phone, its Close and Update off the screen.
#[test]
fn an_update_is_offered_from_the_menu_and_fits_the_screen() {
    for width in [320.0, 411.0] {
        let mut h = phone(vec2(width, 780.0));
        h.state_mut().set_update_source(std::sync::Arc::new(|| {
            let tag = "v99.0.0".to_string();
            Ok(Some(craft_update::Release { version: craft_update::parse_version(&tag), tag, ..Default::default() }))
        }));
        h.state_mut().set_system_installer(std::sync::Arc::new(|_: &std::path::Path| Ok(())));
        press(&mut h, "Menu");
        press(&mut h, "Check for updates…");
        assert!(crate::support::step_until(&mut h, |h| h.query_by_label("LATER").is_some()), "the update is offered");
        let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(width, 780.0));
        for name in ["What's new", "UPDATE", "LATER", "Close"] {
            let rect = h.get_all_by_label(name).last().unwrap().rect();
            assert!(screen.contains_rect(rect), "{name} on {width} points: {rect:?}");
        }
    }
}

/// Pictures of the phone's screens for looking at: `PHONE_SHOTS=<folder> cargo test … -- --ignored`.
#[test]
#[ignore = "writes pictures, checks nothing"]
fn phone_pictures() {
    let Some(folder) = std::env::var_os("PHONE_SHOTS").map(std::path::PathBuf::from) else { return };
    let shot = |h: &mut Harness<'_, PdfCraftApp>, name: &str| {
        settle(h);
        h.render().unwrap().save(folder.join(format!("{name}.png"))).unwrap();
    };
    let mut h = phone(UPRIGHT);
    h.input_mut().safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 { left: 0.0, right: 0.0, top: 30.0, bottom: 24.0 }));
    settle(&mut h);
    let word = h.state().views[0].glyph_screen_pos(0, 6).unwrap();
    hold(&mut h, word);
    touches(&mut h, &[(1, TouchPhase::End, word)]);
    shot(&mut h, "1-word");
    press(&mut h, "Tools");
    shot(&mut h, "2-tools");
    press(&mut h, "Edit a PDF");
    shot(&mut h, "3-edit");
    press(&mut h, "Tools");
    press(&mut h, "Organize pages");
    shot(&mut h, "4-organize");
    press(&mut h, "Fill & Sign");
    shot(&mut h, "5-fill");
    press(&mut h, "Menu");
    shot(&mut h, "6-menu");
    h.state_mut().execute("app.preferences");
    shot(&mut h, "7-preferences");
    h.state_mut().dialog = None;
    h.run_steps(4);
    h.state_mut().dialog = Some(Dialog::Print);
    shot(&mut h, "9-print");
    h.state_mut().dialog = None;
    h.run_steps(4);
    press(&mut h, "Home");
    shot(&mut h, "8-home");
}
