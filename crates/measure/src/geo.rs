//! Geospatial measuring (ISO 32000-2 §12.10): a page viewport whose `/Measure` dictionary has
//! `/Subtype /GEO` ties points of the page to latitude and longitude. `/LPTS` lists points of
//! the unit square mapped onto the viewport's `/BBox`, `/GPTS` the latitude and longitude of
//! each, in degrees. Between them PdfCraft fits an affine map by least squares, so a point
//! anywhere in the viewport has a location; distances follow the WGS 84 ellipsoid (Vincenty's
//! inverse formula) and areas a sphere of the same surface.

use pdfcraft_cos::{Dict, Document, Object};

use crate::Point;

/// The WGS 84 ellipsoid: semi-major axis (metres) and flattening.
const WGS84_A: f64 = 6_378_137.0;
const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// The radius of the sphere with the WGS 84 ellipsoid's surface area (the authalic radius).
const AUTHALIC_RADIUS: f64 = 6_371_007.181;
/// The most correspondence points read from one viewport.
const MAX_POINTS: usize = 256;

/// A place on the earth, in degrees: latitude north positive, longitude east positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

impl LatLon {
    /// The place as people write it: `25.03300° N, 121.56540° E`, five decimals (about a metre).
    pub fn text(self) -> String {
        let ns = if self.lat < 0.0 { "S" } else { "N" };
        let ew = if self.lon < 0.0 { "W" } else { "E" };
        format!("{:.5}° {ns}, {:.5}° {ew}", self.lat.abs(), self.lon.abs())
    }
}

/// A geospatial viewport of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoViewport {
    /// Its rectangle in user space.
    pub bbox: [f64; 4],
    /// Its `/Name`, if any.
    pub name: Option<String>,
    /// What its coordinate system says it is: `EPSG:4326`, or the start of its WKT.
    pub system: Option<String>,
    /// The part of the unit square that holds the map (`/Bounds`), as polygon points.
    bounds: Vec<[f64; 2]>,
    /// The affine map from the unit square to (latitude, longitude): `[a, b, c]` for latitude
    /// and `[d, e, f]` for longitude, `lat = a·u + b·v + c`.
    lat: [f64; 3],
    lon: [f64; 3],
}

impl GeoViewport {
    /// The place at user-space point `p`, when it lies on this viewport's map.
    pub fn location(&self, p: Point) -> Option<LatLon> {
        let [x0, y0, x1, y1] = self.bbox;
        let (w, h) = (x1 - x0, y1 - y0);
        if w.abs() < 1e-9 || h.abs() < 1e-9 {
            return None;
        }
        let (u, v) = ((p[0] - x0) / w, (p[1] - y0) / h);
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) || !inside(&self.bounds, [u, v]) {
            return None;
        }
        let lat = self.lat[0] * u + self.lat[1] * v + self.lat[2];
        let lon = self.lon[0] * u + self.lon[1] * v + self.lon[2];
        (lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0).then(|| LatLon { lat, lon: wrap(lon) })
    }
}

/// `lon` moved by whole turns to within half a turn of `near`.
fn unwrap_near(lon: f64, near: f64) -> f64 {
    if !lon.is_finite() || !near.is_finite() {
        return lon;
    }
    near + wrap(lon - near)
}

fn wrap(lon: f64) -> f64 {
    let l = (lon + 180.0).rem_euclid(360.0) - 180.0;
    if l == -180.0 && lon > 0.0 { 180.0 } else { l }
}

/// Whether `p` lies in the polygon `poly` (even-odd rule). No polygon: the whole square.
fn inside(poly: &[[f64; 2]], p: [f64; 2]) -> bool {
    if poly.len() < 3 {
        return true;
    }
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    // On the edge counts as inside: a map's corner is on the map.
    c || poly.windows(2).chain(std::iter::once(&[poly[poly.len() - 1], poly[0]][..])).any(|e| on_segment(e[0], e[1], p))
}

