//! Theme preferences stay in sync across both menus, OS changes and saved settings.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::theme::{ThemeKind, ThemePreference, Tokens};

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1100.0, 800.0)).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app
    });
    h.input_mut().system_theme = Some(egui::Theme::Dark);
    h.run_steps(4);
    h
}

fn assert_theme(h: &Harness<'static, PdfCraftApp>, preference: ThemePreference, kind: ThemeKind) {
    assert_eq!(h.state().theme_preference, preference);
    assert_eq!(h.state().theme, kind);
    assert_eq!(Tokens::get(&h.ctx).kind, kind);
    assert_eq!(h.ctx.global_style().visuals.dark_mode, kind == ThemeKind::Dark);
    assert_eq!(h.ctx.options(|o| o.theme_preference), egui::ThemePreference::System);
    for branch in [egui::Theme::Light, egui::Theme::Dark] {
        let style = h.ctx.style_of(branch);
        assert_eq!(style.visuals.dark_mode, kind == ThemeKind::Dark);
        assert_eq!(style.visuals.panel_fill, Tokens::for_kind(kind).panel);
    }
}

/// A click on the title bar's theme button cycles Light, Dark, System.
fn click_toolbar(h: &mut Harness<'static, PdfCraftApp>, label: &str) {
    h.get_by_label(&format!("Display theme: {label}")).click();
    h.run_steps(3);
}

fn open_view_menu(h: &mut Harness<'static, PdfCraftApp>) {
    crate::support::open_menu(h, "View");
    assert!(h.query_by_label("Switch light / dark theme").is_none());
    crate::support::menu_row(h, "Display theme").hover();
    h.run_steps(3);
    for choice in ["Use system setting", "Light gray", "Dark gray"] {
        h.get_by_label(choice);
    }
}

/// A fresh install follows the desktop's appearance (#1248): dark on a dark desktop, light where
/// the desktop says nothing; a saved choice still wins.
#[test]
fn a_fresh_install_follows_the_system_theme() {
    let h = harness();
    assert_theme(&h, ThemePreference::System, ThemeKind::Dark);
    let mut quiet = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app
    });
    quiet.run_steps(4);
    assert_theme(&quiet, ThemePreference::System, ThemeKind::Light);
    let mut app = PdfCraftApp::new();
    app.restore(r#"{"theme":"Light"}"#);
    assert_eq!(app.theme_preference, ThemePreference::Light, "a saved choice wins over the default");
}

#[test]
fn toolbar_and_view_menu_share_three_state_preferences() {
    let mut h = harness();
    // Fresh, on a dark desktop: System, shown dark. One click on, explicit light wins even on a
    // dark desktop, including egui's popup style.
    assert_theme(&h, ThemePreference::System, ThemeKind::Dark);
    click_toolbar(&mut h, "Use system setting");
    assert_theme(&h, ThemePreference::Light, ThemeKind::Light);
    click_toolbar(&mut h, "Light gray");
    assert_theme(&h, ThemePreference::Dark, ThemeKind::Dark);
    click_toolbar(&mut h, "Dark gray");
    assert_theme(&h, ThemePreference::System, ThemeKind::Dark);

    open_view_menu(&mut h);
    h.get_by_label("Light gray").click();
    h.run_steps(3);
    assert_theme(&h, ThemePreference::Light, ThemeKind::Light);
    click_toolbar(&mut h, "Light gray");
    assert_theme(&h, ThemePreference::Dark, ThemeKind::Dark);

    open_view_menu(&mut h);
    h.get_by_label("Use system setting").click();
    h.run_steps(3);
    assert_theme(&h, ThemePreference::System, ThemeKind::Dark);
    h.input_mut().system_theme = Some(egui::Theme::Light);
    h.run_steps(3);
    assert_theme(&h, ThemePreference::System, ThemeKind::Light);
    click_toolbar(&mut h, "Use system setting");
    click_toolbar(&mut h, "Light gray");
    // A manual choice exits system mode and survives subsequent OS changes.
    h.input_mut().system_theme = Some(egui::Theme::Dark);
    h.run_steps(2);
    h.input_mut().system_theme = Some(egui::Theme::Light);
    h.run_steps(2);
    assert_theme(&h, ThemePreference::Dark, ThemeKind::Dark);
}

