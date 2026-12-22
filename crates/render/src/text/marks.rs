//! Where each marked-content sequence of a page is drawn: the box around its glyphs, paths and
//! pictures, in page view space (points, y down). The reading order tool numbers a page's tags
//! with it.

use super::{
    Affine, BezPath, BlendMode, ClipPath, Context, Device, Glyph, GlyphDrawMode, HashMap, Image, InterpreterCache, InterpreterSettings, Paint,
    PathDrawMode, Pdf, Rect, Shape, SoftMask, TransformExt, interpret_page,
};

/// More marked-content ids than this on one page are not followed: the boxes are a picture of the
/// page, and a page with more sequences than this is beyond one.
const MAX_MARKS: usize = 65_536;

#[derive(Default)]
struct MarkDevice {
    /// The open marked-content sequences, innermost last: each one's id, if it has one.
    open: Vec<Option<i32>>,
    boxes: HashMap<i32, Rect>,
    page: Rect,
    /// The visible area under each clip pushed, innermost last (view space).
    clips: Vec<Rect>,
}

impl MarkDevice {
    /// The id of the innermost open sequence that has one: the content it draws belongs to it.
    fn current(&self) -> Option<i32> {
        self.open.iter().rev().find_map(|id| *id)
    }

    fn add(&mut self, b: Rect) {
        let Some(id) = self.current() else { return };
        if !(b.x0.is_finite() && b.y0.is_finite() && b.x1.is_finite() && b.y1.is_finite()) {
            return;
        }
        // What lies wholly off the page, or outside the clip, isn't seen, so it marks nothing.
        let visible = self.clips.last().copied().unwrap_or(self.page);
        let clipped = Rect::new(b.x0.max(visible.x0), b.y0.max(visible.y0), b.x1.min(visible.x1), b.y1.min(visible.y1));
        if clipped.x0 > clipped.x1 || clipped.y0 > clipped.y1 {
            return;
        }
        if self.boxes.len() >= MAX_MARKS && !self.boxes.contains_key(&id) {
            return;
        }
        self.boxes.entry(id).and_modify(|r| *r = r.union(clipped)).or_insert(clipped);
    }
}

fn corners_box(points: impl IntoIterator<Item = kurbo::Point>) -> Option<Rect> {
    let mut b: Option<Rect> = None;
    for p in points {
        if p.is_finite() {
            b = Some(b.map_or_else(|| Rect::from_points(p, p), |r| r.union_pt(p)));
        }
    }
    b
}

impl<'a> Device<'a> for MarkDevice {
    fn set_soft_mask(&mut self, _: Option<SoftMask<'a>>) {}
    fn set_blend_mode(&mut self, _: BlendMode) {}
    fn draw_path(&mut self, path: &BezPath, transform: Affine, _: &Paint<'a>, _: &PathDrawMode) {
        if self.current().is_some() {
            let b = path.bounding_box();
            if let Some(r) = corners_box([(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)].map(|(x, y)| transform * kurbo::Point::new(x, y))) {
                self.add(r);
            }
        }
    }
    fn push_clip_path(&mut self, clip: &ClipPath) {
        // Clip paths arrive in view space. A damaged clip (NaN edges) leaves the area as it was.
        let b = clip.path.bounding_box();
        let outer = self.clips.last().copied().unwrap_or(self.page);
        let visible = if [b.x0, b.y0, b.x1, b.y1].iter().all(|v| v.is_finite()) {
            Rect::new(outer.x0.max(b.x0), outer.y0.max(b.y0), outer.x1.min(b.x1), outer.y1.min(b.y1))
        } else {
            outer
        };
        self.clips.push(visible);
    }
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}
    fn draw_glyph(&mut self, glyph: &Glyph<'a>, transform: Affine, glyph_transform: Affine, _: &Paint<'a>, _: &GlyphDrawMode) {
        if self.current().is_none() {
            return;
        }
        // Invisible text (an OCR layer) counts too: it is the text a reader is given, where the
        // picture under it shows the words.
        let t = transform * glyph_transform;
        // The em box, as text selection measures it: 1000 units to the em, from the descender
        // (−200) to the ascender (800), as wide as the glyph's advance.
        let advance = match glyph {
            Glyph::Outline(g) => g.advance_width().filter(|a| a.is_finite() && *a > 0.0).map(f64::from).unwrap_or(500.0),
            Glyph::Type3(g) => g.advance_width().filter(|a| a.is_finite() && *a > 0.0).map(f64::from).unwrap_or(600.0),
        };
        let em = [(0.0, -200.0), (advance, -200.0), (advance, 800.0), (0.0, 800.0)];
        if let Some(r) = corners_box(em.map(|(x, y)| t * kurbo::Point::new(x, y))) {
            // A glyph larger than the page is a damaged matrix, not text.
            if r.width() <= self.page.width().max(1.0) * 2.0 && r.height() <= self.page.height().max(1.0) * 2.0 {
                self.add(r);
            }
        }
    }
    fn draw_image(&mut self, image: Image<'a, '_>, transform: Affine) {
        if self.current().is_none() {
            return;
        }
        let (w, h) = (f64::from(image.width()), f64::from(image.height()));
        if let Some(r) = corners_box([(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| transform * kurbo::Point::new(x, y))) {
            self.add(r);
        }
    }
    fn pop_clip_path(&mut self) {
        self.clips.pop();
    }
    fn pop_transparency_group(&mut self) {}
    fn begin_marked_content(&mut self, _: &[u8], mcid: Option<i32>) {
        self.open.push(mcid);
    }
    fn end_marked_content(&mut self) {
        self.open.pop();
    }
    fn begin_annotations(&mut self) {
        // Annotations are drawn after the page content: none of them is in its sequences.
        self.open.clear();
    }
}

/// The box each page-local marked-content id draws on the 0-based `page`, in page view space:
/// `[x0, y0, x1, y1]`. Ids that draw nothing visible have no box.
pub(crate) fn mark_boxes(pdf: &Pdf, page: usize, settings: &InterpreterSettings) -> Result<HashMap<i32, [f32; 4]>, String> {
    let pages = pdf.pages();
    let p = pages.get(page).ok_or("the page could not be read")?;
    let (w, h) = p.render_dimensions();
    let cache = InterpreterCache::new();
    let initial = p.initial_transform(true).to_kurbo();
    let c = p.intersected_crop_box();
    let mut ctx = Context::new(initial, Rect::new(0.0, 0.0, f64::from(w), f64::from(h)), &cache, p.xref(), settings.clone());
    let mut dev = MarkDevice { page: initial.transform_rect_bbox(Rect::new(c.x0, c.y0, c.x1, c.y1)), ..MarkDevice::default() };
    interpret_page(p, &mut ctx, &mut dev);
    Ok(dev.boxes.into_iter().map(|(id, r)| (id, [r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32])).collect())
}
