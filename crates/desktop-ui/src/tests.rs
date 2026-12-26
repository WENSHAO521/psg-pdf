use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use psg_brand::{Product, Tone};

use crate::notice::Notices;
use crate::palette::Palette;
use crate::press::Press;
use crate::{keys, layout, style, widgets};

#[test]
fn each_product_installs_its_own_accent_for_both_themes() {
    for product in Product::ALL {
        let ctx = egui::Context::default();
        style::install(&ctx, product);
        assert_eq!(style::product(&ctx), product);
        for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
            let s = ctx.style_of(theme);
            let p = Palette::new(product, dark);
            assert_eq!(s.visuals.hyperlink_color, p.accent_text, "{product:?} dark={dark}");
            // The ring is the product's accent, lightened on the dark theme to keep 3:1 (UI-13).
            assert_eq!(s.visuals.widgets.active.bg_stroke.color, style::focus_ring(&p).color, "{product:?} dark={dark}: focus ring");
            assert_eq!(s.visuals.panel_fill, p.panel);
            assert_eq!(s.visuals.dark_mode, dark);
        }
    }
}

#[test]
fn the_two_products_share_every_neutral() {
    for dark in [false, true] {
        let (a, b) = (Palette::new(Product::Pdf, dark), Palette::new(Product::Academic, dark));
        assert_eq!((a.panel, a.canvas, a.text, a.border, a.field), (b.panel, b.canvas, b.text, b.border, b.field));
        assert_ne!(a.accent, b.accent);
    }
}

#[test]
fn errors_stay_and_information_fades() {
    let mut n = Notices::default();
    n.push(Tone::Success, "Saved.", 0.0);
    n.push(Tone::Danger, "Export failed.", 0.0);
    n.expire(f64::from(psg_brand::motion::NOTICE_SECS) + 1.0);
    assert_eq!(n.items().len(), 1);
    assert_eq!(n.items().first().map(|x| x.tone), Some(Tone::Danger));
}

#[test]
fn notices_do_not_repeat_or_pile_up() {
    let mut n = Notices::default();
    for i in 0..10 {
        n.push(Tone::Info, format!("message {i}"), 0.0);
        n.push(Tone::Info, "same", 0.0);
    }
    assert_eq!(n.items().len(), crate::notice::MAX_SHOWN);
    assert_eq!(n.items().iter().filter(|x| x.text == "same").count(), 1);
}

#[test]
fn shortcuts_follow_the_platform() {
    assert_eq!(keys::command_for(true, "S", false), "⌘S");
    assert_eq!(keys::command_for(true, "E", true), "⇧⌘E");
    assert_eq!(keys::command_for(false, "S", false), "Ctrl+S");
    assert_eq!(keys::command_for(false, "E", true), "Ctrl+Shift+E");
}

#[test]
fn split_ratios_stay_usable() {
    assert_eq!(layout::clamp_ratio(0.0, 0.2), 0.2);
    assert_eq!(layout::clamp_ratio(1.0, 0.2), 0.8);
    assert_eq!(layout::clamp_ratio(f32::NAN, 0.2), 0.5);
    // A nonsensical minimum is kept sane rather than inverting the range.
    assert_eq!(layout::clamp_ratio(0.9, 0.9), 0.55);
}

#[test]
fn theme_choices_round_trip_and_unknown_follows_the_system() {
    for c in style::ThemeChoice::ALL {
        assert_eq!(style::ThemeChoice::from_key(c.key()), c);
    }
    assert_eq!(style::ThemeChoice::from_key("sepia"), style::ThemeChoice::System);
}

/// The components are reachable by assistive technology under their labels, and the navigation
/// rail reports which entry is selected.
#[test]
fn components_are_accessible() {
    let mut selected = 0usize;
    let mut harness = Harness::new_ui(|ui| {
        ui.ctx().set_fonts(crate::fonts::definitions([]));
        egui_extras::install_image_loaders(ui.ctx());
        style::install(ui.ctx(), Product::Academic);
        for (i, label) in ["Dashboard", "Manuscript"].into_iter().enumerate() {
            if widgets::nav_item(ui, "house", label, selected == i, Some((i * 3, Tone::Danger)), false).clicked() {
                selected = i;
            }
        }
        widgets::primary(ui, "Auto Typeset");
        widgets::chip(ui, Tone::Success, "Ready");
    });
    harness.run();
    harness.get_by_label("Auto Typeset");
    harness.get_by_label("Ready");
    harness.get_by_label("Manuscript").click();
    harness.run();
    drop(harness);
    assert_eq!(selected, 1);
}