#[test]
fn saved_preferences_restore_with_legacy_light_dark_settings() {
    for (value, preference) in [("light", ThemePreference::Light), ("dark", ThemePreference::Dark), ("system", ThemePreference::System)] {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.set_option("theme", value).unwrap();
        let saved = app.persist();
        let mut restored = PdfCraftApp::new();
        restored.set_option("language", "en").unwrap();
        restored.restore(&saved);
        assert_eq!(restored.theme_preference, preference);
    }
    let mut app = PdfCraftApp::new();
    app.set_option("language", "en").unwrap();
    app.restore(r#"{"theme":"Dark"}"#);
    assert_eq!(app.theme_preference, ThemePreference::Dark);
    assert_eq!(app.theme, ThemeKind::Dark);
    app.restore(r#"{"theme":"Light"}"#);
    assert_eq!(app.theme_preference, ThemePreference::Light);
    assert_eq!(app.theme, ThemeKind::Light);
    app.restore(r#"{"theme":"System"}"#);
    app.restore(r#"{"theme":"Purple"}"#);
    assert_eq!(app.theme_preference, ThemePreference::System);
}

#[test]
fn commands_and_options_apply_before_the_first_frame() {
    let mut app = PdfCraftApp::new();
    app.set_option("language", "en").unwrap();
    app.run_command("view.theme.dark");
    assert_eq!(app.theme_preference, ThemePreference::Dark);
    assert_eq!(app.theme, ThemeKind::Dark);
    app.run_command("view.theme.system");
    assert_eq!(app.theme_preference, ThemePreference::System);
    assert_eq!(app.theme, ThemeKind::Light);
    // The existing palette/control toggle also goes through the preference setter.
    app.run_command("view.theme");
    assert_eq!(app.theme_preference, ThemePreference::Dark);
    assert_eq!(app.theme, ThemeKind::Dark);
    app.run_command("view.theme.light");
    app.set_option("theme", "dark").unwrap();
    assert!(app.set_option("theme", "purple").unwrap_err().contains("light, dark, or system"));
    assert_eq!(app.theme_preference, ThemePreference::Dark);
    assert_eq!(app.theme, ThemeKind::Dark);
}

#[test]
fn restored_system_tracks_native_input_without_rewriting_saved_preference() {
    let mut h = Harness::builder().with_size(egui::vec2(1100.0, 800.0)).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.restore(r#"{"theme":"System"}"#);
        app
    });
    for (input, expected) in [
        (Some(egui::Theme::Dark), ThemeKind::Dark),
        (Some(egui::Theme::Light), ThemeKind::Light),
        (None, ThemeKind::Light),
        (Some(egui::Theme::Dark), ThemeKind::Dark),
    ] {
        h.input_mut().system_theme = input;
        h.run_steps(3);
        assert_theme(&h, ThemePreference::System, expected);
        assert_eq!(serde_json::from_str::<serde_json::Value>(&h.state().persist()).unwrap()["theme"], "System");
    }
    for (manual, expected) in [(ThemePreference::Light, ThemeKind::Light), (ThemePreference::Dark, ThemeKind::Dark)] {
        h.state_mut().set_theme_preference(manual);
        for input in [Some(egui::Theme::Dark), Some(egui::Theme::Light), None] {
            h.input_mut().system_theme = input;
            h.run_steps(3);
            assert_theme(&h, manual, expected);
        }
    }
}

#[test]
fn unknown_system_uses_light_after_a_manual_dark_choice() {
    let mut app = PdfCraftApp::new();
    app.set_theme_preference(ThemePreference::Dark);
    app.set_theme_preference(ThemePreference::System);
    assert_eq!(app.theme, ThemeKind::Light);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&app.persist()).unwrap()["theme"], "System");
}

#[test]
fn native_appearance_remains_inherited_for_every_saved_choice() {
    #[derive(Clone)]
    struct NativeCommands(std::sync::Arc<std::sync::Mutex<Vec<egui::SystemTheme>>>);
    impl egui::Plugin for NativeCommands {
        fn debug_name(&self) -> &'static str {
            "theme-command-proof"
        }
        fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
            for command in output.viewport_output.values().flat_map(|v| &v.commands) {
                if let egui::ViewportCommand::SetTheme(theme) = command {
                    self.0.lock().unwrap().push(*theme);
                }
            }
        }
    }
    for preference in [ThemePreference::System, ThemePreference::Light, ThemePreference::Dark] {
        let commands = NativeCommands(Default::default());
        let observed = commands.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 800.0)).build_eframe(move |cc| {
            cc.egui_ctx.add_plugin(commands);
            let mut app = PdfCraftApp::new();
            app.set_option("language", "en").unwrap();
            app.set_theme_preference(preference);
            app
        });
        h.input_mut().system_theme = Some(egui::Theme::Light);
        h.run_steps(3);
        h.input_mut().system_theme = Some(egui::Theme::Dark);
        h.run_steps(3);
        // Observe the actual app's startup and later viewport output. This proves
        // native window intent, not operating-system ThemeChanged delivery.
        let commands = observed.0.lock().unwrap();
        assert!(!commands.is_empty());
        assert!(commands.iter().all(|theme| *theme == egui::SystemTheme::SystemDefault), "{commands:?}");
        assert_eq!(h.ctx.options(|o| o.theme_preference), egui::ThemePreference::System);
    }
}

