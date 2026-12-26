//! UI-08: the main window and its dialogs keep to the window at small sizes, without the
//! minimum window size growing to hide it.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_engine::commands::COMMANDS;
use pdfcraft_ui_egui::{MIN_WINDOW_SIZE, PdfCraftApp};

fn window(width: f32, height: f32, docs: &[&str]) -> Harness<'static, PdfCraftApp> {
    window_in("en", width, height, docs)
}

/// [`window`] with the interface in `language`.
fn window_in(language: &str, width: f32, height: f32, docs: &[&str]) -> Harness<'static, PdfCraftApp> {
    let names: Vec<String> = docs.iter().map(|d| d.to_string()).collect();
    let language = language.to_owned();
    let mut h = Harness::builder().with_size(egui::vec2(width, height)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", &language).unwrap();
        for name in &names {
            app.open_bytes(name, None, crate::support::fixtures::pdf_pages(3)).expect("opens");
        }
        app.pick_override = Some(Vec::new());
        app
    });
    h.run_steps(4);
    h
}

fn card(h: &Harness<'static, PdfCraftApp>) -> Option<egui::Rect> {
    h.ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("dialog").with("card")))
}

/// Document Properties' Advanced tab, the tallest of the dialogs.
fn open_advanced(h: &mut Harness<'static, PdfCraftApp>) {
    h.state_mut().execute("file.properties");
    h.run_steps(4);
    let card = card(h).expect("the dialog shows");
    h.get_by(|n| n.label().as_deref() == Some("Advanced") && n.bounding_box().is_some_and(|b| card.contains(egui::pos2(b.x0 as f32, b.y0 as f32))))
        .click();
    h.run_steps(8);
}

/// The commands whose dialogs run past a `width` × `height` window.
fn dialogs_outside(width: f32, height: f32) -> Vec<String> {
    dialogs_outside_in("en", width, height)
}

/// [`dialogs_outside`] with the interface in `language`.
fn dialogs_outside_in(language: &str, width: f32, height: f32) -> Vec<String> {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut outside = Vec::new();
    let mut seen = 0;
    for spec in COMMANDS {
        let mut h = window_in(language, width, height, &["doc.pdf"]);
        h.state_mut().execute(spec.id);
        h.run_steps(6);
        if h.state().dialog.is_none() {
            continue;
        }
        let Some(card) = card(&h) else { continue };
        seen += 1;
        if !screen.expand(0.5).contains_rect(card) {
            outside.push(format!("{} {card:?}", spec.id));
        }
    }
    assert!(seen > 30, "only {seen} dialogs opened");
    outside
}

#[test]
fn every_dialog_fits_an_800_by_600_window() {
    let outside = dialogs_outside(800.0, 600.0);
    assert!(outside.is_empty(), "dialogs outside an 800×600 window: {outside:#?}");
}

/// UI-10: every dialog keeps inside an 800×600 window in each translated language too, whose
/// labels run longer than the English (German, French, Spanish, Portuguese) or are drawn in
/// other faces (Chinese, Japanese, Korean, Vietnamese). A build without the craft-i18n catalogs
/// (no `CRAFT_I18N_DIR`) offers English only, and these skip, as one without a face for a
/// language's script skips that language.
macro_rules! dialogs_fit_in {
    ($size:expr; $($name:ident => $code:literal),* $(,)?) => {$(
        #[test]
        fn $name() {
            let [width, height]: [f32; 2] = $size;
            assert!(psg_i18n::language($code).is_some(), "{} is one of PSG's languages", $code);
            if PdfCraftApp::new().set_option("language", $code).is_err() {
                println!("{}: skipped, built without craft-i18n (set CRAFT_I18N_DIR)", stringify!($name));
                return;
            }
            // A build without a face for the language's script (Korean's comes with the release
            // faces, packaging/fetch-psg-fonts.sh) can't draw it, and egui stops a test at a
            // missing glyph.
            let native = psg_i18n::language($code).map_or("", |l| l.native_name);
            let drawable = window(800.0, 600.0, &[])
                .ctx
                .fonts_mut(|f| native.chars().filter(|c| c.is_alphabetic()).all(|c| f.has_glyph(&egui::FontId::proportional(14.0), c)));
            if !drawable {
                println!("{}: skipped, built without a face for {}", stringify!($name), $code);
                return;
            }
            let outside = dialogs_outside_in($code, width, height);
            assert!(outside.is_empty(), "dialogs outside a {width}×{height} window in {}: {outside:#?}", $code);
        }
    )*};
}