fn on_segment(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> bool {
    let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    cross.abs() < 1e-9
        && p[0] >= a[0].min(b[0]) - 1e-9
        && p[0] <= a[0].max(b[0]) + 1e-9
        && p[1] >= a[1].min(b[1]) - 1e-9
        && p[1] <= a[1].max(b[1]) + 1e-9
}

fn numbers(doc: &Document, d: &Dict, key: &[u8]) -> Vec<f64> {
    d.get(key)
        .map(|o| doc.resolve(o))
        .and_then(|o| o.as_array().map(|a| a.iter().take(MAX_POINTS * 2).filter_map(|x| doc.resolve(x).as_f64()).collect()))
        .unwrap_or_default()
}

/// Least-squares fit of `t = a·u + b·v + c` over the samples; `None` when the points are on one
/// line (the map is undetermined).
fn fit(samples: &[([f64; 2], f64)]) -> Option<[f64; 3]> {
    // Normal equations of the 3×3 system.
    let mut m = [[0.0f64; 3]; 3];
    let mut r = [0.0f64; 3];
    for ([u, v], t) in samples {
        let row = [*u, *v, 1.0];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            r[i] += row[i] * t;
        }
    }
    solve3(m, r)
}

fn solve3(m: [[f64; 3]; 3], r: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(&m);
    let scale = m.iter().flatten().map(|v| v.abs()).fold(0.0, f64::max).max(1e-300);
    if !d.is_finite() || d.abs() <= 1e-12 * scale.powi(3) {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, slot) in out.iter_mut().enumerate() {
        let mut mk = m;
        for i in 0..3 {
            mk[i][k] = r[i];
        }
        *slot = det(&mk) / d;
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

fn system(doc: &Document, measure: &Dict) -> Option<String> {
    let gcs = measure.get(b"GCS").map(|o| doc.resolve(o)).and_then(|o| o.as_dict().cloned())?;
    if let Some(code) = gcs.get(b"EPSG").map(|o| doc.resolve(o)).and_then(|o| o.as_int()) {
        return Some(format!("EPSG:{code}"));
    }
    let wkt = gcs.get(b"WKT").map(|o| doc.resolve(o)).and_then(|o| o.as_string().map(pdfcraft_cos::PdfString::to_text))?;
    // The WKT's own name for the system: the first quoted string.
    let name = wkt.split('"').nth(1).map(str::to_owned);
    Some(name.unwrap_or_else(|| wkt.chars().take(40).collect()))
}

/// Read one viewport dictionary, when it is geospatial and its points determine a map.
fn viewport(doc: &Document, vp: &Dict) -> Option<GeoViewport> {
    let measure = vp.get(b"Measure").map(|o| doc.resolve(o)).and_then(|o| o.as_dict().cloned())?;
    if measure.get(b"Subtype").map(|o| doc.resolve(o)).as_deref().and_then(Object::as_name) != Some(b"GEO") {
        return None;
    }
    let b = numbers(doc, vp, b"BBox");
    let [a, c, e, f] = b.as_slice() else { return None };
    let bbox = [a.min(*e), c.min(*f), a.max(*e), c.max(*f)];
    let lpts = numbers(doc, &measure, b"LPTS");
    let gpts = numbers(doc, &measure, b"GPTS");
    let pairs = (lpts.len() / 2).min(gpts.len() / 2);
    if pairs < 3 {
        return None;
    }
    let mut lat = Vec::with_capacity(pairs);
    let mut lon = Vec::with_capacity(pairs);
    // A map across the antimeridian has corners at 179° and −179°: each longitude is taken on the
    // branch nearest the first one (−179° as 181°), so the fit runs across the map and not round
    // the other side of the earth. `location` wraps the result back into −180°..180°.
    let first_lon = gpts.get(1).copied().unwrap_or(0.0);
    for i in 0..pairs {
        let uv = [lpts[2 * i], lpts[2 * i + 1]];
        lat.push((uv, gpts[2 * i]));
        lon.push((uv, unwrap_near(gpts[2 * i + 1], first_lon)));
    }
    let bounds: Vec<[f64; 2]> = numbers(doc, &measure, b"Bounds").as_chunks::<2>().0.to_vec();
    let name = vp.get(b"Name").map(|o| doc.resolve(o)).and_then(|o| o.as_string().map(pdfcraft_cos::PdfString::to_text));
    Some(GeoViewport { bbox, name, system: system(doc, &measure), bounds, lat: fit(&lat)?, lon: fit(&lon)? })
}

/// The geospatial viewports of the 0-based page, in `/VP` order.
pub fn viewports(doc: &Document, page_index: usize) -> Vec<GeoViewport> {
    let pages = pdfcraft_model::pages(doc);
    let Some(page) = pages.get(page_index) else { return Vec::new() };
    let Some(vps) = page.dict.get(b"VP").map(|o| doc.resolve(o)).and_then(|o| o.as_array().cloned()) else { return Vec::new() };
    vps.iter().take(MAX_POINTS).filter_map(|v| doc.resolve(v).as_dict().cloned()).filter_map(|d| viewport(doc, &d)).collect()
}

/// The place at user-space point `p` of the page: the last geospatial viewport holding it
/// decides, as the last viewport of `/VP` holding a point is the one that applies.
pub fn location(viewports: &[GeoViewport], p: Point) -> Option<LatLon> {
    viewports.iter().rev().find(|v| v.location(p).is_some()).and_then(|v| v.location(p))
}

/// The distance between two places on the WGS 84 ellipsoid, in metres (Vincenty's inverse
/// formula; antipodal points where it doesn't converge fall back to the great circle).
pub fn distance(a: LatLon, b: LatLon) -> f64 {
    let (a_, f) = (WGS84_A, WGS84_F);
    let b_ = a_ * (1.0 - f);
    let l = (b.lon - a.lon).to_radians();
    let u1 = ((1.0 - f) * a.lat.to_radians().tan()).atan();
    let u2 = ((1.0 - f) * b.lat.to_radians().tan()).atan();
    let (sin_u1, cos_u1, sin_u2, cos_u2) = (u1.sin(), u1.cos(), u2.sin(), u2.cos());
    let mut lambda = l;
    for _ in 0..200 {
        let (sin_l, cos_l) = (lambda.sin(), lambda.cos());
        let sin_sigma = ((cos_u2 * sin_l).powi(2) + (cos_u1 * sin_u2 - sin_u1 * cos_u2 * cos_l).powi(2)).sqrt();
        if sin_sigma == 0.0 {
            return 0.0;
        }
        let cos_sigma = sin_u1 * sin_u2 + cos_u1 * cos_u2 * cos_l;
        let sigma = sin_sigma.atan2(cos_sigma);
        let sin_alpha = cos_u1 * cos_u2 * sin_l / sin_sigma;
        let cos2_alpha = 1.0 - sin_alpha * sin_alpha;
        let cos_2sm = if cos2_alpha.abs() < 1e-15 { 0.0 } else { cos_sigma - 2.0 * sin_u1 * sin_u2 / cos2_alpha };
        let c = f / 16.0 * cos2_alpha * (4.0 + f * (4.0 - 3.0 * cos2_alpha));
        let previous = lambda;
        lambda = l + (1.0 - c) * f * sin_alpha * (sigma + c * sin_sigma * (cos_2sm + c * cos_sigma * (-1.0 + 2.0 * cos_2sm * cos_2sm)));
        if (lambda - previous).abs() < 1e-12 {
            let u_sq = cos2_alpha * (a_ * a_ - b_ * b_) / (b_ * b_);
            let big_a = 1.0 + u_sq / 16384.0 * (4096.0 + u_sq * (-768.0 + u_sq * (320.0 - 175.0 * u_sq)));
            let big_b = u_sq / 1024.0 * (256.0 + u_sq * (-128.0 + u_sq * (74.0 - 47.0 * u_sq)));
            let delta = big_b
                * sin_sigma
                * (cos_2sm
                    + big_b / 4.0
                        * (cos_sigma * (-1.0 + 2.0 * cos_2sm * cos_2sm)
                            - big_b / 6.0 * cos_2sm * (-3.0 + 4.0 * sin_sigma * sin_sigma) * (-3.0 + 4.0 * cos_2sm * cos_2sm)));
            return b_ * big_a * (sigma - delta);
        }
    }
    great_circle(a, b)
}

fn great_circle(a: LatLon, b: LatLon) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let (dp, dl) = (p2 - p1, (b.lon - a.lon).to_radians());
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * AUTHALIC_RADIUS * h.sqrt().min(1.0).asin()
}

/// The length of a path through `places`, in metres.
pub fn path_length(places: &[LatLon]) -> f64 {
    places.windows(2).map(|w| distance(w[0], w[1])).sum()
}

/// The area of the polygon through `places` (closed back to the first), in square metres, on the
/// sphere with the earth's surface area: within a fraction of a percent of the ellipsoid's for
/// regions a map shows.
pub fn area(places: &[LatLon]) -> f64 {
    if places.len() < 3 {
        return 0.0;
    }
    // The spherical polygon area by the sum over its edges of (λ2 − λ1)(2 + sin φ1 + sin φ2).
    let mut sum = 0.0;
    for i in 0..places.len() {
        let (p, q) = (places[i], places[(i + 1) % places.len()]);
        let mut dl = (q.lon - p.lon).to_radians();
        if dl > std::f64::consts::PI {
            dl -= 2.0 * std::f64::consts::PI;
        } else if dl < -std::f64::consts::PI {
            dl += 2.0 * std::f64::consts::PI;
        }
        sum += dl * (2.0 + p.lat.to_radians().sin() + q.lat.to_radians().sin());
    }
    // The sum measures one of the two regions the ring splits the sphere into; which one depends
    // on its direction and on whether it winds round a pole. The places a person marks on a map
    // enclose the smaller region.
    let sphere = 4.0 * std::f64::consts::PI * AUTHALIC_RADIUS * AUTHALIC_RADIUS;
    let a = (sum * AUTHALIC_RADIUS * AUTHALIC_RADIUS / 2.0).abs().rem_euclid(sphere);
    a.min(sphere - a)
}

/// A distance as people read it: metres below a kilometre, else kilometres.
pub fn distance_text(metres: f64) -> String {
    if metres < 1000.0 { format!("{metres:.1} m") } else { format!("{:.3} km", metres / 1000.0) }
}

/// An area as people read it: square metres below a square kilometre, else square kilometres.
pub fn area_text(square_metres: f64) -> String {
    if square_metres < 1_000_000.0 { format!("{square_metres:.0} m²") } else { format!("{:.3} km²", square_metres / 1_000_000.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page with a map viewport over its lower half: the unit square's corners are two degrees
    /// apart, centred on Taipei, inside a diamond-shaped `/Bounds`.
    fn map(bounds: &str) -> Document {
        let bytes = format!(
            "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
             2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
             3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /VP [ << /Type /Viewport /BBox [0 0 400 200] /Name (Map) \
             /Measure << /Type /Measure /Subtype /GEO {bounds} /GCS << /Type /GEOGCS /EPSG 4326 >> \
             /GPTS [24 120.5 26 120.5 26 122.5 24 122.5] /LPTS [0 0 0 1 1 1 1 0] >> >> ] >> endobj\n\
             trailer << /Root 1 0 R >>\n%%EOF"
        );
        Document::open(std::sync::Arc::new(bytes.into_bytes())).unwrap()
    }

    #[test]
    fn a_geospatial_viewport_gives_each_point_its_place() {
        let doc = map("");
        let vps = viewports(&doc, 0);
        assert_eq!(vps.len(), 1);
        assert_eq!((vps[0].name.as_deref(), vps[0].system.as_deref()), (Some("Map"), Some("EPSG:4326")));
        let centre = location(&vps, [200.0, 100.0]).unwrap();
        assert!((centre.lat - 25.0).abs() < 1e-9 && (centre.lon - 121.5).abs() < 1e-9, "{centre:?}");
        assert_eq!(centre.text(), "25.00000° N, 121.50000° E");
        let corner = location(&vps, [400.0, 200.0]).unwrap();
        assert!((corner.lat - 26.0).abs() < 1e-9 && (corner.lon - 122.5).abs() < 1e-9);
        // Above the viewport is no map.
        assert_eq!(location(&vps, [200.0, 300.0]), None);
        // /Bounds cut the map: a diamond leaves the square's corners out.
        let diamond = viewports(&map("/Bounds [0.5 0 1 0.5 0.5 1 0 0.5]"), 0);
        assert!(location(&diamond, [200.0, 100.0]).is_some());
        assert_eq!(location(&diamond, [10.0, 10.0]), None);
    }

    #[test]
    fn distances_follow_the_ellipsoid_and_areas_the_sphere() {
        // One degree of latitude at the equator: 110,574 m on WGS 84.
        let d = distance(LatLon { lat: 0.0, lon: 0.0 }, LatLon { lat: 1.0, lon: 0.0 });
        assert!((d - 110_574.4).abs() < 1.0, "{d}");
        // Flinders Peak to Buninyong, Vincenty's own example: 54,972.271 m.
        let a = LatLon { lat: -(37.0 + 57.0 / 60.0 + 3.72030 / 3600.0), lon: 144.0 + 25.0 / 60.0 + 29.52440 / 3600.0 };
        let b = LatLon { lat: -(37.0 + 39.0 / 60.0 + 10.15610 / 3600.0), lon: 143.0 + 55.0 / 60.0 + 35.38390 / 3600.0 };
        assert!((distance(a, b) - 54_972.271).abs() < 0.01, "{}", distance(a, b));
        assert_eq!(distance(a, a), 0.0);
        // Nearly antipodal points still give a distance.
        assert!(distance(LatLon { lat: 0.0, lon: 0.0 }, LatLon { lat: 0.5, lon: 179.7 }) > 19_000_000.0);
        // A one-degree square at the equator: about 12,364 km² on this sphere.
        let square = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)].map(|(lat, lon)| LatLon { lat, lon });
        let km2 = area(&square) / 1e6;
        assert!((km2 - 12_364.0).abs() < 20.0, "{km2}");
        assert_eq!(path_length(&square[..2]), distance(square[0], square[1]));
        assert_eq!(distance_text(950.04), "950.0 m");
        assert_eq!(distance_text(12_345.0), "12.345 km");
        assert_eq!(area_text(2_500_000.0), "2.500 km²");
        // Round the north pole: the small cap the places mark, not the rest of the earth.
        let cap = [(89.0, -120.0), (89.0, 0.0), (89.0, 120.0)].map(|(lat, lon)| LatLon { lat, lon });
        let km2 = area(&cap) / 1e6;
        assert!(km2 > 30_000.0 && km2 < 40_000.0, "{km2}");
        let reversed: Vec<LatLon> = cap.iter().rev().copied().collect();
        assert!((area(&reversed) / 1e6 - km2).abs() < 1.0, "the direction doesn't matter");
    }

    #[test]
    fn a_map_across_the_antimeridian_reads_across_it() {
        let bytes = "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
             2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
             3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /VP [ << /Type /Viewport /BBox [0 0 400 200] \
             /Measure << /Type /Measure /Subtype /GEO /GPTS [-17 179 -15 179 -15 -179 -17 -179] /LPTS [0 0 0 1 1 1 1 0] >> >> ] >> endobj\n\
             trailer << /Root 1 0 R >>\n%%EOF";
        let doc = Document::open(std::sync::Arc::new(bytes.as_bytes().to_vec())).unwrap();
        let vps = viewports(&doc, 0);
        let centre = location(&vps, [200.0, 100.0]).unwrap();
        assert!((centre.lat + 16.0).abs() < 1e-9 && (centre.lon.abs() - 180.0).abs() < 1e-9, "{centre:?}");
        let east = location(&vps, [300.0, 100.0]).unwrap();
        assert!((east.lon + 179.5).abs() < 1e-9, "{east:?}");
        // Two degrees of longitude apart across the line, not 358.
        let d = distance(location(&vps, [0.0, 100.0]).unwrap(), location(&vps, [400.0, 100.0]).unwrap());
        assert!(d > 200_000.0 && d < 220_000.0, "{d}");
    }
}
