//! Measure ▸ Geospatial location in the real shell (egui_kittest): the place under the pointer,
//! places clicked on a map, and the distance and area between them.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use pdfcraft_ui_egui::PdfCraftApp;

/// A page whose lower half is a map one degree square at the equator.
const MAP: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /VP [ << /Type /Viewport /BBox [0 0 400 200] /Name (Map) /Measure << /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS /EPSG 4326 >> /GPTS [0 0 1 0 1 1 0 1] /LPTS [0 0 0 1 1 1 1 0] >> >> ] >> endobj
trailer << /Root 1 0 R >>
%%EOF";

fn click(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(2);
}

#[test]
fn geospatial_location_shows_places_and_measures_between_them() {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PdfCraftApp::new();
        app.set_option("language", "en").unwrap();
        app.open_bytes("map.pdf", None, MAP.to_vec()).unwrap();
        app
    });
    h.run_steps(4);
    assert!(h.state_mut().execute("measure.geo"));
    h.run_steps(3);
    h.get_by_label("Coordinate system: EPSG:4326");
    let id = h.state().views[0].id;
    let r = h.state().views[0].page_screen_rect(0).expect("on screen");
    let info = h.state().session.get(id).unwrap().info.pages[0].clone();
    let at = |u: [f32; 2]| {
        let v = info.user_to_view(u[0], u[1]);
        let scale = r.width() / info.width;
        egui::pos2(r.left() + v[0] * scale, r.top() + v[1] * scale)
    };
    // The map's centre.
    h.hover_at(at([200.0, 100.0]));
    h.run_steps(2);
    h.get_by_label("Pointer: 0.50000° N, 0.50000° E");
    // Above the map nothing is placed.
    click(&mut h, at([200.0, 300.0]));
    h.get_by_label("Click the first place to begin.");
    for p in [[20.0, 100.0], [20.0, 190.0], [380.0, 190.0]] {
        click(&mut h, at(p));
    }
    h.get_by_label("Last place: 0.95000° N, 0.95000° E");
    // The readout lines are labels: their text is each one's value.
    let texts: Vec<String> = h.query_all_by_role(egui::accesskit::Role::Label).filter_map(|n| n.accesskit_node().value()).collect();
    let distance = texts.iter().find(|t| t.starts_with("Distance: ")).expect("a distance");
    let km: f64 = distance.trim_start_matches("Distance: ").trim_end_matches(" km").parse().expect("kilometres");
    // 0.45° of latitude, then 0.9° of longitude at 0.95° N.
    assert!((km - 149.9).abs() < 1.0, "{distance}");
    assert!(texts.iter().any(|t| t.starts_with("Area: ") && t.ends_with(" km²")), "{texts:?}");
    h.get_by_label("Copy coordinates");
    // Reading a map changes nothing.
    assert_eq!(h.state().session.get(id).unwrap().can_undo(), None);
}
