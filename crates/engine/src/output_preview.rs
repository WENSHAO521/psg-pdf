//! Print production ▸ Output preview: how a page separates into cyan, magenta, yellow and black
//! ink, and how much ink it lays down. The page is drawn as the viewer shows it and its colours
//! converted into a CMYK printing condition with the colour engine: the document's own CMYK
//! output intent when it has one, otherwise a coated offset press. It is a simulation from the
//! page's displayed colours: spot inks show through their process equivalents and colours that
//! are already CMYK in the file are converted through screen RGB like the rest.

use pdfcraft_cos::{Document as Cos, Object};
use pdfcraft_render::{PageRenderer, RenderRequest};

use crate::export::ExportSource;
use crate::print_raster::over_white;

/// The ink plates, in order.
pub const PLATES: [&str; 4] = ["Cyan", "Magenta", "Yellow", "Black"];

/// A page separated into ink coverage, one value per plate and pixel (0 to 255 for 0 to 100%).
#[derive(Clone, Debug, PartialEq)]
pub struct OutputPreview {
    pub width: u32,
    pub height: u32,
    pub cmyk: Vec<[u8; 4]>,
    /// The printing condition the page was separated for (the output intent's, or the built-in
    /// coated press).
    pub condition: String,
}

/// Percent from a 0–255 coverage.
fn percent(v: u8) -> f64 {
    f64::from(v) * 100.0 / 255.0
}

impl OutputPreview {
    /// The coverage of each plate at pixel (`x`, `y`), in percent.
    pub fn coverage_at(&self, x: u32, y: u32) -> Option<[f64; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let px = self.cmyk.get(y as usize * self.width as usize + x as usize)?;
        Some(px.map(percent))
    }

    /// The highest total ink (the four plates added) anywhere on the page, in percent.
    pub fn max_total(&self) -> f64 {
        self.cmyk.iter().map(|px| px.iter().map(|v| u32::from(*v)).sum::<u32>()).max().map_or(0.0, |t| f64::from(t) * 100.0 / 255.0)
    }

    /// The share of the page (0 to 1) whose total ink is above `limit` percent.
    pub fn share_over(&self, limit: f64) -> f64 {
        if self.cmyk.is_empty() {
            return 0.0;
        }
        let over = self.cmyk.iter().filter(|px| px.iter().map(|v| percent(*v)).sum::<f64>() > limit).count();
        over as f64 / self.cmyk.len() as f64
    }

    /// Each plate's average coverage over the page, in percent.
    pub fn plate_averages(&self) -> [f64; 4] {
        let mut sums = [0u64; 4];
        for px in &self.cmyk {
            for (s, v) in sums.iter_mut().zip(px) {
                *s += u64::from(*v);
            }
        }
        let n = self.cmyk.len().max(1) as f64;
        sums.map(|s| s as f64 * 100.0 / 255.0 / n)
    }

    /// The page as it would print with only the `shown` plates, as opaque RGBA: each ink a
    /// subtractive filter on white paper. Pixels whose total ink is above `limit` percent are
    /// marked in a warning colour when one is given.
    pub fn rgba(&self, shown: [bool; 4], limit: Option<f64>) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.cmyk.len() * 4);
        for px in &self.cmyk {
            let total: f64 = px.iter().map(|v| percent(*v)).sum();
            if limit.is_some_and(|l| total > l) {
                out.extend_from_slice(&[0, 200, 255, 255]);
                continue;
            }
            let [c, m, y, k] = std::array::from_fn(|i| if shown[i] { f64::from(px[i]) / 255.0 } else { 0.0 });
            let channel = |ink: f64| ((1.0 - ink) * (1.0 - k) * 255.0).round().clamp(0.0, 255.0) as u8;
            out.extend_from_slice(&[channel(c), channel(m), channel(y), 255]);
        }
        out
    }
}

/// The document's CMYK output intent profile and its name, if it has one.
fn output_intent(cos: &Cos) -> Option<(Vec<u8>, String)> {
    let root = cos.root()?;
    let catalog = cos.get(root);
    let list = catalog.as_dict()?.get(b"OutputIntents").map(|o| cos.resolve(o))?;
    let Object::Array(list) = &*list else { return None };
    list.iter().take(16).find_map(|i| {
        let intent = cos.resolve(i);
        let d = intent.as_dict()?;
        let profile = d.get(b"DestOutputProfile").map(|p| cos.resolve(p))?;
        let Object::Stream(s) = &*profile else { return None };
        let bytes = s.decoded_within(32 << 20).ok()?;
        let parsed = craft_cms::Profile::parse(&bytes).ok()?;
        if parsed.color_space != craft_cms::ColorSpace::Cmyk {
            return None;
        }
        let name = ["OutputConditionIdentifier", "OutputCondition", "Info"]
            .iter()
            .find_map(|k| d.get(k.as_bytes()).and_then(|v| cos.resolve(v).as_string().map(|s| s.to_text())))
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "Output intent".into());
        Some((bytes, name))
    })
}