/// Preferences ▸ Appearance: a theme card is a manual choice that the mode combo box shows and
/// OS changes leave alone; Use system setting afterwards follows the OS again.
#[test]
fn preferences_theme_cards_and_use_system_setting_stay_in_sync() {
    use egui::accesskit::Role;
    fn mode_shown(h: &Harness<'static, PdfCraftApp>) -> String {
        let combo =
            h.get_by(|n| n.role() == Role::ComboBox && n.value().is_some_and(|v| ["Use system setting", "Light", "Dark"].contains(&v.as_str())));
        combo.value().unwrap_or_default()
    }
    let mut h = harness();
    h.get_by_label("Display theme: Use system setting").click_secondary();
    h.run_steps(4);
    h.get_by_label("Appearance settings…").click();
    h.run_steps(10);
    // A fresh install follows the OS (#1248), which is dark here.
    assert_theme(&h, ThemePreference::System, ThemeKind::Dark);
    assert_eq!(mode_shown(&h), "Use system setting");

    // The OS is dark: the Dark card picks Dark, and the combo box says so.
    // The cards sit below the fold of the Preferences scroll area at this window size.
    h.get_by_label("Dark theme").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Dark theme").click();
    h.run_steps(3);
    assert_theme(&h, ThemePreference::Dark, ThemeKind::Dark);
    assert_eq!(mode_shown(&h), "Dark");
    // The Light card itself, not its radio row, picks Light, and a dark OS doesn't undo it.
    h.get_by_label("Light theme").click();
    h.run_steps(3);
    h.input_mut().system_theme = Some(egui::Theme::Light);
    h.run_steps(2);
    h.input_mut().system_theme = Some(egui::Theme::Dark);
    h.run_steps(2);
    assert_theme(&h, ThemePreference::Light, ThemeKind::Light);
    assert_eq!(mode_shown(&h), "Light");

    // Use system setting follows the OS both ways after a card choice.
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some("Light")).scroll_to_me();
    h.run_steps(3);
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some("Light")).click();
    h.run_steps(3);
    // Motion has a "Use system setting" radio of its own; this is the combo box's item.
    h.get_by_role_and_label(Role::Button, "Use system setting").click();
    h.run_steps(3);
    assert_theme(&h, ThemePreference::System, ThemeKind::Dark);
    assert_eq!(mode_shown(&h), "Use system setting");
    h.input_mut().system_theme = Some(egui::Theme::Light);
    h.run_steps(3);
    assert_theme(&h, ThemePreference::System, ThemeKind::Light);
    // Only the Light card is marked Active while the OS is light.
    assert_eq!(h.query_all_by_label("Active").count(), 1);

    // A card click leaves system mode again.
    h.get_by_label("Dark theme").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Dark theme").click();
    h.run_steps(3);
    assert_theme(&h, ThemePreference::Dark, ThemeKind::Dark);
    assert_eq!(mode_shown(&h), "Dark");
}

