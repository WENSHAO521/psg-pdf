//! Export a PDF ▸ PostScript / EPS: each page drawn as the viewer shows it, at a chosen
//! resolution, and written as a PostScript Language Level 3 program (an RGB image per page,
//! Flate-compressed and ASCII85-encoded). An EPS file holds one page. The pages become pictures:
//! their text is no longer text in the PostScript, and the file grows with the resolution.

use pdfcraft_render::{PageRenderer, RenderRequest};

use crate::export::ExportSource;
use crate::print_raster::over_white;

/// What an export may take, compressed, before it stops rather than take the computer's memory.
pub const POSTSCRIPT_LIMIT: usize = 1 << 30;

/// What [`postscript`] wrote: the file, and the pages (0-based) drawn below the resolution asked
/// for because the renderer can't draw them that large, with the resolution each was drawn at.
#[derive(Debug)]
pub struct PostScript {
    pub bytes: Vec<u8>,
    pub lowered: Vec<(usize, f64)>,
}

/// PostScript or Encapsulated PostScript.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsKind {
    /// A print-ready program of the pages chosen, each sized with `setpagedevice`.
    PostScript,
    /// One page, for placing in another document (EPSF 3.0).
    Eps,
}

/// `data` in ASCII85 (Adobe's base-85 encoding), lines of at most 75 characters, ending `~>`.
fn ascii85(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() * 5 / 4 + data.len() / 60 + 4);
    let mut line = 0usize;
    let mut push = |out: &mut Vec<u8>, b: u8| {
        out.push(b);
        line += 1;
        if line == 75 {
            out.push(b'\n');
            line = 0;
        }
    };
    for chunk in data.chunks(4) {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        let n = u32::from_be_bytes(word);
        if n == 0 && chunk.len() == 4 {
            push(&mut out, b'z');
            continue;
        }
        let mut digits = [0u8; 5];
        let mut v = n;
        for d in digits.iter_mut().rev() {
            *d = (v % 85) as u8 + b'!';
            v /= 85;
        }
        // A last group of k bytes writes k + 1 digits.
        for &d in &digits[..chunk.len() + 1] {
            push(&mut out, d);
        }
    }
    out.extend_from_slice(b"~>\n");
    out
}

/// Text for a DSC comment: printable ASCII, other characters as `?`.
fn dsc_text(s: &str) -> String {
    s.chars().take(200).map(|c| if (' '..='~').contains(&c) { c } else { '?' }).collect()
}