/// The work of separating one page, gathered from the document so it can run on another thread:
/// a snapshot of the document, the page, the scale it is drawn at and the printing condition.
pub struct PreviewJob {
    src: ExportSource,
    page: usize,
    scale: f32,
    target: craft_cms::Profile,
    condition: String,
}

impl PreviewJob {
    /// Draw the page and separate it into ink.
    pub fn run(self) -> Result<OutputPreview, String> {
        let PreviewJob { src, page, scale, target, condition } = self;
        let mut renderer = PageRenderer::new(src.bytes.clone(), src.config.clone());
        let r = renderer.render(RenderRequest { page, scale, ..Default::default() });
        if let Some(e) = r.error {
            return Err(format!("page {}: {e}", page + 1));
        }
        let mut rgba = r.rgba.to_vec();
        over_white(&mut rgba, false);
        let t = craft_cms::cached(craft_cms::Builtin::Srgb.profile(), &target, craft_cms::TransformOptions::default())
            .map_err(|e| format!("can't separate into the printing condition: {e}"))?;
        let mut cmyk = vec![0u8; rgba.len()];
        t.convert_u8(&rgba, 4, &mut cmyk, 4, false).map_err(|e| format!("can't separate into the printing condition: {e}"))?;
        let cmyk = cmyk.as_chunks::<4>().0.to_vec();
        Ok(OutputPreview { width: r.width, height: r.height, cmyk, condition })
    }
}

impl crate::Document {
    /// The work of separating page `page` (0-based) at `dpi` (36 to 300), ready to run on
    /// another thread with [`PreviewJob::run`].
    pub fn output_preview_job(&self, page: usize, dpi: f64) -> Result<PreviewJob, String> {
        let src = self.export_source();
        let &(w, h) = src.sizes.get(page).ok_or_else(|| format!("page {} does not exist", page + 1))?;
        let dpi = if dpi.is_finite() { dpi.clamp(36.0, 300.0) } else { 72.0 };
        let intent = self.editor.as_ref().and_then(|e| output_intent(&e.cos));
        let (target, condition) = match &intent {
            Some((bytes, name)) => (craft_cms::Profile::parse(bytes).map_err(|e| e.to_string())?, name.clone()),
            None => (craft_cms::Builtin::CoatedCmyk.profile().clone(), "Coated offset press (built in)".into()),
        };
        let scale = pdfcraft_render::effective_scale(w, h, (dpi / 72.0) as f32);
        Ok(PreviewJob { src, page, scale, target, condition })
    }

    /// Page `page` (0-based) separated into ink, drawn at `dpi` (36 to 300).
    pub fn output_preview(&self, page: usize, dpi: f64) -> Result<OutputPreview, String> {
        self.output_preview_job(page, dpi)?.run()
    }
}

/// A job must be able to move to a worker thread.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<PreviewJob>();
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_totals_and_plates_are_read_from_the_separation() {
        let preview = OutputPreview { width: 2, height: 1, cmyk: vec![[255, 255, 255, 255], [0, 0, 0, 128]], condition: "test".into() };
        assert_eq!(preview.coverage_at(1, 0).map(|c| c[3].round()), Some(50.0));
        assert_eq!(preview.coverage_at(2, 0), None);
        assert!((preview.max_total() - 400.0).abs() < 1e-9);
        assert!((preview.share_over(300.0) - 0.5).abs() < 1e-9);
        let averages = preview.plate_averages();
        assert!((averages[0] - 50.0).abs() < 1e-9 && (averages[3] - 75.1).abs() < 0.1, "{averages:?}");
        // Black alone: the first pixel is black, the second half grey.
        let k = preview.rgba([false, false, false, true], None);
        assert_eq!(&k[..4], &[0, 0, 0, 255]);
        assert_eq!(k[4], 127);
        // Cyan alone on the first pixel: no red.
        let c = preview.rgba([true, false, false, false], None);
        assert_eq!(&c[..4], &[0, 255, 255, 255]);
        // Over the limit: marked.
        assert_eq!(&preview.rgba([true; 4], Some(300.0))[..4], &[0, 200, 255, 255]);
    }
}