dialogs_fit_in! { [800.0, 600.0];
    every_dialog_fits_an_800_by_600_window_in_simplified_chinese => "zh-hans",
    every_dialog_fits_an_800_by_600_window_in_traditional_chinese => "zh-hant",
    every_dialog_fits_an_800_by_600_window_in_korean => "ko",
    every_dialog_fits_an_800_by_600_window_in_japanese => "ja",
    every_dialog_fits_an_800_by_600_window_in_german => "de",
    every_dialog_fits_an_800_by_600_window_in_french => "fr",
    every_dialog_fits_an_800_by_600_window_in_spanish => "es",
    every_dialog_fits_an_800_by_600_window_in_portuguese => "pt-br",
    every_dialog_fits_an_800_by_600_window_in_vietnamese => "vi",
}

// The smallest window the app allows: a row that would push a dialog out of it wraps, moves part
// of itself to the next row, or puts a label above its control (`widgets::row_or_wrap`).
dialogs_fit_in! { MIN_WINDOW_SIZE;
    every_dialog_fits_the_smallest_window_in_simplified_chinese => "zh-hans",
    every_dialog_fits_the_smallest_window_in_traditional_chinese => "zh-hant",
    every_dialog_fits_the_smallest_window_in_korean => "ko",
    every_dialog_fits_the_smallest_window_in_japanese => "ja",
    every_dialog_fits_the_smallest_window_in_german => "de",
    every_dialog_fits_the_smallest_window_in_french => "fr",
    every_dialog_fits_the_smallest_window_in_spanish => "es",
    every_dialog_fits_the_smallest_window_in_portuguese => "pt-br",
    every_dialog_fits_the_smallest_window_in_vietnamese => "vi",
}

/// Every PSG language but English has its tests above, at 800×600 and at the smallest window.
#[test]
fn every_translated_language_has_an_800_by_600_test() {
    let tested = ["zh-hans", "zh-hant", "ko", "ja", "de", "fr", "es", "pt-br", "vi"];
    for language in psg_i18n::translated() {
        assert!(tested.contains(&language.code), "{} has no dialog tests for its window sizes", language.code);
    }
}

#[test]
fn every_dialog_fits_the_smallest_window() {
    let [width, height] = MIN_WINDOW_SIZE;
    let outside = dialogs_outside(width, height);
    assert!(outside.is_empty(), "dialogs outside the {width}×{height} minimum window: {outside:#?}");
}

#[test]
fn a_dialog_with_a_list_of_its_own_keeps_its_button_in_the_dialog() {
    // Keyboard Shortcuts scrolls its list; the list leaves room under it for Close, which stays
    // clear of the card's bottom padding rather than scrolling with the list.
    let mut h = window(800.0, 600.0, &["doc.pdf"]);
    h.state_mut().execute("help.shortcuts");
    h.run_steps(8);
    let card = card(&h).expect("the dialog shows");
    let close = h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Close") && n.bounding_box().is_some()).rect();
    assert!(card.contains_rect(close) && close.bottom() <= card.bottom() - 8.0, "Close {close:?} clear of the card's edge {card:?}");
}

#[test]
fn the_home_page_open_button_stays_in_a_narrow_page() {
    // At the smallest window, the tool list leaves the home page a narrow column.
    let [width, height] = MIN_WINDOW_SIZE;
    let h = window(width, height, &[]);
    let open =
        h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Open file") && n.bounding_box().is_some()).rect();
    let prompt = h.get_by(|n| n.value().as_deref() == Some("Drop a PDF here, or") && n.bounding_box().is_some()).rect();
    assert!(open.right() <= width && prompt.right() <= width, "Open file {open:?} and its prompt {prompt:?} inside the {width}-point window");
}

#[test]
fn a_dialog_taller_than_the_window_scrolls_and_keeps_its_buttons() {
    let mut h = window(800.0, 600.0, &["doc.pdf"]);
    open_advanced(&mut h);
    let card = card(&h).expect("the dialog shows");
    assert!(card.bottom() <= 600.5, "card {card:?}");
    let close = h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Close") && n.bounding_box().is_some()).rect();
    assert!(card.contains_rect(close), "Close {close:?} inside the card {card:?}");
}

#[test]
fn the_properties_advanced_tab_shows_its_last_row_when_the_window_has_room() {
    let mut h = window(1400.0, 900.0, &["doc.pdf"]);
    open_advanced(&mut h);
    let card = card(&h).expect("the dialog shows");
    let close = h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Close") && n.bounding_box().is_some()).rect();
    let repairs: Vec<egui::Rect> =
        h.query_all_by(|n| n.value().as_deref() == Some("Repairs") && n.bounding_box().is_some()).map(|n| n.rect()).collect();
    assert!(!repairs.is_empty(), "no Repairs row");
    for r in repairs {
        assert!(card.contains_rect(r) && r.bottom() <= close.top(), "Repairs {r:?} above Close {close:?} in {card:?}");
    }
}