/// The pages `pages` (0-based) of `src` as PostScript or EPS (only the first page for EPS),
/// drawn at `dpi` (72 to 600). Stops with an error past [`POSTSCRIPT_LIMIT`] bytes, or once
/// `stopped` says so before the next page.
pub fn postscript(
    src: &ExportSource,
    pages: &[usize],
    dpi: f64,
    kind: PsKind,
    title: &str,
    stopped: &dyn Fn() -> bool,
) -> Result<PostScript, String> {
    let pages: Vec<usize> = match kind {
        PsKind::Eps => pages.iter().copied().take(1).collect(),
        PsKind::PostScript => pages.to_vec(),
    };
    if pages.is_empty() {
        return Err("choose at least one page".into());
    }
    let dpi = if dpi.is_finite() { dpi.clamp(72.0, 600.0) } else { 300.0 };
    let sizes: Vec<(f32, f32)> =
        pages.iter().map(|&p| src.sizes.get(p).copied().ok_or_else(|| format!("page {} does not exist", p + 1))).collect::<Result<_, _>>()?;
    let pt = |v: f32| f64::from(v).max(1.0);
    let (max_w, max_h) = sizes.iter().fold((1.0f64, 1.0f64), |(w, h), &(pw, ph)| (w.max(pt(pw)), h.max(pt(ph))));
    let mut out = Vec::new();
    out.extend_from_slice(match kind {
        PsKind::PostScript => b"%!PS-Adobe-3.0\n".as_slice(),
        PsKind::Eps => b"%!PS-Adobe-3.0 EPSF-3.0\n".as_slice(),
    });
    let header = format!(
        "%%Creator: Panopage\n%%Title: {}\n%%Pages: {}\n%%BoundingBox: 0 0 {} {}\n%%HiResBoundingBox: 0 0 {max_w:.2} {max_h:.2}\n%%LanguageLevel: 3\n%%DocumentData: Clean7Bit\n%%EndComments\n%%BeginProlog\n%%EndProlog\n",
        dsc_text(title),
        pages.len(),
        max_w.ceil() as i64,
        max_h.ceil() as i64,
    );
    out.extend_from_slice(header.as_bytes());
    // The pages as the viewer shows them, comments hidden or not.
    let mut renderer = PageRenderer::new(src.bytes.clone(), src.config.clone());
    let mut lowered = Vec::new();
    for (n, (&page, &(w, h))) in pages.iter().zip(&sizes).enumerate() {
        if stopped() {
            return Err(crate::PRINT_STOPPED.into());
        }
        let scale = pdfcraft_render::effective_scale(w, h, (dpi / 72.0) as f32);
        // A page too large for the renderer at `dpi` is drawn at the most it allows: say which.
        let used = f64::from(scale) * 72.0;
        if used < dpi - 0.5 {
            lowered.push((page, used.floor()));
        }
        let r = renderer.render(RenderRequest { page, scale, ..Default::default() });
        if let Some(e) = r.error {
            return Err(format!("page {}: {e}", page + 1));
        }
        let mut rgba = r.rgba.to_vec();
        over_white(&mut rgba, false);
        let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|px| [px[0], px[1], px[2]]).collect();
        drop(rgba);
        let data = ascii85(&pdfcraft_cos::Stream::flate(pdfcraft_cos::Dict::new(), &rgb).raw);
        drop(rgb);
        let (pw, ph) = (pt(w), pt(h));
        let (iw, ih) = (r.width, r.height);
        let mut page_ps =
            format!("%%Page: {} {}\n%%PageBoundingBox: 0 0 {} {}\n%%BeginPageSetup\n", page + 1, n + 1, pw.ceil() as i64, ph.ceil() as i64);
        if kind == PsKind::PostScript {
            page_ps.push_str(&format!("<< /PageSize [{pw:.2} {ph:.2}] >> setpagedevice\n"));
        }
        page_ps.push_str(&format!(
            "%%EndPageSetup\nsave\n/DeviceRGB setcolorspace\n{pw:.2} {ph:.2} scale\n<< /ImageType 1 /Width {iw} /Height {ih} /BitsPerComponent 8 /Decode [0 1 0 1 0 1] /ImageMatrix [{iw} 0 0 -{ih} 0 {ih}] /DataSource currentfile /ASCII85Decode filter /FlateDecode filter >> image\n"
        ));
        out.extend_from_slice(page_ps.as_bytes());
        out.extend_from_slice(&data);
        out.extend_from_slice(b"restore\nshowpage\n");
        if out.len() > POSTSCRIPT_LIMIT {
            return Err(format!(
                "the PostScript of these pages at {} dpi needs more than {} MB, so nothing was written; export fewer pages or choose a lower resolution",
                dpi.round(),
                POSTSCRIPT_LIMIT >> 20
            ));
        }
    }
    out.extend_from_slice(b"%%Trailer\n%%EOF\n");
    Ok(PostScript { bytes: out, lowered })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ASCII85 decoded back, as a PostScript interpreter's `/ASCII85Decode` would.
    fn decode85(text: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut group = Vec::new();
        for &b in text.iter().filter(|b| !b.is_ascii_whitespace()) {
            match b {
                b'~' => break,
                b'z' => out.extend_from_slice(&[0; 4]),
                _ => {
                    group.push(b - b'!');
                    if group.len() == 5 {
                        let n = group.iter().fold(0u32, |n, d| n * 85 + u32::from(*d));
                        out.extend_from_slice(&n.to_be_bytes());
                        group.clear();
                    }
                }
            }
        }
        if !group.is_empty() {
            let k = group.len() - 1;
            group.resize(5, 84);
            let n = group.iter().fold(0u32, |n, d| n.wrapping_mul(85).wrapping_add(u32::from(*d)));
            out.extend_from_slice(&n.to_be_bytes()[..k]);
        }
        out
    }

    #[test]
    fn ascii85_reads_back_and_keeps_lines_short() {
        for data in [&b""[..], b"a", b"ab", b"abc", b"abcd", b"\0\0\0\0", b"\0\0\0", &[255u8; 9], b"Hello, PostScript world! 0123456789"] {
            let text = ascii85(data);
            assert!(text.ends_with(b"~>\n"));
            assert!(text.split(|b| *b == b'\n').all(|l| l.len() <= 75));
            assert!(text.iter().all(|b| b.is_ascii_graphic() || *b == b'\n'));
            assert_eq!(decode85(&text), data, "{data:?}");
        }
        assert_eq!(ascii85(b"\0\0\0\0"), b"z~>\n");
        assert_eq!(dsc_text("Café\nreport"), "Caf??report");
    }
}