/// WCAG relative luminance of an sRGB pixel.
fn luminance(p: [u8; 3]) -> f64 {
    let f = |c: u8| {
        let c = c as f64 / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(p[0]) + 0.7152 * f(p[1]) + 0.0722 * f(p[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn themed_harness(theme: &str, size: egui::Vec2) -> Harness<'static, PdfCraftApp> {
    let theme = theme.to_string();
    let mut h = Harness::builder().with_size(size).wgpu().build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.set_option("theme", &theme).unwrap();
        app.open_bytes("doc.pdf", None, crate::support::fixtures::pdf_pages(3)).expect("opens");
        app
    });
    h.run_steps(6);
    h
}

/// On the dark theme an unticked checkbox's box and a radio button's circle stand out from the
/// dialog card at 3:1 or more, as a control's edge should; drawn in the plain border colour they
/// were all but invisible (about 1.3:1), so only their labels showed.
#[test]
fn unticked_checkboxes_and_radio_buttons_show_their_outline_on_the_dark_theme() {
    use egui::accesskit::{Role, Toggled};
    use egui_kittest::kittest::NodeT;
    let _gpu = crate::gpu();
    let size = egui::vec2(1400.0, 900.0);
    let (mut boxes, mut radios) = (0, 0);
    for id in ["page.extract", "file.word_count", "ocr.recognize", "protect.password", "prepress.convert_colors"] {
        let mut h = themed_harness("dark", size);
        assert!(h.state_mut().execute(id), "{id} runs");
        h.run_steps(8);
        let card = h.ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("dialog").with("card"))).unwrap_or_else(|| panic!("{id} opens a dialog"));
        let img = h.render().unwrap();
        let ppp = img.width() as f32 / size.x;
        let controls: Vec<(egui::Rect, Role, String)> = h
            .query_all_by(|n| n.bounding_box().is_some())
            .filter(|n| {
                let a = n.accesskit_node();
                matches!(a.role(), Role::CheckBox | Role::RadioButton) && a.toggled() == Some(Toggled::False)
            })
            .map(|n| (n.rect(), n.accesskit_node().role(), n.accesskit_node().label().unwrap_or_default().to_string()))
            .filter(|(r, ..)| card.contains_rect(*r))
            .collect();
        for (r, role, label) in controls {
            // The dialog card behind the control, read just inside its right edge, past the label.
            let px = |x: f32, y: f32| {
                let p = img.get_pixel((x * ppp) as u32, (y * ppp) as u32);
                [p[0], p[1], p[2]]
            };
            let card_bg = px(card.right() - 6.0, r.center().y);
            // The box or circle: egui draws it icon-wide at the left of the row, centred
            // on it, with the label after a gap; only that square is read.
            let side = h.ctx.global_style().spacing.icon_width;
            let mut seen: Vec<f64> = Vec::new();
            let top = r.center().y - side / 2.0;
            for y in (top * ppp) as u32..((top + side) * ppp) as u32 {
                for x in (r.left() * ppp) as u32..((r.left() + side) * ppp) as u32 {
                    let p = img.get_pixel(x, y);
                    seen.push(contrast([p[0], p[1], p[2]], card_bg));
                }
            }
            seen.sort_by(|a, b| b.total_cmp(a));
            // The outline, not one stray pixel: the strongest among the top few percent.
            let outline = seen[(seen.len() / 30).max(1)];
            assert!(outline >= 3.0, "{id}: {role:?} {label:?} shows its edge at {outline:.2}:1 on the card");
            match role {
                Role::CheckBox => boxes += 1,
                _ => radios += 1,
            }
        }
    }
    assert!(boxes > 0 && radios > 0, "checked {boxes} boxes and {radios} radio buttons");
}

