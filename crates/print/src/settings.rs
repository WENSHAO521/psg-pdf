use super::spool;
use crate::matching_paper;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Orientation {
    #[default]
    Auto,
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum SizeMode {
    #[default]
    Fit,
    Actual,
    Shrink,
    /// Percent.
    Custom(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PageOrder {
    #[default]
    Horizontal,
    HorizontalReversed,
    Vertical,
    VerticalReversed,
    /// Single-sided sheets: cut into cell piles, then stack them in row-major order.
    CutStack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BookletSubset {
    #[default]
    BothSides,
    FrontOnly,
    BackOnly,
}

/// How a booklet goes through the printer (#2707): it decides two-sided printing itself, as
/// Acrobat does (its Print dialog hides Two-sided while Booklet is chosen; Using Acrobat X Pro,
/// Print dialog box options: "Acrobat automatically enables duplex printing, if available, for
/// booklet printing"). Both sides flip on the short edge, the fold of a 2-up sheet turned
/// sideways; front side only or back side only is one pass of a manual duplex and prints
/// single-sided.
pub fn booklet_duplex(subset: BookletSubset) -> spool::Duplex {
    match subset {
        BookletSubset::BothSides => spool::Duplex::ShortEdge,
        BookletSubset::FrontOnly | BookletSubset::BackOnly => spool::Duplex::Off,
    }
}

/// What a booklet's job asks the printer for, given whether its driver takes two-sided settings
/// from other programs (`two_sided`, as the printer list reports it): [`booklet_duplex`], only as
/// Acrobat enables two-sided printing "if available". A driver that doesn't (`Some(false)`) would
/// refuse a two-sided job and print nothing, so both sides ask for nothing and its own setting
/// applies, such as manual two-sided printing chosen in its Properties (#5772). A driver of
/// unknown support is asked for two-sided as before; one side on its own is always one-sided.
pub fn booklet_job_duplex(subset: BookletSubset, two_sided: Option<bool>) -> Option<spool::Duplex> {
    match booklet_duplex(subset) {
        spool::Duplex::Off => Some(spool::Duplex::Off),
        _ if two_sided == Some(false) => None,
        two_sided_duplex => Some(two_sided_duplex),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Binding {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    Size(SizeMode),
    Multiple {
        cols: usize,
        rows: usize,
        /// Source pages on each sheet, at most `cols × rows`: three per sheet uses a 2 × 2 grid
        /// with one cell left blank.
        per_sheet: usize,
        order: PageOrder,
        border: bool,
        auto_rotate: bool,
        /// A custom grid (the Print dialog's Custom pages per sheet): `cols` across and `rows`
        /// down the sheet whatever its orientation, which is not picked for the grid, so Auto
        /// prints portrait. A predefined count (`false`, [`Layout::multiple`]) is a grid on a
        /// portrait sheet that turns to landscape when that suits it.
        custom: bool,
    },
    /// `creep` (points, per sheet) moves sheet k's pages toward the fold by `k × creep`, sheet 0
    /// being the outermost, so the margins match once the nested sheets are folded and trimmed.
    Booklet {
        subset: BookletSubset,
        binding: Binding,
        creep: f64,
    },
    /// Tile scale (percent), overlap (points), cut marks.
    Poster {
        scale: f64,
        overlap: f64,
        cut_marks: bool,
    },
    /// Shipping label: each page cut to its [`Settings::crops`] box, turned so its text reads
    /// upright on the sheet and fitted with [`LABEL_MARGIN`]; `flip` turns it a further 180°.
    Label {
        flip: bool,
    },
}

impl Default for Layout {
    fn default() -> Self {
        Layout::Size(SizeMode::Fit)
    }
}

impl Layout {
    /// Acrobat's pages-per-sheet choices as a grid (columns × rows on a portrait sheet).
    pub fn multiple(per_sheet: usize) -> Layout {
        let (cols, rows) = match per_sheet {
            2 => (1, 2),
            4 => (2, 2),
            6 => (2, 3),
            9 => (3, 3),
            16 => (4, 4),
            n => {
                let c = (n as f64).sqrt().ceil().max(1.0) as usize;
                (c, n.div_ceil(c).max(1))
            }
        };
        Layout::Multiple { cols, rows, per_sheet: per_sheet.max(1), order: PageOrder::Horizontal, border: false, auto_rotate: true, custom: false }
    }

    /// A custom grid of `cols` across by `rows` down, each 1 to [`MAX_GRID`]; every cell holds a
    /// page. `None` for a count outside that.
    pub fn grid(cols: usize, rows: usize) -> Option<Layout> {
        if !(1..=MAX_GRID).contains(&cols) || !(1..=MAX_GRID).contains(&rows) {
            return None;
        }
        // At most 99 × 99, so this cannot overflow.
        let per_sheet = cols.checked_mul(rows)?;
        Some(Layout::Multiple { cols, rows, per_sheet, order: PageOrder::Horizontal, border: false, auto_rotate: true, custom: true })
    }
}

/// The most columns, or rows, a custom pages-per-sheet grid can have.
pub const MAX_GRID: usize = 99;

/// Acrobat's Comments & Forms choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Content {
    /// Page content and form fields.
    Document,
    /// Page content, form fields and every printable comment.
    #[default]
    DocumentAndMarkups,
    /// Page content, form fields and stamps.
    DocumentAndStamps,
    /// Form fields only.
    FormFieldsOnly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Source pages (0-based) in print order; see [`select_pages`].
    pub pages: Vec<usize>,
    /// Paper (width, height) in points, portrait.
    pub paper: (f64, f64),
    pub orientation: Orientation,
    pub layout: Layout,
    pub content: Content,
    /// For [`Layout::Label`], per source page: the area to keep (display space) and whether its
    /// text runs bottom-to-top (so a quarter turn clockwise makes it upright). `None` or a
    /// missing entry keeps the whole page.
    pub crops: Vec<Option<Crop>>,
    /// Print as image (Acrobat's Advanced Print Setup): every page rendered to a picture at this
    /// resolution before it is placed on the paper. The engine does the rendering; `impose` is
    /// then given the image-only document.
    pub raster: Option<Raster>,
    /// Print a selected area (Acrobat's "print selected area"): only this rectangle of the one
    /// page in `pages`, in that page's display space (points, origin at the bottom-left of the
    /// page as shown, y up), sized like a page of its own by a [`Layout::Size`] choice.
    pub area: Option<[f64; 4]>,
    /// The edges of the paper the printer cannot print on, as its driver reports them. `None`
    /// when they are not known: Fit, Multiple and Booklet then keep [`crate::MARGIN`] clear on
    /// every side, and nothing is reported as cut off by them.
    pub margins: Option<Margins>,
    /// Moves everything printed on each sheet by (right, up) points, as a printer's image shift
    /// does: to line pages up with forms or letterhead already printed on the paper, or to make up
    /// for a printer that prints off centre. The same on every sheet, front and back; at most
    /// [`MAX_OFFSET`] each way. Content moved past the paper or into the printer's margins is
    /// reported as cut off, like any other ([`crate::beyond_printable_area`]).
    pub offset: (f64, f64),
}

/// The farthest [`Settings::offset`] moves a sheet's content each way, in points (2 inches).
pub const MAX_OFFSET: f64 = 144.0;

/// The unprintable edges of a sheet, in points from each edge of the paper held portrait (as
/// drivers report them: PPD `*ImageableArea`, Windows `PageImageableSize`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margins {
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub top: f64,
}

/// The widest unprintable edge [`Margins::new`] takes, in points (2 inches). Drivers report a
/// fraction of an inch; more is a misread value, not a printer.
pub const MAX_MARGIN: f64 = 144.0;

impl Margins {
    /// The same margin on every side.
    pub const fn uniform(m: f64) -> Margins {
        Margins { left: m, bottom: m, right: m, top: m }
    }

    /// Margins from untrusted values: each finite and from 0 to [`MAX_MARGIN`], else `None`.
    pub fn new(left: f64, bottom: f64, right: f64, top: f64) -> Option<Margins> {
        let ok = |v: f64| v.is_finite() && (0.0..=MAX_MARGIN).contains(&v);
        (ok(left) && ok(bottom) && ok(right) && ok(top)).then_some(Margins { left, bottom, right, top })
    }

    /// The margins of a paper of `paper` points whose printable rectangle is `imageable`
    /// (`[llx, lly, urx, ury]`, the PPD `*ImageableArea` form), or `None` when that rectangle is
    /// not inside the paper or leaves a margin past [`MAX_MARGIN`].
    pub fn from_imageable(paper: (f64, f64), imageable: [f64; 4]) -> Option<Margins> {
        let [x0, y0, x1, y1] = imageable;
        if !(x0 < x1 && y0 < y1) {
            return None;
        }
        Margins::new(x0, y0, paper.0 - x1, paper.1 - y1)
    }
}

/// How pages are rendered when printing as image.
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    /// Dots per inch, 72–600 (Acrobat offers 150, 300 and 600).
    pub dpi: f64,
    /// Render the pictures in grey, so the print-ready PDF itself is grayscale.
    pub grayscale: bool,
    /// App-managed colour: the pictures are converted into the printer's profile. `None` leaves
    /// colour to the printer.
    pub colour: Option<crate::colour::ManagedColour>,
}

impl Default for Raster {
    fn default() -> Self {
        Raster { dpi: 300.0, grayscale: false, colour: None }
    }
}

/// Whether a print asked to be `grayscale` needs the printer's driver to print in grayscale.
/// Not when the pages go as grey pictures (`raster` with [`Raster::grayscale`]): they are grey
/// already, so a driver that keeps no grayscale setting (Microsoft Print to PDF, many inkjets)
/// still prints them instead of the job being refused (#5806).
pub fn driver_needs_grayscale(grayscale: bool, raster: Option<&Raster>) -> bool {
    grayscale && !raster.is_some_and(|r| r.grayscale)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub rect: [f64; 4],
    pub text_up: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            pages: Vec::new(),
            paper: PAPERS[0].1,
            orientation: Orientation::Auto,
            layout: Layout::default(),
            content: Content::default(),
            raster: None,
            crops: Vec::new(),
            area: None,
            margins: None,
            offset: (0.0, 0.0),
        }
    }
}

/// Common paper sizes (points, portrait), from 25.4 mm = 72 pt. New sizes go at the end: a
/// saved choice is kept by its name, and `LABEL_PAPER` by its place.
///
/// ISO B and JIS B are different sheets with the same short names: JIS B5 is 182 × 257 mm, ISO
/// B5 176 × 250 mm. Both are named with their series, so neither is taken for the other.
pub const PAPERS: [(&str, (f64, f64)); 49] = [
    ("US Letter", (612.0, 792.0)),
    ("US Legal", (612.0, 1008.0)),
    ("Tabloid", (792.0, 1224.0)),
    ("A3", (841.89, 1190.55)),
    ("A4", (595.28, 841.89)),
    ("A5", (419.53, 595.28)),
    ("A6", (297.64, 419.53)),
    ("ARCH A (9 x 12 in)", (648.0, 864.0)),
    ("ARCH B (12 x 18 in)", (864.0, 1296.0)),
    ("ARCH C (18 x 24 in)", (1296.0, 1728.0)),
    ("ARCH D (24 x 36 in)", (1728.0, 2592.0)),
    ("ARCH E1 (30 x 42 in)", (2160.0, 3024.0)),
    ("ARCH E (36 x 48 in)", (2592.0, 3456.0)),
    ("ANSI C (17 x 22 in)", (1224.0, 1584.0)),
    ("ANSI D (22 x 34 in)", (1584.0, 2448.0)),
    ("ANSI E (34 x 44 in)", (2448.0, 3168.0)),
    ("A2", (1190.55, 1683.78)),
    ("A1", (1683.78, 2383.94)),
    ("A0", (2383.94, 3370.39)),
    ("4 x 6 in label (101.6 x 152.4 mm)", (288.0, 432.0)),
    ("US #10 Envelope (4.125 x 9.5 in)", (297.0, 684.0)),
    ("Folio (8.5 x 13 in)", (612.0, 936.0)),
    ("F4 (210 x 330 mm)", (595.28, 935.43)),
    ("A7", (209.76, 297.64)),
    ("A8", (147.40, 209.76)),
    ("A9", (104.88, 147.40)),
    ("A10", (73.70, 104.88)),
    ("ISO B0 (1000 x 1414 mm)", (2834.65, 4008.19)),
    ("ISO B1 (707 x 1000 mm)", (2004.09, 2834.65)),
    ("ISO B2 (500 x 707 mm)", (1417.32, 2004.09)),
    ("ISO B3 (353 x 500 mm)", (1000.63, 1417.32)),
    ("ISO B4 (250 x 353 mm)", (708.66, 1000.63)),
    ("ISO B5 (176 x 250 mm)", (498.90, 708.66)),
    ("ISO B6 (125 x 176 mm)", (354.33, 498.90)),
    ("ISO B7 (88 x 125 mm)", (249.45, 354.33)),
    ("ISO B8 (62 x 88 mm)", (175.75, 249.45)),
    ("ISO B9 (44 x 62 mm)", (124.72, 175.75)),
    ("ISO B10 (31 x 44 mm)", (87.87, 124.72)),
    ("JIS B4 (257 x 364 mm)", (728.50, 1031.81)),
    ("JIS B5 (182 x 257 mm)", (515.91, 728.50)),
    ("JIS B6 (128 x 182 mm)", (362.83, 515.91)),
    ("C4 Envelope (229 x 324 mm)", (649.13, 918.43)),
    ("C5 Envelope (162 x 229 mm)", (459.21, 649.13)),
    ("C6 Envelope (114 x 162 mm)", (323.15, 459.21)),
    ("DL Envelope (110 x 220 mm)", (311.81, 623.62)),
    ("Postcard (Hagaki, 100 x 148 mm)", (283.46, 419.53)),
    ("Photo 10 x 15 cm", (283.46, 425.20)),
    ("Photo L (3.5 x 5 in)", (252.0, 360.0)),
    ("Photo 8 x 10 in", (576.0, 720.0)),
];

/// `PAPERS` index of the 4 × 6 in shipping label.
pub const LABEL_PAPER: usize = 19;

/// The CUPS media name for `PAPERS[index]`, so the spooler feeds the sheet the PDF was laid out
/// on rather than the queue's default; `None` only past the end of `PAPERS`. The common sizes
/// use their PPD keywords (`w288h432` is the usual 4×6 label, `Env10` the US #10 envelope).
/// The rest use PWG 5101.1 names (ARCH E1 is its `wide-format` size), spelled exactly as the
/// spec and the IANA registry have them: a driverless printer may take only the names it
/// advertises. They carry their dimensions, so CUPS feeds the PPD size of those dimensions
/// whatever the driver calls it (`ARCHD`, `AnsiD`) (#3752). The B sizes keep their series in the
/// name too: a PPD's `B5` is JIS B5 (`jis_b5_182x257mm`) and its `ISOB5` is ISO B5
/// (`iso_b5_176x250mm`), so the short keyword would feed the wrong sheet for one of them.
pub fn cups_media(index: usize) -> Option<&'static str> {
    Some(match PAPERS.get(index)?.0 {
        "US Letter" => "Letter",
        "US Legal" => "Legal",
        "Tabloid" => "Tabloid",
        "A3" => "A3",
        "A4" => "A4",
        "A5" => "A5",
        "A6" => "iso_a6_105x148mm",
        "ARCH A (9 x 12 in)" => "na_arch-a_9x12in",
        "ARCH B (12 x 18 in)" => "na_arch-b_12x18in",
        "ARCH C (18 x 24 in)" => "na_arch-c_18x24in",
        "ARCH D (24 x 36 in)" => "na_arch-d_24x36in",
        "ARCH E1 (30 x 42 in)" => "na_wide-format_30x42in",
        "ARCH E (36 x 48 in)" => "na_arch-e_36x48in",
        "ANSI C (17 x 22 in)" => "na_c_17x22in",
        "ANSI D (22 x 34 in)" => "na_d_22x34in",
        "ANSI E (34 x 44 in)" => "na_e_34x44in",
        "A2" => "iso_a2_420x594mm",
        "A1" => "iso_a1_594x841mm",
        "A0" => "iso_a0_841x1189mm",
        "US #10 Envelope (4.125 x 9.5 in)" => "Env10",
        "Folio (8.5 x 13 in)" => "na_foolscap_8.5x13in",
        "F4 (210 x 330 mm)" => "om_folio_210x330mm",
        "A7" => "iso_a7_74x105mm",
        "A8" => "iso_a8_52x74mm",
        "A9" => "iso_a9_37x52mm",
        "A10" => "iso_a10_26x37mm",
        "ISO B0 (1000 x 1414 mm)" => "iso_b0_1000x1414mm",
        "ISO B1 (707 x 1000 mm)" => "iso_b1_707x1000mm",
        "ISO B2 (500 x 707 mm)" => "iso_b2_500x707mm",
        "ISO B3 (353 x 500 mm)" => "iso_b3_353x500mm",
        "ISO B4 (250 x 353 mm)" => "iso_b4_250x353mm",
        "ISO B5 (176 x 250 mm)" => "iso_b5_176x250mm",
        "ISO B6 (125 x 176 mm)" => "iso_b6_125x176mm",
        "ISO B7 (88 x 125 mm)" => "iso_b7_88x125mm",
        "ISO B8 (62 x 88 mm)" => "iso_b8_62x88mm",
        "ISO B9 (44 x 62 mm)" => "iso_b9_44x62mm",
        "ISO B10 (31 x 44 mm)" => "iso_b10_31x44mm",
        "JIS B4 (257 x 364 mm)" => "jis_b4_257x364mm",
        "JIS B5 (182 x 257 mm)" => "jis_b5_182x257mm",
        "JIS B6 (128 x 182 mm)" => "jis_b6_128x182mm",
        "C4 Envelope (229 x 324 mm)" => "iso_c4_229x324mm",
        "C5 Envelope (162 x 229 mm)" => "iso_c5_162x229mm",
        "C6 Envelope (114 x 162 mm)" => "iso_c6_114x162mm",
        "DL Envelope (110 x 220 mm)" => "iso_dl_110x220mm",
        "Postcard (Hagaki, 100 x 148 mm)" => "jpn_hagaki_100x148mm",
        "Photo 10 x 15 cm" => "om_small-photo_100x150mm",
        "Photo L (3.5 x 5 in)" => "oe_photo-l_3.5x5in",
        "Photo 8 x 10 in" => "na_govt-letter_8x10in",
        _ if index == LABEL_PAPER => "w288h432",
        // A size added to PAPERS without a name here: its tests fail, and meanwhile the queue's
        // paper stands, as it did for every size before #1583.
        _ => return None,
    })
}