#[test]
fn shared_fonts_put_inter_and_jetbrains_mono_first() {
    // PSG's interface faces go in front per language, separately (the last test).
    let defs = crate::fonts::definitions([]);
    assert_eq!(defs.families.get(&egui::FontFamily::Proportional).and_then(|f| f.first()).map(String::as_str), Some("Inter"));
    assert_eq!(defs.families.get(&egui::FontFamily::Monospace).and_then(|f| f.first()).map(String::as_str), Some("JetBrainsMono"));
    assert!(defs.families.contains_key(&egui::FontFamily::Name(crate::fonts::SEMIBOLD.into())));
}

/// Every badge the brand can show is one the translation checks know about.
#[test]
fn release_badges_are_marked_for_translation() {
    for version in ["0.20.0-beta", "0.20.0-beta.3", "0.20.0-dev", "0.20.0-rc1"] {
        if let Some(badge) = psg_brand::Release::of(version).badge() {
            assert!(crate::widgets::BADGES.contains(&badge), "{badge}");
        }
    }
}

/// Every character the Latin-script translations use (German, French, Spanish, Portuguese and
/// Vietnamese, with its stacked diacritics) is in all three Inter weights, so a translated label
/// is never drawn partly in a fallback face or as a box. CJK and Hangul come from craft-fonts.
/// With `CRAFT_I18N_DIR` set (a craft-i18n checkout), Panopage's craft-i18n catalogs are checked
/// too.
#[test]
fn inter_draws_every_latin_translation() {
    use skrifa::MetadataProvider;
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for code in ["de", "fr", "es", "pt-br", "vi"] {
        if let Some(dir) = std::env::var_os("CRAFT_I18N_DIR") {
            for name in ["common.tsv", "pdfcraft.tsv"] {
                files.push(std::path::Path::new(&dir).join("locales").join(code).join(name));
            }
        }
    }
    let faces =
        [("Inter", crate::fonts::INTER_REGULAR), ("Inter-Medium", crate::fonts::INTER_MEDIUM), ("Inter-SemiBold", crate::fonts::INTER_SEMIBOLD)];
    let mut gaps = std::collections::BTreeSet::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        // A symbol the English itself uses (the ▸ of a menu path) is the source's choice, drawn
        // by egui's fallback face in every language alike; only what a translation adds counts.
        let used: std::collections::BTreeSet<char> = text
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut cols = l.split('\t').skip(1);
                Some((cols.next()?, cols.next()?))
            })
            .flat_map(|(english, translated)| translated.chars().filter(move |c| !english.contains(*c)))
            .filter(|c| !c.is_control())
            .collect();
        for (name, bytes) in faces {
            let font = skrifa::FontRef::new(bytes).expect("Inter parses");
            let charmap = font.charmap();
            for &c in &used {
                if charmap.map(c).is_none() {
                    gaps.insert(format!("{name} lacks {c:?} (U+{:04X}) used in {}", u32::from(c), file.display()));
                }
            }
        }
    }
    assert!(gaps.is_empty(), "{gaps:#?}");
}

/// Chips in a wrapping row on a narrow card move to the next line whole, and the row never grows
/// wider than the room it was given (the template cards widened past the window before).
#[test]
fn chips_wrap_inside_a_narrow_row() {
    let used = std::cell::Cell::new(0.0f32);
    let mut harness = Harness::builder().with_size(egui::vec2(600.0, 400.0)).build_ui(|ui| {
        ui.ctx().set_fonts(crate::fonts::definitions([]));
        style::install(ui.ctx(), Product::Academic);
        ui.allocate_ui(egui::vec2(160.0, 300.0), |ui| {
            ui.set_max_width(160.0);
            let row = ui.horizontal_wrapped(|ui| {
                for label in ["pdflatex", "Bibliography: biber", "v1.0.0", "Built in", "Used by this project"] {
                    widgets::chip(ui, Tone::Neutral, label);
                }
            });
            used.set(row.response.rect.width());
        });
    });
    harness.run();
    drop(harness);
    assert!(used.get() <= 160.5, "the chip row grew to {} points", used.get());
}