/// Switching theme with a dialog open draws exactly what starting in that theme draws: no
/// colour of the old theme is left on the dialog, the window behind it or the document.
#[test]
fn switching_theme_with_a_dialog_open_matches_starting_in_that_theme() {
    let _gpu = crate::gpu();
    let size = egui::vec2(1200.0, 800.0);
    for (from, to, command) in [("light", "dark", "view.theme.dark"), ("dark", "light", "view.theme.light")] {
        for dialog in [
            None,
            Some("app.preferences"),
            Some("file.properties"),
            Some("print.dialog"),
            Some("edit.watermark"),
            Some("sign.fill.signature"),
            Some("ocr.recognize"),
        ] {
            let shot = |start: &str, switch: Option<&str>| {
                let mut h = themed_harness(start, size);
                if let Some(id) = dialog {
                    assert!(h.state_mut().execute(id), "{id} runs");
                }
                h.run_steps(6);
                if let Some(c) = switch {
                    assert!(h.state_mut().execute(c));
                }
                h.run_steps(10);
                h.render().unwrap()
            };
            let fresh = shot(to, None);
            let switched = shot(from, Some(command));
            // A leftover colour of the other theme is tens of levels off; a level or two in one
            // channel is the renderer's rounding, which the release faces show in one pixel.
            let differing =
                fresh.pixels().zip(switched.pixels()).filter(|(a, b)| a.0.iter().zip(b.0.iter()).any(|(x, y)| x.abs_diff(*y) > 2)).count();
            assert_eq!(differing, 0, "{from} to {to} with {dialog:?} open: {differing} pixels differ from starting in {to}");
        }
    }
}

/// A PDF's bytes with every date string, such as the ModDate stamped at each save, cut to `(D:)`,
/// so two saves a second apart compare equal when nothing else differs.
fn without_dates(bytes: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"(D:") {
            out.extend_from_slice(b"(D:");
            i += 3;
            while i < bytes.len() && bytes[i] != b')' {
                i += 1;
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// The interface theme is only the interface's: switching it leaves the document's saved bytes,
/// its comments' colours and what Save as PDF from the Print dialog writes exactly as they were.
#[test]
fn switching_theme_changes_neither_the_document_nor_what_is_printed() {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.set_option("theme", "light").unwrap();
        app.open_bytes("form.pdf", None, include_bytes!("../data/form.pdf").to_vec()).unwrap();
        let shape = pdfcraft_engine::Shape::Rectangle { rect: [40.0, 40.0, 160.0, 120.0] };
        let style = pdfcraft_engine::Style::default_for(&shape);
        assert!(app.apply_edit(pdfcraft_engine::Edit::AddAnnotation(pdfcraft_engine::NewAnnotation {
            page: 0,
            shape,
            style,
            contents: "Note".into(),
            author: String::new(),
        })));
        app
    });
    h.run_steps(4);
    let saved = |h: &Harness<'static, PdfCraftApp>| without_dates(h.state().session.save_bytes(h.state().views[0].id).unwrap().to_vec());
    let printed = |h: &mut Harness<'static, PdfCraftApp>, name: &str| {
        let out = std::env::temp_dir().join(format!("pdfcraft-theme-print-{name}-{}.pdf", std::process::id()));
        h.state_mut().save_override = Some(out.to_string_lossy().into_owned());
        assert!(h.state_mut().execute("print.dialog"));
        h.run_steps(3);
        h.state_mut().print_draft.printer = None;
        h.run_steps(1);
        h.get_by_label("Save as PDF").click();
        h.run_steps(3);
        crate::print::wait_for_print_save(h);
        let bytes = std::fs::read(&out).expect("saved");
        let _ = std::fs::remove_file(out);
        without_dates(bytes)
    };
    let before = saved(&h);
    let printed_before = printed(&mut h, "light");
    for command in ["view.theme.dark", "view.theme.system", "view.theme.light", "view.theme.dark"] {
        assert!(h.state_mut().execute(command));
        h.run_steps(3);
        assert_eq!(saved(&h), before, "{command} changed the document's bytes");
    }
    assert_eq!(printed(&mut h, "dark"), printed_before, "the dark theme changed what was printed");
}