/// The job option that feeds `PAPERS[index]` (`media`, see [`cups_media`]), for the Print
/// dialog's jobs and `doc_print`'s alike.
pub fn media_option(index: usize) -> Option<(String, String)> {
    cups_media(index).map(|m| ("media".to_string(), m.to_string()))
}

/// Format custom dimensions in points as a CUPS custom media string (e.g. `Custom.300x500`).
pub fn custom_media(size: (f64, f64)) -> String {
    let format_dim = |d: f64| {
        if (d.round() - d).abs() < 1e-4 {
            format!("{:.0}", d.round())
        } else {
            let s = format!("{d:.2}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    };
    format!("Custom.{}x{}", format_dim(size.0), format_dim(size.1))
}

/// The CUPS media name for a paper by its name and dimensions.
///
/// Matches standard [`PAPERS`] presets by size first, then a clean driver-reported keyword,
/// falling back to custom media dimensions (`Custom.<width>x<height>`).
pub fn paper_media(name: Option<&str>, size: (f64, f64)) -> String {
    if let Some(index) = matching_paper(size)
        && let Some(media) = cups_media(index)
    {
        return media.to_string();
    }
    if let Some(n) = name {
        let is_dim = n.split_once(['x', 'X', '*']).is_some_and(|(w, h)| {
            let parse_dim = |d: &str| {
                let d = d.trim().trim_start_matches("Custom.").trim_start_matches("custom.").trim_end_matches("points").trim_end_matches("pt").trim();
                d.parse::<f64>().is_ok()
            };
            parse_dim(w) && parse_dim(h)
        });
        let is_clean = !n.is_empty()
            && n.len() <= 64
            && !n.contains(' ')
            && !is_dim
            && n.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '/' | ':' | '=' | '"' | '\'' | '\\' | '{'));
        if is_clean {
            return n.to_string();
        }
    }
    custom_media(size)
}

/// The media job option (`("media", <name>)`) for a paper by its optional name and dimensions.
pub fn paper_media_option(name: Option<&str>, size: (f64, f64)) -> (String, String) {
    ("media".to_string(), paper_media(name, size))
}