/// With PSG's interface faces in the build, each language's face leads every interface family
/// with Inter behind it: 霞鶩文楷 TC for Traditional Chinese, Japanese and the Latin-script
/// languages, 霞鶩文楷 Lite for Simplified Chinese, Gowun Batang for Korean. Without them the
/// definitions are Inter's as before.
#[test]
fn the_interface_face_leads_every_family_when_the_build_has_it() {
    use crate::fonts::{KAI_SC, KAI_TC, KOREAN};
    let medium = egui::FontFamily::Name(crate::fonts::MEDIUM.into());
    let semibold = egui::FontFamily::Name(crate::fonts::SEMIBOLD.into());
    let name = |family: &str, style: &str| pdfcraft_fonts::psg_ui_font(family, style).map(|f| f.name()).unwrap_or_default();
    if pdfcraft_fonts::psg_ui_font(KAI_TC, "Regular").is_none() {
        eprintln!("built without the interface faces (CRAFT_FONTS_DIR with packaging/fetch-psg-fonts.sh): Inter leads");
        let mut defs = crate::fonts::definitions([]);
        crate::fonts::use_interface_face(&mut defs, "zh-hant");
        assert_eq!(defs.families[&egui::FontFamily::Proportional].first().map(String::as_str), Some("Inter"));
        assert_eq!(defs.families[&semibold].first().map(String::as_str), Some("Inter-SemiBold"));
        return;
    }
    let cases = [
        ("zh-hant", (KAI_TC, "Regular"), (KAI_TC, "Medium"), (KAI_TC, "Medium"), "設定 檔案"),
        ("en", (KAI_TC, "Regular"), (KAI_TC, "Medium"), (KAI_TC, "Medium"), "Settings"),
        ("ja", (KAI_TC, "Regular"), (KAI_TC, "Medium"), (KAI_TC, "Medium"), "設定する ファイル"),
        ("de", (KAI_TC, "Regular"), (KAI_TC, "Medium"), (KAI_TC, "Medium"), "Einstellungen ß Ä"),
        ("fr", (KAI_TC, "Regular"), (KAI_TC, "Medium"), (KAI_TC, "Medium"), "Paramètres œ"),
        ("es", (KAI_TC, "Regular"), (KAI_TC, "Medium"), (KAI_TC, "Medium"), "Configuración ñ ¿"),
        ("pt-br", (KAI_TC, "Regular"), (KAI_TC, "Medium"), (KAI_TC, "Medium"), "Configurações"),
        ("vi", (KAI_TC, "Regular"), (KAI_TC, "Medium"), (KAI_TC, "Medium"), "Cài đặt Tệp ữ"),
        ("zh-hans", (KAI_SC, "Regular"), (KAI_SC, "Medium"), (KAI_SC, "Medium"), "设置 文件"),
        ("ko", (KOREAN, "Regular"), (KOREAN, "Regular"), (KOREAN, "Bold"), "설정 파일"),
    ];
    for (lang, regular, med, heading, text) in cases {
        let mut defs = crate::fonts::definitions([]);
        crate::fonts::use_interface_face(&mut defs, lang);
        let first = |family: &egui::FontFamily| defs.families.get(family).and_then(|s| s.first().cloned()).unwrap_or_default();
        let regular_name = name(regular.0, regular.1);
        assert_eq!(first(&egui::FontFamily::Proportional), regular_name, "{lang}");
        assert_eq!(first(&medium), name(med.0, med.1), "{lang}");
        assert_eq!(first(&semibold), name(heading.0, heading.1), "{lang}");
        let mono = &defs.families[&egui::FontFamily::Monospace];
        assert_eq!(mono.first().map(String::as_str), Some("JetBrainsMono"), "code stays monospaced ({lang})");
        assert_eq!(mono.get(1), Some(&regular_name), "{lang}");
        assert!(defs.families[&egui::FontFamily::Proportional].contains(&"Inter".to_owned()), "Inter stays as a fallback ({lang})");
        // The language's own letters are in its face.
        let face = pdfcraft_fonts::psg_ui_font(regular.0, regular.1).map(|f| f.bytes).unwrap_or_default();
        assert!(text.chars().filter(|c| !c.is_whitespace()).all(|c| pdfcraft_fonts::face_has(face, c)), "{lang}: {text}");
    }
}

