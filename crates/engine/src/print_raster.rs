//! Print as image (Acrobat's Advanced Print Setup ▸ Print As Image): every page
//! sent to the printer as a picture at a chosen resolution, for printers that skip text,
//! shading or transparency. The pages are rendered the way the viewer shows them (reading
//! colours off, the print's own colours) with only what the print's content choice keeps, made
//! into an image-only document, and that document is imposed on the paper like any other. The
//! print is no longer searchable text. With app-managed colour the pictures are converted into
//! the printer's ICC profile ([`pdfcraft_print::colour`]).

use pdfcraft_cos::{SaveOptions, write_incremental};
use pdfcraft_create::{ImagePages, ImageResolution};
use pdfcraft_print::{Content, Raster};
use pdfcraft_render::{Layer, PRINT_TAG, PageRenderer, RenderRequest};

use crate::export::ExportSource;
use crate::{guard, print_layer_states};

/// The pages `pages` of `src`, with `layers` as they are shown, (0-based, each once, in the order given) as an image-only PDF, one
/// page per entry, the size of the source page as displayed, drawing what `content` prints.
/// Pages too large for the renderer at `raster.dpi` render at the largest resolution it allows.
pub fn rasterize(src: &ExportSource, layers: &[Layer], pages: &[usize], raster: &Raster, content: Content) -> Result<Vec<u8>, String> {
    rasterize_within(src, layers, pages, raster, content, RASTER_MEMORY_LIMIT, &|| false)
}

/// [`rasterize`], stopping with [`over_limit_message`] once the pictures take more than `limit`
/// bytes, and with [`crate::PRINT_STOPPED`] before the next page once `stopped` says so.
pub(crate) fn rasterize_within(
    src: &ExportSource,
    layers: &[Layer],
    pages: &[usize],
    raster: &Raster,
    content: Content,
    limit: usize,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<u8>, String> {
    let dpi = raster.dpi.clamp(72.0, 600.0);
    let mut config = src.config.clone();
    // The copy below holds only what prints, so the viewer's own comment hiding plays no part.
    config.hide_comments = false;
    // Printing is not the View event: a layer the auto state turns off on screen keeps its
    // configured state on paper, as in a print that goes out as vectors.
    config.for_print = true;
    let (printed, layers) = guard(|| -> Result<(Vec<u8>, Option<Vec<pdfcraft_render::Layer>>), String> {
        let mut cos = pdfcraft_cos::Document::open_with_password(src.bytes.clone(), config.password.as_deref()).map_err(|e| e.to_string())?;
        pdfcraft_print::keep_printed(&mut cos, content);
        // The layers as the vector print sets them: as shown, then the Print event's auto state.
        let layers = print_layer_states(&cos, layers);
        Ok((write_incremental(&cos, &SaveOptions::default()).map_err(|e| e.to_string())?, layers))
    })??;
    if let Some(layers) = layers {
        config.layers = std::sync::Arc::new(layers.iter().map(|l| (l.id.0 as i32, l.id.1 as i32, l.visible)).collect());
    }
    // Every page of the image document shares one resolution, so its pages keep the source's
    // sizes; the lowest a page needs is used for all. It comes from the page sizes alone, so each
    // page can go into the document as soon as it is drawn.
    let mut used: Option<f64> = None;
    for &page in pages {
        let (w, h) = src.sizes.get(page).copied().ok_or_else(|| format!("page {} does not exist", page + 1))?;
        let page_dpi = f64::from(pdfcraft_render::effective_scale(w, h, (dpi / 72.0) as f32)) * 72.0;
        used = Some(used.map_or(page_dpi, |u: f64| u.min(page_dpi)));
    }
    let mut out = ImagePages::new(ImageResolution::Dpi(used.unwrap_or(dpi))).map_err(|e| e.to_string())?;
    let mut renderer = PageRenderer::new(std::sync::Arc::new(printed), config);
    for &page in pages {
        if stopped() {
            return Err(crate::PRINT_STOPPED.into());
        }
        let (w, h) = src.sizes.get(page).copied().ok_or_else(|| format!("page {} does not exist", page + 1))?;
        let scale = pdfcraft_render::effective_scale(w, h, (dpi / 72.0) as f32);
        let r = renderer.render(RenderRequest { page, scale, tag: PRINT_TAG, ..Default::default() });
        if let Some(e) = r.error {
            return Err(format!("page {}: {e}", page + 1));
        }
        let mut rgba = r.rgba.to_vec();
        over_white(&mut rgba, raster.grayscale);
        // App-managed colour: the picture's values become the printer's, so it is placed as
        // device colour the driver passes on unconverted.
        if let Some(colour) = &raster.colour {
            colour.convert(&mut rgba).map_err(|e| format!("page {}: {e}", page + 1))?;
        }
        let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|px| [px[0], px[1], px[2]]).collect();
        drop(rgba);
        out.add_rgb(&format!("page-{}.png", page + 1), (r.width, r.height), rgb).map_err(|e| e.to_string())?;
        // Only one page is ever held decoded; the pages already done are kept compressed, and
        // past the limit the print stops rather than take the computer's memory.
        if out.stored_bytes() > limit {
            return Err(over_limit_message(limit, dpi));
        }
    }
    let doc = out.finish().map_err(|e| e.to_string())?;
    pdfcraft_cos::write_full(&doc, &pdfcraft_cos::SaveOptions::default()).map_err(|e| e.to_string())
}

/// What a print as image's pictures may take in memory, compressed, before the print is stopped:
/// the print-ready document holds them, and the copy imposed on the paper about the same again.
pub const RASTER_MEMORY_LIMIT: usize = 1 << 30;

/// Why a print as image stopped at `limit` bytes of pictures at `dpi`.
pub fn over_limit_message(limit: usize, dpi: f64) -> String {
    let mb = limit / (1 << 20);
    format!(
        "printing these pages as images at {} dpi needs more than {mb} MB of memory, so nothing was printed; print fewer pages at a time or choose a lower resolution",
        dpi.round()
    )
}

/// Premultiplied RGBA composed over white paper (opaque), in grey when asked (Rec. 601 luma).
pub(crate) fn over_white(rgba: &mut [u8], grayscale: bool) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let gap = 255 - u32::from(px[3]);
        let (r, g, b) = ((u32::from(px[0]) + gap).min(255), (u32::from(px[1]) + gap).min(255), (u32::from(px[2]) + gap).min(255));
        let (r, g, b) = if grayscale {
            let y = ((299 * r + 587 * g + 114 * b) / 1000).min(255);
            (y, y, y)
        } else {
            (r, g, b)
        };
        px[0] = r as u8;
        px[1] = g as u8;
        px[2] = b as u8;
        px[3] = 255;
    }
}