#[test]
fn scrolled_tabs_are_never_cut_at_the_strip_edges() {
    let names = [
        "Quarterly report draft one.pdf",
        "Quarterly report draft two.pdf",
        "Quarterly report draft three.pdf",
        "Quarterly report draft four.pdf",
        "Quarterly report draft five.pdf",
    ];
    for width in [700.0, 800.0, 1000.0] {
        let mut h = window(width, 600.0, &names);
        let check = |h: &Harness<'static, PdfCraftApp>, when: &str| {
            // A tab shown between the scroll arrows is shown whole, inside the strip that clips
            // the tabs an item gap from each arrow; the others end before that gap, where the
            // strip clips them away entirely.
            let gap = h.ctx.global_style().spacing.item_spacing.x;
            let left = h.get_by_label("Scroll tabs left").rect().right();
            let right = h.get_by_label("Scroll tabs right").rect().left();
            let mut shown = 0;
            for tab in h.query_all_by(|n| {
                n.role() == egui::accesskit::Role::Tab && n.bounding_box().is_some() && n.label().is_some_and(|l| l.ends_with(".pdf"))
            }) {
                let r = tab.rect();
                let name = tab.accesskit_node().label();
                if (left..right).contains(&r.center().x) {
                    shown += 1;
                    // The tab strip's row keeps 4 points between its items.
                    let strip_gap = 4.0;
                    assert!(
                        r.left() >= left + strip_gap - 1.0 && r.right() <= right - strip_gap + 1.0,
                        "{width} {when}: {name:?} {r:?} cut by the strip's edges beside the arrows at {left} and {right}"
                    );
                } else {
                    assert!(
                        r.right() <= left + gap || r.left() >= right - gap,
                        "{width} {when}: {name:?} {r:?} shows in part beside the arrows at {left} and {right}"
                    );
                }
            }
            assert!(shown > 0, "{width} {when}: no tab shown");
        };
        check(&h, "last tab active");
        h.state_mut().active = Some(0);
        h.run_steps(8);
        check(&h, "first tab active");
        h.get_by_label("Scroll tabs right").click();
        h.run_steps(8);
        check(&h, "scrolled right once");
    }
}

/// A wheel or trackpad moves the scrolling tab strip by as little as it is turned: the strip
/// rests on a whole tab only after the active tab is brought into view, not after every scroll.
#[test]
fn a_small_wheel_turn_moves_the_scrolling_tabs() {
    let names = [
        "Quarterly report draft one.pdf",
        "Quarterly report draft two.pdf",
        "Quarterly report draft three.pdf",
        "Quarterly report draft four.pdf",
        "Quarterly report draft five.pdf",
    ];
    let mut h = window(700.0, 600.0, &names);
    h.run_steps(8);
    let tab = |h: &Harness<'static, PdfCraftApp>| {
        h.get_by(|n| n.role() == egui::accesskit::Role::Tab && n.label().as_deref() == Some("Quarterly report draft five.pdf")).rect()
    };
    let before = tab(&h);
    h.hover_at(before.center());
    h.run_steps(1);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 30.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    h.run_steps(20);
    let moved = tab(&h).left() - before.left();
    assert!((10.0..60.0).contains(&moved), "a 30-point turn moved the tabs {moved} points");
}

#[test]
fn the_home_page_quick_actions_stay_in_the_window() {
    for width in [800.0, 1280.0] {
        let h = window(width, 700.0, &[]);
        let page = h.get_by_label("Open file").rect();
        let chips: Vec<egui::Rect> = ["Create a PDF", "Combine files", "Export a PDF", "Fill & Sign", "Scan & OCR"]
            .iter()
            .map(|label| {
                h.query_all_by(|n| n.label().as_deref() == Some(*label) && n.bounding_box().is_some())
                    .map(|n| n.rect())
                    .filter(|r| r.top() > page.bottom())
                    .max_by(|a, b| a.left().total_cmp(&b.left()))
                    .unwrap_or_else(|| panic!("{width}: no {label} chip under Open file"))
            })
            .collect();
        for c in &chips {
            assert!(c.left() >= 0.0 && c.right() <= width, "{width}: chip {c:?} outside the window");
        }
    }
}