/// Lay `text` out for a shared button, as an app does before handing the galley over.
fn label(ui: &egui::Ui, text: &str, font: egui::FontId) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
}

#[test]
fn pill_and_ghost_buttons_name_themselves_hold_their_label_and_click() {
    let clicks = std::cell::Cell::new([0usize; 2]);
    let rects = std::cell::Cell::new(None);
    let mut harness = Harness::new_ui(|ui| {
        ui.ctx().set_fonts(crate::fonts::definitions([]));
        style::install(ui.ctx(), Product::Pdf);
        let pill = label(ui, "Save as PDF", widgets::pill_font());
        let pill_size = pill.size();
        let a = widgets::pill_button(ui, pill, "Save as PDF", true, false);
        let ghost = label(ui, "Open", widgets::ghost_font());
        let ghost_size = ghost.size();
        let mut icon_rect = None;
        let b = widgets::ghost_button(ui, ghost, "Open", 30.0, |_, r, _| icon_rect = Some(r));
        let mut c = clicks.get();
        c[0] += usize::from(a.clicked());
        c[1] += usize::from(b.clicked());
        clicks.set(c);
        rects.set(Some((a.rect, pill_size, b.rect, ghost_size, icon_rect)));
    });
    harness.run();
    harness.get_by_label("Save as PDF").click();
    harness.run();
    harness.get_by_label("Open").click();
    harness.run();
    drop(harness);
    assert_eq!(clicks.get(), [1, 1], "each button answers its own click");
    let (pill, pill_label, ghost, ghost_label, icon) = rects.get().expect("drawn");
    assert!(pill.width() > pill_label.x && pill.height() > pill_label.y, "the pill holds its label");
    let icon = icon.expect("the ghost button asks for its icon");
    assert!(ghost.contains_rect(icon), "the icon sits inside the ghost button");
    assert!(ghost.width() >= icon.width() + ghost_label.x, "the ghost button holds its icon and its label side by side");
}

#[test]
fn a_marked_pill_takes_the_keyboard_focus_and_an_unmarked_one_does_not() {
    let mut harness = Harness::new_ui(|ui| {
        ui.ctx().set_fonts(crate::fonts::definitions([]));
        style::install(ui.ctx(), Product::Pdf);
        let cancel = label(ui, "Cancel", widgets::pill_font());
        widgets::pill_button(ui, cancel, "Cancel", false, false);
        let ok = label(ui, "OK", widgets::pill_font());
        widgets::pill_button(ui, ok, "OK", true, true);
    });
    harness.run();
    harness.run();
    assert!(harness.get_by_label("OK").is_focused(), "the marked pill is the keyboard's choice");
    assert!(!harness.get_by_label("Cancel").is_focused());
}

#[test]
fn holding_a_control_presses_it_further_than_hovering() {
    let ctx = egui::Context::default();
    style::install(&ctx, Product::Pdf);
    let p = Palette::new(Product::Pdf, false);
    let (rest, hover, pressed) = (Press { hover: 0.0, down: 0.0 }, Press { hover: 1.0, down: 0.0 }, Press { hover: 1.0, down: 1.0 });
    assert_eq!(rest.offset(), egui::Vec2::ZERO, "a control at rest sits still");
    assert!(pressed.offset().y > hover.offset().y, "holding drops the content");
    assert_eq!(rest.wash_color(&p, false).a(), 0, "no wash at rest");
    let luma = |c: egui::Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    let (h, d) = (hover.wash_color(&p, false), pressed.wash_color(&p, false));
    assert!(h.a() > 0 && d.a() > 0, "hovering and holding both wash the control");
    assert!(luma(d) < luma(h), "holding darkens the wash on the light paper");
    assert_ne!(rest.wash_color(&p, true), rest.wash_color(&p, false), "a selected row keeps a well at rest");
}

#[test]
fn checkboxes_radios_and_mode_tabs_change_and_report_their_state() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Paper {
        A4,
        Letter,
    }
    let state = std::cell::Cell::new((false, Paper::A4, 0usize));
    let mut harness = Harness::new_ui(|ui| {
        ui.ctx().set_fonts(crate::fonts::definitions([]));
        style::install(ui.ctx(), Product::Pdf);
        let (mut checked, mut paper, mut mode) = state.get();
        ui.add(widgets::checkbox(&mut checked, "Collate"));
        widgets::radio_value(ui, &mut paper, Paper::A4, "A4");
        widgets::radio_value(ui, &mut paper, Paper::Letter, "Letter");
        for (i, name) in ["Read", "Edit"].into_iter().enumerate() {
            if widgets::mode_tab(ui, name, mode == i).clicked() {
                mode = i;
            }
        }
        state.set((checked, paper, mode));
    });
    harness.run();
    harness.get_by_label("Collate").click();
    harness.get_by_label("Letter").click();
    harness.get_by_label("Edit").click();
    harness.run();
    harness.run();
    assert_eq!(state.get(), (true, Paper::Letter, 1), "each control takes its click");
    // Assistive technology hears which one is chosen.
    use egui::accesskit::Toggled;
    let shows = |label: &str, state: Toggled| harness.query_by(|n| n.label().as_deref() == Some(label) && n.toggled() == Some(state)).is_some();
    assert!(shows("Edit", Toggled::True) && shows("Read", Toggled::False), "the chosen mode tab is marked selected");
    assert!(shows("Collate", Toggled::True), "the checkbox reports it is ticked");
}

#[test]
fn mode_pills_take_clicks_name_themselves_and_tint_only_the_current_icon() {
    let mode = std::cell::Cell::new(0usize);
    let show_label = std::cell::Cell::new(true);
    let tints = std::cell::RefCell::new(Vec::new());
    let widths = std::cell::RefCell::new(Vec::new());
    let mut harness = Harness::new_ui(|ui| {
        ui.ctx().set_fonts(crate::fonts::definitions([]));
        style::install(ui.ctx(), Product::Pdf);
        ui.ctx().set_theme(egui::Theme::Light);
        tints.borrow_mut().clear();
        widths.borrow_mut().clear();
        let mut current = mode.get();
        for (i, name) in ["Read", "Organize"].into_iter().enumerate() {
            let active = current == i;
            let label = ui.painter().layout_no_wrap(name.to_owned(), widgets::mode_pill_font(active), egui::Color32::PLACEHOLDER);
            let resp = widgets::mode_pill(ui, label, name, active, show_label.get(), |_, _, tint| tints.borrow_mut().push((active, tint)));
            widths.borrow_mut().push((active, resp.rect.width(), widgets::mode_pill_width(ui, name, show_label.get())));
            if resp.clicked() {
                current = i;
            }
        }
        mode.set(current);
    });
    harness.run();
    harness.get_by_label("Organize").click();
    harness.run();
    harness.run();
    assert_eq!(mode.get(), 1, "a pill takes its click");
    use egui::accesskit::Toggled;
    let shows =
        |h: &Harness<'_>, label: &str, state: Toggled| h.query_by(|n| n.label().as_deref() == Some(label) && n.toggled() == Some(state)).is_some();
    assert!(shows(&harness, "Organize", Toggled::True) && shows(&harness, "Read", Toggled::False), "the current mode is marked selected");
    let p = Palette::new(Product::Pdf, false);
    for &(active, tint) in tints.borrow().iter() {
        assert_eq!(tint, if active { p.active().1 } else { p.icon }, "only the current mode's icon is in the well's accent");
    }
    for &(_, drawn, measured) in widths.borrow().iter() {
        assert_eq!(drawn, measured, "a pill takes the width the bar measured for it");
    }
    let labelled: Vec<f32> = widths.borrow().iter().map(|w| w.1).collect();
    // A bar too narrow for every name: the pills shrink to their icons and keep their names.
    show_label.set(false);
    harness.run();
    harness.get_by_label("Read").click();
    harness.run();
    harness.run();
    assert_eq!(mode.get(), 0, "an icon-only pill still takes its click, found by its name");
    for (&(_, icon_only, _), wide) in widths.borrow().iter().zip(labelled) {
        assert!(icon_only < wide, "an icon-only pill is narrower than a labelled one");
    }
}

#[test]
fn the_current_modes_well_keeps_its_text_and_icon_readable() {
    // WCAG relative luminance and contrast ratio.
    fn luminance(c: egui::Color32) -> f64 {
        let lin = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }
    let contrast = |a, b| {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    for dark in [false, true] {
        let p = Palette::new(Product::Pdf, dark);
        let (well, icon, text) = p.active();
        assert!(contrast(text, well) >= 4.5, "dark={dark}: the label on the well");
        assert!(contrast(icon, well) >= 3.0, "dark={dark}: the icon on the well");
        assert!(contrast(well, p.chrome) >= 3.0, "dark={dark}: the well stands out from the bar");
    }
}

#[test]
fn icon_pills_and_the_search_box_name_themselves_and_take_clicks() {
    let clicks = std::cell::Cell::new((0usize, 0usize, 0usize));
    let tints = std::cell::RefCell::new(Vec::new());
    let mut harness = Harness::new_ui(|ui| {
        ui.ctx().set_fonts(crate::fonts::definitions([]));
        style::install(ui.ctx(), Product::Pdf);
        ui.ctx().set_theme(egui::Theme::Light);
        tints.borrow_mut().clear();
        let (mut combine, mut add, mut search) = clicks.get();
        if widgets::icon_pill(ui, "Combine", true, |_, _, tint| tints.borrow_mut().push((true, tint))).clicked() {
            combine += 1;
        }
        if widgets::icon_pill(ui, "Add files", false, |_, _, tint| tints.borrow_mut().push((false, tint))).clicked() {
            add += 1;
        }
        let direction = egui::epaint::text::TextDirection::Auto;
        if widgets::search_box(ui, "Find tools", direction, "Ctrl+K".into(), 240.0, |_, _, _| {}).clicked() {
            search += 1;
        }
        clicks.set((combine, add, search));
    });
    harness.run();
    harness.get_by_label("Combine").click();
    harness.get_by_label("Add files").click();
    harness.get_by_label("Find tools").click();
    harness.run();
    harness.run();
    assert_eq!(clicks.get(), (1, 1, 1), "each takes its own click");
    let p = Palette::new(Product::Pdf, false);
    for &(primary, tint) in tints.borrow().iter() {
        assert_eq!(tint, if primary { p.on_accent } else { p.text }, "the icon takes the label's colour");
    }
}

#[test]
fn a_long_search_hint_is_cut_short_before_the_shortcut() {
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::fonts::definitions([]));
    style::install(&ctx, Product::Pdf);
    let hint = "Find every tool and command in the whole application";
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        widgets::search_box(ui, hint, egui::epaint::text::TextDirection::Auto, "Ctrl+K".into(), 160.0, |_, _, _| {});
    });
    output.textures_delta.clear();
    let texts: Vec<_> =
        output.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((s.clip_rect, t.clone())) } else { None }).collect();
    let (clip, shown) = texts.iter().find(|(_, t)| t.galley.job.text == hint).expect("the hint is drawn");
    let (_, shortcut) = texts.iter().find(|(_, t)| t.galley.job.text == "Ctrl+K").expect("the shortcut is drawn");
    assert!(shown.galley.elided, "the hint is elided");
    assert!(clip.right() < shortcut.pos.x, "the hint stops before the shortcut");
}

/// An unticked checkbox's box or radio button's circle stands out from the card or panel behind it
/// at 3:1 or more in both themes; drawn in the plain border it was about 1.3:1 on the dark theme
/// and 1.5:1 on the light one (UI-032, UI-041).
#[test]
fn an_unticked_toggles_outline_stands_out_in_both_themes() {
    fn luminance(c: egui::Color32) -> f64 {
        let lin = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }
    let contrast = |a, b| {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    for dark in [false, true] {
        let p = Palette::new(Product::Pdf, dark);
        let outline = widgets::toggle_outline(&p, p.border);
        for (name, behind) in [("card", p.card), ("panel", p.panel)] {
            assert!(contrast(outline, behind) >= 3.0, "dark={dark}: {:.2}:1 on the {name}", contrast(outline, behind));
        }
        // The keyboard focus ring is seen on the same grounds (UI-007).
        let ring = style::focus_ring(&p);
        assert!(ring.width >= 2.0, "dark={dark}: the focus ring is at least 2 points wide");
        for (name, behind) in [("card", p.card), ("panel", p.panel), ("bar", p.chrome)] {
            assert!(contrast(ring.color, behind) >= 3.0, "dark={dark}: the focus ring is {:.2}:1 on the {name}", contrast(ring.color, behind));
        }
        let chosen = egui::Color32::from_rgb(0x12, 0x34, 0x56);
        assert_eq!(widgets::toggle_outline(&p, chosen), chosen, "an outline the caller chose is kept");
    }
}
